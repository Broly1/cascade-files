//! Frosted glass: asks the Wayland compositor to blur what is behind the
//! window, using the `ext-background-effect-v1` protocol (COSMIC, Plasma 6.7+).
//!
//! The blur is done by the compositor, not the web view: CSS cannot see the
//! desktop behind the window. We reuse GTK's own Wayland connection and
//! toplevel `wl_surface`, on a private event queue, and attach a background
//! effect object to it. The blur region is double-buffered state, applied on
//! the surface's next commit, so every change is followed by a redraw.
//!
//! Everything here runs on the GTK main thread.

use serde::Serialize;
use std::cell::RefCell;
use std::ffi::c_void;

use gtk::glib::prelude::*;
use gtk::prelude::*;
use wayland_backend::client::{Backend, ObjectId};
use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::{
    wl_compositor::WlCompositor, wl_region::WlRegion, wl_registry, wl_surface::WlSurface,
};
use wayland_client::{Connection, Dispatch, EventQueue, Proxy, QueueHandle, WEnum};
use wayland_protocols::ext::background_effect::v1::client::{
    ext_background_effect_manager_v1::{self, ExtBackgroundEffectManagerV1},
    ext_background_effect_surface_v1::ExtBackgroundEffectSurfaceV1,
};

unsafe extern "C" {
    fn gdk_wayland_display_get_wl_display(display: *mut gdk::ffi::GdkDisplay) -> *mut c_void;
    fn gdk_wayland_window_get_wl_surface(window: *mut gdk::ffi::GdkWindow) -> *mut c_void;
}

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GlassStatus {
    /// The compositor can blur behind this window.
    pub supported: bool,
    /// Blur is currently requested.
    pub active: bool,
}

#[derive(Default)]
struct QueueState {
    blur_capable: bool,
}

struct Glass {
    conn: Connection,
    queue: EventQueue<QueueState>,
    state: QueueState,
    compositor: WlCompositor,
    manager: ExtBackgroundEffectManagerV1,
    /// The effect and the `wl_surface` it belongs to. GDK only has a surface
    /// while the window is shown, so this is made on the first apply after that.
    effect: Option<(*mut c_void, ExtBackgroundEffectSurfaceV1)>,
    enabled: bool,
    radius: i32,
    last: Option<(i32, i32, i32)>,
}

enum Slot {
    Uninit,
    Unavailable,
    Ready(Box<Glass>),
}

thread_local! {
    static GLASS: RefCell<Slot> = const { RefCell::new(Slot::Uninit) };
}

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for QueueState {
    fn event(
        _: &mut Self,
        _: &wl_registry::WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}
impl Dispatch<WlCompositor, ()> for QueueState {
    fn event(
        _: &mut Self,
        _: &WlCompositor,
        _: <WlCompositor as Proxy>::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}
impl Dispatch<WlRegion, ()> for QueueState {
    fn event(
        _: &mut Self,
        _: &WlRegion,
        _: <WlRegion as Proxy>::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}
impl Dispatch<ExtBackgroundEffectSurfaceV1, ()> for QueueState {
    fn event(
        _: &mut Self,
        _: &ExtBackgroundEffectSurfaceV1,
        _: <ExtBackgroundEffectSurfaceV1 as Proxy>::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}
impl Dispatch<ExtBackgroundEffectManagerV1, ()> for QueueState {
    fn event(
        state: &mut Self,
        _: &ExtBackgroundEffectManagerV1,
        event: ext_background_effect_manager_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let ext_background_effect_manager_v1::Event::Capabilities { flags } = event {
            state.blur_capable = matches!(flags, WEnum::Value(f)
                if f.contains(ext_background_effect_manager_v1::Capability::Blur));
        }
    }
}

fn connect(window: &gtk::ApplicationWindow) -> Option<Glass> {
    // The window may still be hidden, so ask the widget, not its GDK window.
    let display = window.display();
    if display.type_().name() != "GdkWaylandDisplay" {
        return None; // X11 session: no compositor blur protocol to talk to.
    }
    let display_ptr = unsafe { gdk_wayland_display_get_wl_display(display.as_ptr()) };
    if display_ptr.is_null() {
        return None;
    }
    // Safety: the pointer comes from GDK and outlives the window; GDK keeps
    // ownership of the display, which `from_foreign_display` never closes.
    let backend = unsafe { Backend::from_foreign_display(display_ptr.cast()) };
    let conn = Connection::from_backend(backend);

    let (globals, mut queue) = registry_queue_init::<QueueState>(&conn).ok()?;
    let qh = queue.handle();
    let compositor: WlCompositor = globals.bind(&qh, 1..=6, ()).ok()?;
    let manager: ExtBackgroundEffectManagerV1 = globals.bind(&qh, 1..=1, ()).ok()?;
    let mut state = QueueState::default();
    queue.roundtrip(&mut state).ok()?; // receive `capabilities`
    Some(Glass {
        conn,
        queue,
        state,
        compositor,
        manager,
        effect: None,
        enabled: false,
        radius: 0,
        last: None,
    })
}

/// Rectangles covering a `w`×`h` rectangle with rounded corners of radius `r`.
fn rounded_rects(w: i32, h: i32, r: i32) -> Vec<(i32, i32, i32, i32)> {
    let r = r.clamp(0, w.min(h) / 2);
    if r == 0 {
        return vec![(0, 0, w, h)];
    }
    let mut rects = vec![(0, r, w, h - 2 * r)];
    for row in 0..r {
        // Horizontal inset of this pixel row inside the corner arc.
        let dy = (r - row) as f64 - 0.5;
        let inset = r - ((r * r) as f64 - dy * dy).max(0.0).sqrt().round() as i32;
        rects.push((inset, row, w - 2 * inset, 1));
        rects.push((inset, h - 1 - row, w - 2 * inset, 1));
    }
    rects
}

impl Glass {
    /// Makes sure there is an effect on the window's current surface. False
    /// while the window is hidden: there is nothing to attach it to yet.
    fn attach(&mut self, window: &gtk::ApplicationWindow) -> bool {
        let Some(gdk_window) = window.window() else {
            return false;
        };
        let ptr = unsafe { gdk_wayland_window_get_wl_surface(gdk_window.as_ptr()) };
        if ptr.is_null() {
            return false;
        }
        if self.effect.as_ref().is_some_and(|(p, _)| *p == ptr) {
            return true;
        }
        // Safety: the surface comes from GDK, which keeps it while it is shown.
        let surface = unsafe { ObjectId::from_ptr(WlSurface::interface(), ptr.cast()) }
            .ok()
            .and_then(|id| WlSurface::from_id(&self.conn, id).ok());
        let Some(surface) = surface else { return false };
        if let Some((_, old)) = self.effect.take() {
            old.destroy();
        }
        let effect = self
            .manager
            .get_background_effect(&surface, &self.queue.handle(), ());
        self.effect = Some((ptr, effect));
        self.last = None;
        true
    }

    fn apply(&mut self, window: &gtk::ApplicationWindow) {
        if !self.attach(window) {
            return; // Applied by `refresh` once the window is shown.
        }
        let Some((_, effect)) = &self.effect else {
            return;
        };
        let (w, h) = window.size();
        let radius = if window.is_maximized() {
            0
        } else {
            self.radius
        };
        let key = (w, h, radius);
        if self.enabled && self.state.blur_capable {
            if self.last == Some(key) {
                return;
            }
            let qh = self.queue.handle();
            let region = self.compositor.create_region(&qh, ());
            for (x, y, rw, rh) in rounded_rects(w, h, radius) {
                region.add(x, y, rw, rh);
            }
            effect.set_blur_region(Some(&region));
            region.destroy();
            self.last = Some(key);
        } else {
            if self.last.is_none() {
                return;
            }
            effect.set_blur_region(None);
            self.last = None;
        }
        let _ = self.conn.flush();
        // The region takes effect on the surface's next commit.
        window.queue_draw();
    }
}

fn with_glass<R>(
    window: &tauri::WebviewWindow,
    f: impl FnOnce(&mut Glass, &gtk::ApplicationWindow) -> R,
) -> Option<R> {
    let gtk_window = window.gtk_window().ok()?;
    GLASS.with(|slot| {
        let mut slot = slot.borrow_mut();
        if matches!(*slot, Slot::Uninit) {
            *slot = match connect(&gtk_window) {
                Some(g) => Slot::Ready(Box::new(g)),
                None => Slot::Unavailable,
            };
        }
        match &mut *slot {
            Slot::Ready(g) => {
                let _ = g.queue.dispatch_pending(&mut g.state);
                Some(f(g, &gtk_window))
            }
            _ => None,
        }
    })
}

/// Turns the blur on or off. `radius` is the window's CSS corner radius, so
/// the blur does not spill past the rounded corners.
pub fn set(window: &tauri::WebviewWindow, enabled: bool, radius: u32) -> GlassStatus {
    with_glass(window, |g, gw| {
        g.enabled = enabled;
        g.radius = radius.min(64) as i32;
        g.apply(gw);
        // While hidden the blur is only pending, but it will be there on show.
        GlassStatus {
            supported: g.state.blur_capable,
            active: enabled && g.state.blur_capable,
        }
    })
    .unwrap_or(GlassStatus {
        supported: false,
        active: false,
    })
}

/// Drops the blur of a window about to be hidden: its surface goes away, and a
/// later one may get the same address. `refresh` puts the blur back.
pub fn detach() {
    GLASS.with(|slot| {
        if let Slot::Ready(g) = &mut *slot.borrow_mut()
            && let Some((_, effect)) = g.effect.take()
        {
            effect.destroy();
            g.last = None;
        }
    });
}

/// Keeps the blur region in step with the window's size and maximized state,
/// and attaches a blur requested while the window was still hidden.
pub fn refresh(window: &tauri::WebviewWindow) {
    GLASS.with(|slot| {
        if !matches!(*slot.borrow(), Slot::Ready(_)) {
            return;
        }
        let _ = with_glass(window, |g, gw| g.apply(gw));
    });
}

#[cfg(test)]
mod tests {
    use super::rounded_rects;

    #[test]
    fn rounded_region_covers_window_without_corners() {
        assert_eq!(rounded_rects(100, 50, 0), vec![(0, 0, 100, 50)]);
        let rects = rounded_rects(100, 50, 8);
        // Middle band plus one row per corner line, top and bottom.
        assert_eq!(rects.len(), 1 + 2 * 8);
        assert_eq!(rects[0], (0, 8, 100, 34));
        // The outermost row is inset the most; the innermost touches the edge.
        let top_rows: Vec<_> = rects.iter().filter(|r| r.1 < 8).collect();
        assert!(top_rows.iter().all(|r| r.0 >= 0 && r.0 + r.2 <= 100));
        assert!(rects.iter().any(|r| r.1 == 0 && r.0 > 2));
        assert!(rects.iter().any(|r| r.1 == 7 && r.0 <= 1));
    }
}
