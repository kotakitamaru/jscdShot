use image::codecs::png::{CompressionType, FilterType as PngFilterType, PngEncoder};
use image::imageops::{self, FilterType};
use image::{ExtendedColorType, ImageEncoder, RgbaImage};

use crate::geometry::Rect;
use crate::platform::MonitorCapture;

/// Composites the selected global logical rectangle across all intersecting monitors
/// (preserving full physical resolution and handling mixed DPI scales) and encodes as PNG.
pub fn export_selection_png(
    monitors: &[MonitorCapture],
    selection: Rect,
) -> Result<Vec<u8>, String> {
    let image = composite_selection(monitors, selection)?;
    encode_png(&image)
}

pub fn composite_selection(
    monitors: &[MonitorCapture],
    selection: Rect,
) -> Result<RgbaImage, String> {
    let intersecting: Vec<(&MonitorCapture, Rect)> = monitors
        .iter()
        .filter_map(|m| selection.intersect(&m.logical_rect).map(|inter| (m, inter)))
        .collect();

    if intersecting.is_empty() {
        return Err("Selection does not intersect any monitor".to_string());
    }

    let export_scale = intersecting
        .iter()
        .map(|(m, _)| m.scale)
        .fold(1.0_f32, f32::max);

    let out_w = (selection.width * export_scale).round().max(1.0) as u32;
    let out_h = (selection.height * export_scale).round().max(1.0) as u32;
    let mut out = RgbaImage::new(out_w, out_h);

    for (mon, inter) in intersecting {
        let (phys_w, phys_h) = mon.physical_size;
        if phys_w == 0 || phys_h == 0 {
            continue;
        }

        let local = inter.to_local(&mon.logical_rect);
        let sx = (local.x * mon.scale)
            .round()
            .clamp(0.0, (phys_w - 1) as f32) as u32;
        let sy = (local.y * mon.scale)
            .round()
            .clamp(0.0, (phys_h - 1) as f32) as u32;
        let sw = ((local.width * mon.scale).round().max(1.0) as u32).min(phys_w - sx);
        let sh = ((local.height * mon.scale).round().max(1.0) as u32).min(phys_h - sy);

        let dx = ((inter.x - selection.x) * export_scale).round() as i64;
        let dy = ((inter.y - selection.y) * export_scale).round() as i64;
        let dw = (inter.width * export_scale).round().max(1.0) as u32;
        let dh = (inter.height * export_scale).round().max(1.0) as u32;

        let cropped = imageops::crop_imm(&mon.rgba, sx, sy, sw, sh).to_image();
        if sw == dw && sh == dh {
            imageops::replace(&mut out, &cropped, dx, dy);
        } else {
            let resized = imageops::resize(&cropped, dw, dh, FilterType::CatmullRom);
            imageops::replace(&mut out, &resized, dx, dy);
        }
    }

    Ok(out)
}

fn encode_png(image: &RgbaImage) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    let encoder = PngEncoder::new_with_quality(
        &mut bytes,
        CompressionType::Fast,
        PngFilterType::Adaptive,
    );
    encoder
        .write_image(
            image.as_raw(),
            image.width(),
            image.height(),
            ExtendedColorType::Rgba8,
        )
        .map_err(|e| format!("Failed to encode PNG: {e}"))?;
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    fn solid_monitor(name: &str, logical: Rect, scale: f32, color: [u8; 4]) -> MonitorCapture {
        let pw = (logical.width * scale).round() as u32;
        let ph = (logical.height * scale).round() as u32;
        let rgba = RgbaImage::from_pixel(pw, ph, Rgba(color));
        MonitorCapture {
            name: name.to_string(),
            logical_rect: logical,
            physical_size: (pw, ph),
            scale,
            rgba,
        }
    }

    #[test]
    fn stitches_two_monitors_with_different_sizes_and_scales() {
        // Left: 100x100 logical @ 1x (red)
        // Right: 100x80 logical @ 2x (blue), starting at x=100, y=20
        let left = solid_monitor("DP-1", Rect::new(0.0, 0.0, 100.0, 100.0), 1.0, [255, 0, 0, 255]);
        let right = solid_monitor("DP-2", Rect::new(100.0, 20.0, 100.0, 80.0), 2.0, [0, 0, 255, 255]);

        // Selection spans x=[80..120], y=[0..60] (40x60 logical -> 80x120 @ 2x)
        let sel = Rect::new(80.0, 0.0, 40.0, 60.0);
        let stitched = composite_selection(&[left, right], sel).unwrap();
        assert_eq!(stitched.dimensions(), (80, 120));

        // Left half (x=10, y=10): red from DP-1
        assert_eq!(stitched.get_pixel(10, 10).0, [255, 0, 0, 255]);
        // Top-right dead corner (x=60, y=10 -> global y=5, above DP-2's y=20): transparent
        assert_eq!(stitched.get_pixel(60, 10).0, [0, 0, 0, 0]);
        // Bottom-right (x=60, y=80 -> global y=40, inside DP-2): blue from DP-2
        assert_eq!(stitched.get_pixel(60, 80).0, [0, 0, 255, 255]);

        let png = encode_png(&stitched).unwrap();
        assert!(png.starts_with(b"\x89PNG\r\n\x1a\n"));
    }
}
