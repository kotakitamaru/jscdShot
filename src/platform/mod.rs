pub mod capture_kwin;
pub mod capture_wlr;
pub mod clipboard_wl;
pub mod notify;
pub mod shell_wl;

use crate::geometry::{Point, Rect};

#[derive(Clone)]
pub struct MonitorCapture {
    pub name: String,
    pub logical_rect: Rect,
    pub physical_size: (u32, u32),
    pub scale: f32,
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
    let desktop = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
    if is_kde(&desktop) {
        capture_kwin::capture_all_monitors()
    } else {
        capture_wlr::capture_all_monitors()
    }
}

pub fn is_kde(current_desktop: &str) -> bool {
    current_desktop.split(':').any(|name| name == "KDE")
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
