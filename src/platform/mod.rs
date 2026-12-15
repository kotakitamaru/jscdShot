pub mod capture_wlr;
pub mod clipboard_wl;
pub mod shell_wl;

use crate::geometry::{Point, Rect};

/// Snapshot of a single physical monitor taken right before freezing the screen.
#[derive(Clone)]
pub struct MonitorCapture {
    /// Wayland output name (e.g. "DP-1", "HDMI-A-1").
    pub name: String,
    /// Position and size in global compositor logical coordinates.
    pub logical_rect: Rect,
    /// Upright captured pixel dimensions (post-transform).
    pub physical_size: (u32, u32),
    /// Effective scale factor (`physical_width / logical_width`).
    pub scale: f32,
    /// Raw RGBA8 pixel data (upright, matching `physical_size`).
    pub rgba: image::RgbaImage,
}

impl MonitorCapture {
    pub fn local_to_global(&self, local: Point) -> Point {
        Point::new(local.x + self.logical_rect.x, local.y + self.logical_rect.y)
    }

    pub fn global_to_local(&self, global: Point) -> Point {
        Point::new(global.x - self.logical_rect.x, global.y - self.logical_rect.y)
    }
}

pub fn capture_all_monitors() -> Result<Vec<MonitorCapture>, String> {
    capture_wlr::capture_all_monitors()
}

pub fn copy_png(png_bytes: &[u8]) -> Result<(), String> {
    clipboard_wl::copy_png(png_bytes)
}

pub fn serve_clipboard_from_stdin() -> Result<(), String> {
    clipboard_wl::serve_clipboard_from_stdin()
}

pub fn run_overlay(monitors: Vec<MonitorCapture>) -> Result<(), String> {
    shell_wl::run_overlay(monitors)
}
