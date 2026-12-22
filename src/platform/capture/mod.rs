mod kwin;
mod wlr;

pub use kwin::decode_pixels;

use image::RgbaImage;
use libwayshot::WayshotConnection;
use libwayshot::output::OutputInfo;

use crate::capture::MonitorCapture;
use crate::geometry::Rect;
use crate::platform::{is_kde, session_bus};

pub fn all_monitors() -> Result<Vec<MonitorCapture>, String> {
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
            move || kwin::capture(bus, &output.name)
        });
        capture_parallel(outputs, jobs.collect())
    } else {
        // Wayshot connections cannot be shared between threads, so every job owns a clone.
        let jobs = outputs.iter().map(|output| {
            let connection = wayland.try_clone()?;
            Ok(move || wlr::capture(&connection, output))
        });
        let jobs = jobs
            .collect::<libwayshot::Result<_>>()
            .map_err(|e| format!("Failed to clone Wayland connection: {e}"))?;
        capture_parallel(outputs, jobs)
    }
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
