//! The color of the window, painted by GTK under the web view.
//!
//! While the window is being stretched, the page is always a few frames behind
//! and the new area has nothing on it yet. Painted by the page, the color was
//! missing there, and a strip of bare blur (or of the desktop) showed through.
//!
//! Everything here runs on the GTK main thread.

use gtk::cairo::Context;
use gtk::glib::Propagation;
use gtk::prelude::*;
use std::cell::Cell;
use std::f64::consts::{FRAC_PI_2, PI};

/// Red, green, blue and alpha, from 0 to 255.
pub type Rgba = [u8; 4];

thread_local! {
    static PAINT: Cell<Option<(Rgba, u32)>> = const { Cell::new(None) };
}

/// Starts painting under the content of the window.
pub fn install(win: &tauri::WebviewWindow) {
    let Ok(content) = win.default_vbox() else {
        return;
    };
    content.connect_draw(|content, context| {
        // Until the page shows up, this would be taken for its first paint.
        if let (Some((color, radius)), false) = (PAINT.get(), crate::first_frame::held()) {
            let window = content.toplevel().and_downcast::<gtk::Window>();
            let square = window.is_some_and(|w| w.is_maximized());
            let size = (content.allocated_width(), content.allocated_height());
            paint(context, size, color, if square { 0 } else { radius });
        }
        Propagation::Proceed
    });
}

/// Changes the color. `radius` is the window's CSS corner radius.
pub fn set(win: &tauri::WebviewWindow, color: Rgba, radius: u32) {
    if PAINT.replace(Some((color, radius))) != Some((color, radius))
        && let Ok(content) = win.default_vbox()
    {
        content.queue_draw();
    }
}

fn paint(context: &Context, (width, height): (i32, i32), color: Rgba, radius: u32) {
    let (w, h) = (f64::from(width), f64::from(height));
    let r = f64::from(radius).min(w / 2.0).min(h / 2.0);
    let [red, green, blue, alpha] = color.map(|c| f64::from(c) / 255.0);
    context.set_source_rgba(red, green, blue, alpha);
    context.new_path();
    context.arc(w - r, r, r, -FRAC_PI_2, 0.0);
    context.arc(w - r, h - r, r, 0.0, FRAC_PI_2);
    context.arc(r, h - r, r, FRAC_PI_2, PI);
    context.arc(r, r, r, PI, PI + FRAC_PI_2);
    context.close_path();
    let _ = context.fill();
    context.new_path();
}

#[cfg(test)]
mod tests {
    use super::paint;
    use gtk::cairo::{Context, Format, ImageSurface};

    #[test]
    fn paints_up_to_the_edges_but_not_the_corners() {
        let mut surface = ImageSurface::create(Format::ARgb32, 40, 30).unwrap();
        let context = Context::new(&surface).unwrap();
        paint(&context, (40, 30), [255, 255, 255, 194], 8);
        drop(context);
        let stride = surface.stride() as usize;
        let data = surface.data().unwrap();
        // White: every byte of the pixel is the alpha.
        let alpha = |x: usize, y: usize| data[y * stride + x * 4];
        assert_eq!(alpha(20, 15), 194);
        assert_eq!(alpha(39, 15), 194);
        assert_eq!(alpha(20, 29), 194);
        for (x, y) in [(0, 0), (39, 0), (0, 29), (39, 29)] {
            assert_eq!(alpha(x, y), 0);
        }
    }
}
