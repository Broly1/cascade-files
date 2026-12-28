#[cfg(target_os = "linux")]
mod backdrop;
mod cleaner;
mod copy_data;
mod fs_ops;
#[cfg(target_os = "linux")]
mod glass;
mod host;
mod icons;
mod media_server;
mod models;
mod palette;
mod paths;
mod preview_cache;
mod psd_preview;
mod safe_fs;
mod system;
#[cfg(test)]
mod test_dir;
#[cfg(target_os = "linux")]
mod tiling;
mod transfer;
mod user_error;

#[cfg(target_os = "linux")]
use gtk::gdk::prelude::{DisplayExtManual, MonitorExt};
#[cfg(target_os = "linux")]
use gtk::prelude::{GtkWindowExt, WidgetExt};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use tauri::{Manager, WebviewUrl, WebviewWindowBuilder, WindowEvent};

static WINDOW_SHOWN: AtomicBool = AtomicBool::new(false);
static WINDOW_READY: AtomicBool = AtomicBool::new(false);

const STATE_VERSION: u8 = 2;
/// The window size on the first run.
const DEFAULT_SIZE: (u32, u32) = (1280, 800);
const MIN_SIZE: (u32, u32) = (860, 520);
/// Height left free for the desktop's panels on Wayland.
#[cfg(target_os = "linux")]
const WAYLAND_PANELS: i32 = 100;

#[derive(Debug, Serialize, Deserialize)]
struct WindowState {
    width: u32,
    height: u32,
    maximized: bool,
    #[serde(default)]
    version: u8,
}

fn window_state_path() -> PathBuf {
    paths::config_file("window-state.json")
}

/// Só aceita estados salvos na versão 2 (via gtk_window_get_size, sem sombras CSD).
fn load_window_state() -> Option<WindowState> {
    let raw = fs::read_to_string(window_state_path()).ok()?;
    let st: WindowState = serde_json::from_str(&raw).ok()?;
    if st.version == STATE_VERSION && st.width >= MIN_SIZE.0 && st.height >= MIN_SIZE.1 {
        Some(st)
    } else {
        None
    }
}

/// The size a reset asked to leave. COSMIC doesn't let an app resize its own
/// window, so while it still has this size, the default is saved in its place
/// and the next start uses it.
static SIZE_LEFT: Mutex<Option<(u32, u32)>> = Mutex::new(None);

fn size_to_save(
    current: (u32, u32),
    left: &mut Option<(u32, u32)>,
    default: (u32, u32),
) -> (u32, u32) {
    if *left == Some(current) {
        return default;
    }
    *left = None;
    current
}

/// `size`, or less where the screen has less `room`.
fn fit(size: (u32, u32), room: (i32, i32)) -> (u32, u32) {
    (
        size.0.min(room.0.max(0) as u32).max(MIN_SIZE.0),
        size.1.min(room.1.max(0) as u32).max(MIN_SIZE.1),
    )
}

#[cfg(target_os = "linux")]
fn on_wayland(window: &gtk::ApplicationWindow) -> bool {
    window.display().backend().is_wayland()
}

/// What the panels leave free on a screen.
#[cfg(target_os = "linux")]
fn free_room(monitor: &gtk::gdk::Monitor, wayland: bool) -> (i32, i32) {
    let area = monitor.workarea();
    // Only X11 tells an app how much the panels take.
    let panels = if wayland { WAYLAND_PANELS } else { 0 };
    (area.width(), area.height() - panels)
}

/// The first run's size, fitted to the screen the window is on.
#[cfg(target_os = "linux")]
fn default_size(win: &tauri::WebviewWindow) -> (u32, u32) {
    let room = win.gtk_window().ok().and_then(|gw| {
        let monitor = gw.display().monitor_at_window(&gw.window()?)?;
        Some(free_room(&monitor, on_wayland(&gw)))
    });
    room.map_or(DEFAULT_SIZE, |room| fit(DEFAULT_SIZE, room))
}

/// The size to open with. There is no window yet to tell which screen it will
/// be on, so a saved size only has to fit the largest one.
#[cfg(target_os = "linux")]
fn start_size(saved: Option<(u32, u32)>) -> (u32, u32) {
    let size = saved.unwrap_or(DEFAULT_SIZE);
    let Some(display) = gtk::gdk::Display::default() else {
        return size;
    };
    let room = if saved.is_some() {
        (0..display.n_monitors())
            .filter_map(|n| display.monitor(n))
            .map(|monitor| monitor.workarea())
            .map(|area| (area.width(), area.height()))
            .reduce(|a, b| (a.0.max(b.0), a.1.max(b.1)))
    } else {
        display
            .primary_monitor()
            .or_else(|| display.monitor(0))
            .map(|monitor| free_room(&monitor, display.backend().is_wayland()))
    };
    room.map_or(size, |room| fit(size, room))
}

#[cfg(not(target_os = "linux"))]
fn start_size(saved: Option<(u32, u32)>) -> (u32, u32) {
    saved.unwrap_or(DEFAULT_SIZE)
}

#[cfg(not(target_os = "linux"))]
fn default_size(_win: &tauri::WebviewWindow) -> (u32, u32) {
    DEFAULT_SIZE
}

/// Whether the window is maximized, and its size.
fn window_size(win: &tauri::WebviewWindow) -> (bool, Option<(u32, u32)>) {
    #[cfg(target_os = "linux")]
    let state = match win.gtk_window() {
        Ok(gw) => {
            let max = gw.is_maximized();
            let (w, h) = gw.size();
            (max, Some((w.max(0) as u32, h.max(0) as u32)))
        }
        Err(_) => (win.is_maximized().unwrap_or(false), None),
    };

    #[cfg(not(target_os = "linux"))]
    let state = {
        let max = win.is_maximized().unwrap_or(false);
        let d = win.inner_size().ok().map(|sz| {
            let scale = win.scale_factor().unwrap_or(1.0);
            let logical = sz.to_logical::<f64>(scale);
            (logical.width.round() as u32, logical.height.round() as u32)
        });
        (max, d)
    };

    state
}

fn save_window_state(win: &tauri::WebviewWindow) {
    if win.is_minimized().unwrap_or(false) {
        return;
    }
    let (maximized, dims) = window_size(win);

    let (width, height) = if maximized {
        load_window_state()
            .map(|p| (p.width, p.height))
            .unwrap_or(DEFAULT_SIZE)
    } else if let Some((w, h)) = dims {
        if w < 600 || h < 400 {
            return;
        }
        let mut left = SIZE_LEFT.lock().unwrap_or_else(|e| e.into_inner());
        let size = (w.clamp(MIN_SIZE.0, 3840), h.clamp(MIN_SIZE.1, 2160));
        size_to_save(size, &mut left, default_size(win))
    } else {
        return;
    };
    write_window_state(width, height, maximized);
}

fn write_window_state(width: u32, height: u32, maximized: bool) {
    let path = window_state_path();
    if let Some(dir) = path.parent() {
        let _ = fs::create_dir_all(dir);
    }
    if let Ok(json) = serde_json::to_string_pretty(&WindowState {
        width,
        height,
        maximized,
        version: STATE_VERSION,
    }) {
        let _ = fs::write(path, json);
    }
}

fn reveal_window(win: &tauri::WebviewWindow) {
    if WINDOW_SHOWN
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return;
    }
    // Hold back drawing until the page has painted: GTK would otherwise put a
    // few empty frames on screen first, seen as a blink.
    #[cfg(target_os = "linux")]
    {
        let hidden = win.clone();
        let _ = win.run_on_main_thread(move || first_frame::hold(&hidden));
    }
    let _ = win.show();
    // The blur can only be attached to a shown window; this runs right after it.
    #[cfg(target_os = "linux")]
    {
        let shown = win.clone();
        let _ = win.run_on_main_thread(move || {
            glass::refresh(&shown);
            first_frame::release_when_painted(&shown);
        });
        // Never leave the window undrawn if the page is stuck.
        let late = win.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(400));
            let win = late.clone();
            let _ = late.run_on_main_thread(move || first_frame::release(&win, "timeout"));
        });
    }
    let _ = win.set_focus();
    // Evita que eventos iniciais de configure do Wayland sobrescrevam o tamanho salvo.
    std::thread::spawn(|| {
        std::thread::sleep(Duration::from_millis(300));
        WINDOW_READY.store(true, Ordering::SeqCst);
    });
}

#[tauri::command]
fn show_main_window(window: tauri::WebviewWindow) {
    reveal_window(&window);
}

/// Back to the first run's size, now or (see `SIZE_LEFT`) at the next start.
#[tauri::command]
fn reset_window_size(window: tauri::WebviewWindow) -> Result<(), String> {
    let (maximized, dims) = window_size(&window);
    let left = if maximized {
        // The size it goes back to when it stops being maximized.
        load_window_state().map(|s| (s.width, s.height))
    } else {
        dims
    };
    *SIZE_LEFT.lock().unwrap_or_else(|e| e.into_inner()) = left;
    let (w, h) = default_size(&window);
    write_window_state(w, h, false);
    #[cfg(target_os = "linux")]
    if let Ok(gw) = window.gtk_window()
        && on_wayland(&gw)
        && system::detect_desktop() != "cosmic"
    {
        if maximized {
            reopen_unmaximized(window, gw, (w, h));
        } else if dims != Some((w, h)) {
            reopen_with_size(&window, &gw, (w, h));
        }
        return Ok(());
    }
    if maximized {
        window.unmaximize().map_err(|e| e.to_string())?;
    }
    window
        .set_size(tauri::LogicalSize::new(w as f64, h as f64))
        .map_err(|e| e.to_string())
}

/// Reopened while still maximized, the window would get back the size it had
/// before that, so this waits for the desktop to unmaximize it.
#[cfg(target_os = "linux")]
fn reopen_unmaximized(window: tauri::WebviewWindow, gw: gtk::ApplicationWindow, size: (u32, u32)) {
    use gtk::glib::{ControlFlow, timeout_add_local};
    gw.unmaximize();
    let mut checks = 0;
    timeout_add_local(Duration::from_millis(20), move || {
        checks += 1;
        if gw.is_maximized() && checks < 50 {
            return ControlFlow::Continue;
        }
        reopen_with_size(&window, &gw, size);
        ControlFlow::Break
    });
}

/// Growing near an edge would leave part of the window off the screen, and on
/// Wayland an app can't move its own window. Hidden and shown again, the
/// desktop places it like a new one.
#[cfg(target_os = "linux")]
fn reopen_with_size(
    window: &tauri::WebviewWindow,
    gw: &gtk::ApplicationWindow,
    (width, height): (u32, u32),
) {
    glass::detach();
    gw.hide();
    gw.resize(width as i32, height as i32);
    gw.show();
    glass::refresh(window);
    gw.present();
}

/// Keeps the window from drawing between being shown and the page's first
/// paint. A Wayland window appears with its first drawn frame, so it opens
/// complete. Everything here runs on the GTK main thread.
#[cfg(target_os = "linux")]
mod first_frame {
    use gtk::cairo::{Context, Format, ImageSurface};
    use gtk::glib::{ControlFlow, timeout_add_local};
    use gtk::prelude::{GtkWindowExt, WidgetExt};
    use std::cell::Cell;
    use std::time::Duration;

    thread_local! {
        static HELD: Cell<bool> = const { Cell::new(false) };
    }

    pub fn held() -> bool {
        HELD.get()
    }

    pub fn hold(win: &tauri::WebviewWindow) {
        let Ok(window) = win.gtk_window() else { return };
        window.realize();
        if let Some(gdk_window) = window.window() {
            gdk_window.freeze_updates();
            HELD.set(true);
        }
    }

    /// Draws the top of the window off screen until the page shows up in it. Drawing also matters by itself: the web view only starts painting
    /// once it has been drawn.
    pub fn release_when_painted(win: &tauri::WebviewWindow) {
        let win = win.clone();
        timeout_add_local(Duration::from_millis(8), move || {
            if !HELD.get() {
                return ControlFlow::Break;
            }
            if has_content(&win).unwrap_or(false) {
                release(&win, "page");
                return ControlFlow::Break;
            }
            ControlFlow::Continue
        });
    }

    fn has_content(win: &tauri::WebviewWindow) -> Option<bool> {
        let window = win.gtk_window().ok()?;
        if !window.is_mapped() {
            return None;
        }
        // The tabs and the top bar: with glass, the page paints no background.
        let mut top = ImageSurface::create(Format::ARgb32, window.size().0, 80).ok()?;
        let context = Context::new(&top).ok()?;
        window.draw(&context);
        drop(context);
        top.flush();
        // An unpainted web view leaves it fully transparent.
        let painted = top.data().ok()?.iter().any(|byte| *byte != 0);
        Some(painted)
    }

    pub fn release(win: &tauri::WebviewWindow, by: &str) {
        if !HELD.replace(false) {
            return;
        }
        if cfg!(debug_assertions) || std::env::var_os("CASCADE_DEBUG").is_some() {
            eprintln!("[window] first frame released by {by}");
        }
        let Ok(window) = win.gtk_window() else { return };
        if let Some(gdk_window) = window.window() {
            gdk_window.thaw_updates();
        }
        window.queue_draw();
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct GlassStatus {
    supported: bool,
    active: bool,
}

/// Whether a tiling window manager holds the window. Changes come as `window-tiled`.
#[tauri::command]
fn window_tiled() -> bool {
    #[cfg(target_os = "linux")]
    {
        tiling::held()
    }
    #[cfg(not(target_os = "linux"))]
    {
        false
    }
}

/// Requests (or drops) compositor blur behind the window, and paints the window
/// with `glass` or `solid`, depending on whether there is blur. Runs on the GTK
/// main thread, which owns the window's Wayland surface.
#[tauri::command]
async fn set_window_glass(
    window: tauri::WebviewWindow,
    enabled: bool,
    radius: u32,
    glass: [u8; 4],
    solid: [u8; 4],
) -> Result<GlassStatus, String> {
    #[cfg(target_os = "linux")]
    {
        let (tx, rx) = std::sync::mpsc::channel();
        let win = window.clone();
        window
            .run_on_main_thread(move || {
                let status = glass::set(&win, enabled, radius);
                backdrop::set(&win, if status.active { glass } else { solid }, radius);
                let _ = tx.send(status);
            })
            .map_err(|e| e.to_string())?;
        let s = rx.recv().map_err(|e| e.to_string())?;
        if cfg!(debug_assertions) || std::env::var_os("CASCADE_DEBUG").is_some() {
            eprintln!(
                "[glass] requested={enabled} radius={radius} supported={} active={}",
                s.supported, s.active
            );
        }
        Ok(GlassStatus {
            supported: s.supported,
            active: s.active,
        })
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (window, enabled, radius, glass, solid);
        Ok(GlassStatus {
            supported: false,
            active: false,
        })
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            // O escopo "**" não cobre diretórios ocultos como ~/.config.
            app.asset_protocol_scope()
                .allow_directory(system::folder_icons_dir(), false)?;
            // As prévias ficam em ~/.cache, e o escopo "**" não inclui pastas ocultas.
            // Sem isso só as prévias falham: não é motivo para o app não abrir.
            if let Ok(dir) = preview_cache::preview_cache_dir() {
                let _ = app.asset_protocol_scope().allow_directory(dir, false);
            }
            std::thread::spawn(preview_cache::remove_old_preview_cache);

            let saved = load_window_state();
            let (init_w, init_h) = start_size(saved.as_ref().map(|s| (s.width, s.height)));
            let init_max = saved.as_ref().map(|s| s.maximized).unwrap_or(false);

            let win = WebviewWindowBuilder::new(app, "main", WebviewUrl::default())
                .title("Cascade")
                .inner_size(init_w as f64, init_h as f64)
                .min_inner_size(MIN_SIZE.0 as f64, MIN_SIZE.1 as f64)
                .decorations(false)
                .transparent(true)
                .disable_drag_drop_handler()
                .maximized(init_max)
                .visible(false)
                .build()?;

            #[cfg(target_os = "linux")]
            backdrop::install(&win);
            #[cfg(target_os = "linux")]
            tiling::install(&win);

            // Garantia: a janela nunca fica escondida se o frontend demorar.
            let fallback = win.clone();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(1500));
                reveal_window(&fallback);
            });

            system::spawn_appearance_watcher(app.handle().clone());

            let win_clone = win.clone();
            win.on_window_event(move |event| match event {
                WindowEvent::Resized(_) => {
                    #[cfg(target_os = "linux")]
                    glass::refresh(&win_clone);
                    if WINDOW_READY.load(Ordering::SeqCst) {
                        save_window_state(&win_clone);
                    }
                }
                WindowEvent::CloseRequested { .. } if WINDOW_SHOWN.load(Ordering::SeqCst) => {
                    save_window_state(&win_clone);
                }
                _ => {}
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            show_main_window,
            reset_window_size,
            set_window_glass,
            window_tiled,
            fs_ops::list_directory,
            fs_ops::get_file_preview,
            fs_ops::render_pdf_page,
            fs_ops::create_directory,
            fs_ops::create_file,
            fs_ops::rename_entry,
            transfer::copy_entries,
            transfer::answer_transfer,
            transfer::cancel_transfer,
            fs_ops::same_filesystem,
            transfer::move_entries,
            fs_ops::move_to_trash,
            fs_ops::restore_from_trash,
            fs_ops::delete_permanently,
            fs_ops::delete_without_trash,
            fs_ops::wait_trash_disks,
            fs_ops::empty_trash,
            fs_ops::get_disk_space,
            fs_ops::search_filesystem,
            fs_ops::rotate_image_left,
            fs_ops::get_image_thumbnail,
            system::get_sidebar_places,
            system::get_special_folders,
            system::list_drives,
            system::eject_drive,
            system::list_network_mounts,
            system::open_path,
            system::open_in_terminal,
            system::list_open_with_apps,
            system::open_path_with,
            system::get_pinned_paths,
            system::save_pinned_paths,
            system::has_filee,
            system::cancel_conversion,
            system::convert_with_filee,
            system::get_initial_target,
            system::set_system_clipboard,
            system::get_system_clipboard,
            system::resolve_mime_icons,
            system::get_window_controls_theme,
            system::get_system_preferences,
            icons::resolve_named_icons,
            system::check_for_updates,
            system::get_tags_store,
            system::save_tags_store,
            system::list_tagged_entries,
            system::get_folder_colors,
            system::save_folder_colors,
            system::get_folder_icons,
            system::save_folder_icons,
            system::choose_folder_icon,
            system::copy_text_to_clipboard,
            system::analyze_drive_storage,
            cleaner::scan_cleaner,
            cleaner::run_cleaner,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reset_is_kept_until_the_window_changes_size() {
        let mut left = Some((1400, 900));
        let default = (1280, 668);
        assert_eq!(size_to_save((1400, 900), &mut left, default), default);
        assert_eq!(size_to_save((1000, 700), &mut left, default), (1000, 700));
        // Resized by hand since: the old size counts again.
        assert_eq!(size_to_save((1400, 900), &mut left, default), (1400, 900));
    }

    #[test]
    fn the_window_fits_a_small_screen() {
        assert_eq!(fit(DEFAULT_SIZE, (1920, 1080)), DEFAULT_SIZE);
        assert_eq!(fit(DEFAULT_SIZE, (1366, 741)), (1280, 741));
        assert_eq!(fit(DEFAULT_SIZE, (1024, 673)), (1024, 673));
        assert_eq!(fit((1900, 1000), (1366, 741)), (1366, 741));
        // Never below the window's minimum.
        assert_eq!(fit(DEFAULT_SIZE, (800, 480)), MIN_SIZE);
    }
}
