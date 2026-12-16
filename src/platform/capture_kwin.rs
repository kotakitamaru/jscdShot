use std::collections::HashMap;
use std::io::{PipeReader, Read};

use image::RgbaImage;
use libwayshot::WayshotConnection;
use zbus::blocking::{Connection, Proxy};
use zbus::zvariant::{Fd, OwnedValue, Value};

use crate::geometry::Rect;
use crate::platform::MonitorCapture;

const SERVICE: &str = "org.kde.KWin";
const PATH: &str = "/org/kde/KWin/ScreenShot2";
const INTERFACE: &str = "org.kde.KWin.ScreenShot2";
const NOT_AUTHORIZED: &str = "org.kde.KWin.ScreenShot2.Error.NoAuthorized";

pub fn capture_all_monitors() -> Result<Vec<MonitorCapture>, String> {
    let wayland = WayshotConnection::new()
        .map_err(|e| format!("Failed to connect to Wayland compositor: {e}"))?;
    let outputs = wayland.get_all_outputs();
    if outputs.is_empty() {
        return Err("No Wayland outputs found".to_string());
    }

    let bus =
        Connection::session().map_err(|e| format!("Failed to connect to session D-Bus: {e}"))?;
    let proxy = Proxy::new(&bus, SERVICE, PATH, INTERFACE)
        .map_err(|e| format!("Failed to reach KWin screenshot service: {e}"))?;

    std::thread::scope(|scope| {
        let handles: Vec<_> = outputs
            .iter()
            .map(|output| {
                let pos = output.logical_position();
                let size = output.logical_size();
                let logical_rect = Rect::new(
                    pos.x as f32,
                    pos.y as f32,
                    size.width as f32,
                    size.height as f32,
                );
                let proxy = &proxy;
                scope.spawn(move || capture_monitor(proxy, &output.name, logical_rect))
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

fn capture_monitor(
    proxy: &Proxy,
    name: &str,
    logical_rect: Rect,
) -> Result<MonitorCapture, String> {
    let fail = |e: String| format!("Failed to capture output '{name}': {e}");

    let (reader, writer) = std::io::pipe().map_err(|e| fail(e.to_string()))?;
    // Drain concurrently: KWin blocks once the pipe buffer is full.
    let pixels = std::thread::spawn(move || read_pixels(reader));

    let options = HashMap::from([("native-resolution", Value::from(true))]);
    let reply: Result<HashMap<String, OwnedValue>, zbus::Error> =
        proxy.call("CaptureScreen", &(name, options, Fd::from(&writer)));
    drop(writer);

    let meta = reply.map_err(|e| fail(describe_error(&e)))?;
    let pixels = pixels
        .join()
        .map_err(|_| fail("pixel reader thread panicked".to_string()))?
        .map_err(|e| fail(e.to_string()))?;

    let rgba = decode_pixels(
        &pixels,
        meta_u32(&meta, "width").map_err(fail)?,
        meta_u32(&meta, "height").map_err(fail)?,
        meta_u32(&meta, "stride").map_err(fail)?,
        meta_u32(&meta, "format").map_err(fail)?,
    )
    .map_err(fail)?;

    let physical_size = rgba.dimensions();
    let scale = if logical_rect.width > 0.0 {
        physical_size.0 as f32 / logical_rect.width
    } else {
        1.0
    };

    Ok(MonitorCapture {
        name: name.to_string(),
        logical_rect,
        physical_size,
        scale,
        rgba,
    })
}

fn read_pixels(mut reader: PipeReader) -> std::io::Result<Vec<u8>> {
    let mut pixels = Vec::new();
    reader.read_to_end(&mut pixels)?;
    Ok(pixels)
}

fn describe_error(error: &zbus::Error) -> String {
    match error {
        zbus::Error::MethodError(name, _, _) if name.as_str() == NOT_AUTHORIZED => {
            "KWin denied screenshot access. Install the jscdShot.desktop file described in the \
             README (KDE Plasma Setup); its Exec must be the absolute path of this binary"
                .to_string()
        }
        _ => error.to_string(),
    }
}

fn meta_u32(meta: &HashMap<String, OwnedValue>, key: &str) -> Result<u32, String> {
    meta.get(key)
        .and_then(|value| u32::try_from(value).ok())
        .ok_or_else(|| format!("KWin reply has no valid '{key}'"))
}

/// `format` is a `QImage::Format` value.
pub fn decode_pixels(
    data: &[u8],
    width: u32,
    height: u32,
    stride: u32,
    format: u32,
) -> Result<RgbaImage, String> {
    let is_bgr = match format {
        4..=6 => true,
        16..=18 => false,
        _ => return Err(format!("Unsupported KWin pixel format {format}")),
    };

    let row_len = width as usize * 4;
    let stride = stride as usize;
    if row_len == 0 || height == 0 || stride < row_len {
        return Err(format!(
            "Invalid KWin image layout: {width}x{height}, stride {stride}"
        ));
    }
    if data.len() < stride * (height as usize - 1) + row_len {
        return Err(format!("KWin sent incomplete image: {} bytes", data.len()));
    }

    let mut rgba = Vec::with_capacity(row_len * height as usize);
    for row in data.chunks(stride).take(height as usize) {
        rgba.extend_from_slice(&row[..row_len]);
    }
    for pixel in rgba.as_chunks_mut::<4>().0 {
        if is_bgr {
            pixel.swap(0, 2);
        }
        pixel[3] = 255;
    }

    RgbaImage::from_raw(width, height, rgba)
        .ok_or_else(|| "KWin image size mismatch".to_string())
}
