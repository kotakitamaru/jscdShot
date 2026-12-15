use libwayshot::WayshotConnection;

use crate::geometry::Rect;
use crate::platform::MonitorCapture;

/// Captures every connected Wayland output in parallel via `zwlr_screencopy_manager_v1` / `ext-image-copy`.
pub fn capture_all_monitors() -> Result<Vec<MonitorCapture>, String> {
    let conn = WayshotConnection::new()
        .map_err(|e| format!("Failed to connect to Wayland compositor for capture: {e}"))?;

    let outputs = conn.get_all_outputs().to_vec();
    if outputs.is_empty() {
        return Err("No Wayland outputs found".to_string());
    }

    // Clone lightweight per-thread connections sharing the Wayland socket so monitors capture concurrently.
    let worker_conns: Vec<WayshotConnection> = (0..outputs.len())
        .map(|_| conn.try_clone())
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| format!("Failed to clone Wayshot connection: {e}"))?;

    std::thread::scope(|scope| {
        let handles: Vec<_> = outputs
            .into_iter()
            .zip(worker_conns)
            .map(|(output, worker_conn)| {
                scope.spawn(move || {
                    let img = worker_conn
                        .screenshot_single_output(&output, false)
                        .map_err(|e| format!("Failed to capture output '{}': {e}", output.name))?;
                    let rgba = img.into_rgba8();

                    let pos = output.logical_position();
                    let size = output.logical_size();
                    let logical_rect = Rect::new(
                        pos.x as f32,
                        pos.y as f32,
                        size.width as f32,
                        size.height as f32,
                    );

                    let (phys_w, phys_h) = rgba.dimensions();
                    let scale = if logical_rect.width > 0.0 {
                        phys_w as f32 / logical_rect.width
                    } else {
                        1.0
                    };

                    Ok(MonitorCapture {
                        name: output.name,
                        logical_rect,
                        physical_size: (phys_w, phys_h),
                        scale,
                        rgba,
                    })
                })
            })
            .collect();

        handles
            .into_iter()
            .map(|h| {
                h.join()
                    .map_err(|_| "Monitor capture worker thread panicked".to_string())?
            })
            .collect()
    })
}
