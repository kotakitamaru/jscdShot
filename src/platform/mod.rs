pub mod capture_kwin;
pub mod capture_wlr;
pub mod clipboard_wl;
pub mod gpu;
pub mod notify;
pub mod shell_wl;
pub mod update;
pub mod windows;
pub mod windows_hyprland;
pub mod windows_kwin;

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::LazyLock;

use image::RgbaImage;
use libwayshot::WayshotConnection;
use libwayshot::output::OutputInfo;
use zbus::blocking::Connection;

use crate::capture::MonitorCapture;
use crate::geometry::Rect;

pub fn capture_all_monitors() -> Result<Vec<MonitorCapture>, String> {
    let wayland = WayshotConnection::new()
        .map_err(|e| format!("Failed to connect to Wayland compositor: {e}"))?;
    let outputs = wayland.get_all_outputs();
    if outputs.is_empty() {
        return Err("No Wayland outputs found".to_string());
    }

    if is_kde() {
        let bus = session_bus()?;
        let jobs = outputs.iter().map(|output| {
            let bus = &bus;
            move || capture_kwin::capture(bus, &output.name)
        });
        capture_parallel(outputs, jobs.collect())
    } else {
        // Wayshot connections cannot be shared between threads, so every job owns a clone.
        let jobs = outputs.iter().map(|output| {
            let connection = wayland.try_clone()?;
            Ok(move || capture_wlr::capture(&connection, output))
        });
        let jobs = jobs
            .collect::<libwayshot::Result<_>>()
            .map_err(|e| format!("Failed to clone Wayland connection: {e}"))?;
        capture_parallel(outputs, jobs)
    }
}

/// Best effort: starts this program again for work that outlives the overlay.
fn spawn_helper(args: impl IntoIterator<Item = impl AsRef<OsStr>>) -> Option<Child> {
    Command::new(own_path()?)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .ok()
}

/// Read once at startup, because Linux reports a different path after an update replaces the file.
fn own_path() -> Option<&'static Path> {
    static PATH: LazyLock<Option<PathBuf>> = LazyLock::new(|| std::env::current_exe().ok());
    PATH.as_deref()
}

fn session_bus() -> Result<Connection, String> {
    Connection::session().map_err(|e| format!("Failed to connect to session D-Bus: {e}"))
}

fn is_kde() -> bool {
    std::env::var("XDG_CURRENT_DESKTOP").is_ok_and(|desktop| names_kde(&desktop))
}

pub fn names_kde(current_desktop: &str) -> bool {
    current_desktop.split(':').any(|name| name == "KDE")
}

fn capture_parallel(
    outputs: &[OutputInfo],
    jobs: Vec<impl FnOnce() -> Result<RgbaImage, String> + Send>,
) -> Result<Vec<MonitorCapture>, String> {
    let images: Vec<_> = std::thread::scope(|scope| {
        let workers: Vec<_> = jobs.into_iter().map(|job| scope.spawn(job)).collect();
        workers.into_iter().map(|worker| worker.join()).collect()
    });

    outputs
        .iter()
        .zip(images)
        .map(|(output, image)| {
            let rgba = image
                .unwrap_or_else(|_| Err("capture thread panicked".to_string()))
                .map_err(|e| format!("Failed to capture output '{}': {e}", output.name))?;
            let pos = output.logical_position();
            let size = output.logical_size();
            let logical_rect = Rect::new(
                pos.x as f32,
                pos.y as f32,
                size.width as f32,
                size.height as f32,
            );
            Ok(MonitorCapture::new(output.name.clone(), logical_rect, rgba))
        })
        .collect()
}
