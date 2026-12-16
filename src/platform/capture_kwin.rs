use std::collections::HashMap;
use std::io::{PipeReader, Read};

use image::RgbaImage;
use zbus::blocking::Connection;
use zbus::zvariant::{Fd, OwnedValue, Value};

const SERVICE: &str = "org.kde.KWin";
const PATH: &str = "/org/kde/KWin/ScreenShot2";
const INTERFACE: &str = "org.kde.KWin.ScreenShot2";
const NOT_AUTHORIZED: &str = "org.kde.KWin.ScreenShot2.Error.NoAuthorized";

pub fn connect() -> Result<Connection, String> {
    Connection::session().map_err(|e| format!("Failed to connect to session D-Bus: {e}"))
}

pub fn capture(bus: &Connection, output_name: &str) -> Result<RgbaImage, String> {
    let (reader, writer) = std::io::pipe().map_err(|e| e.to_string())?;
    // Drain concurrently: KWin blocks once the pipe buffer is full.
    let pixels = std::thread::spawn(move || read_pixels(reader));

    let options = HashMap::from([("native-resolution", Value::from(true))]);
    let reply = bus.call_method(
        Some(SERVICE),
        PATH,
        Some(INTERFACE),
        "CaptureScreen",
        &(output_name, options, Fd::from(&writer)),
    );
    drop(writer);

    let reply = reply.map_err(|e| describe_error(&e))?;
    let meta: HashMap<String, OwnedValue> =
        reply.body().deserialize().map_err(|e| e.to_string())?;
    let pixels = pixels
        .join()
        .map_err(|_| "pixel reader thread panicked".to_string())?
        .map_err(|e| e.to_string())?;

    decode_pixels(
        &pixels,
        meta_u32(&meta, "width")?,
        meta_u32(&meta, "height")?,
        meta_u32(&meta, "stride")?,
        meta_u32(&meta, "format")?,
    )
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
