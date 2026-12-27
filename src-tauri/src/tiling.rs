//! Tells the page when a tiling window manager holds the window.
//!
//! Everything here runs on the GTK main thread, except `HELD` reads.

use gtk::gdk::WindowState;
use gtk::glib::Propagation;
use gtk::prelude::*;
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::Emitter;

static HELD: AtomicBool = AtomicBool::new(false);

/// Emitted with a boolean each time the answer changes.
const EVENT: &str = "window-tiled";

/// Tiling window managers report all four edges. A window snapped to half or a
/// quarter of the screen has free edges, and keeps its corners.
fn held_on_all_sides(state: WindowState) -> bool {
    state.contains(
        WindowState::TOP_TILED
            | WindowState::RIGHT_TILED
            | WindowState::BOTTOM_TILED
            | WindowState::LEFT_TILED,
    )
}

pub fn install(win: &tauri::WebviewWindow) {
    let Ok(window) = win.gtk_window() else {
        return;
    };
    let win = win.clone();
    window.connect_window_state_event(move |_, event| {
        let held = held_on_all_sides(event.new_window_state());
        if HELD.swap(held, Ordering::SeqCst) != held {
            let _ = win.emit(EVENT, held);
        }
        Propagation::Proceed
    });
}

pub fn held() -> bool {
    HELD.load(Ordering::SeqCst)
}

#[cfg(test)]
mod tests {
    use super::held_on_all_sides;
    use gtk::gdk::WindowState;

    #[test]
    fn only_a_window_held_on_all_sides_counts_as_tiled() {
        let left_half = WindowState::TILED
            | WindowState::TOP_TILED
            | WindowState::BOTTOM_TILED
            | WindowState::LEFT_TILED;
        assert!(!held_on_all_sides(WindowState::empty()));
        assert!(!held_on_all_sides(WindowState::MAXIMIZED));
        assert!(!held_on_all_sides(left_half));
        assert!(held_on_all_sides(left_half | WindowState::RIGHT_TILED));
    }
}
