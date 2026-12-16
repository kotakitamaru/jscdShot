use image::RgbaImage;
use image::imageops::{self, FilterType};

use crate::geometry::{Point, Rect};

#[derive(Clone)]
pub struct MonitorCapture {
    pub name: String,
    pub logical_rect: Rect,
    /// Image pixels per logical pixel.
    pub scale: f32,
    pub rgba: RgbaImage,
}

impl MonitorCapture {
    pub fn new(name: String, logical_rect: Rect, rgba: RgbaImage) -> Self {
        let scale = if logical_rect.width > 0.0 {
            rgba.width() as f32 / logical_rect.width
        } else {
            1.0
        };
        Self {
            name,
            logical_rect,
            scale,
            rgba,
        }
    }

    pub fn local_to_global(&self, local: Point) -> Point {
        Point::new(local.x + self.logical_rect.x, local.y + self.logical_rect.y)
    }

    pub fn global_to_local(&self, global: Point) -> Point {
        Point::new(
            global.x - self.logical_rect.x,
            global.y - self.logical_rect.y,
        )
    }
}

/// Stitches the part of every monitor inside `selection` into one image, at the highest scale
/// among them. Returns the image and that scale.
pub fn composite(monitors: &[MonitorCapture], selection: Rect) -> Result<(RgbaImage, f32), String> {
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
        let (phys_w, phys_h) = mon.rgba.dimensions();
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

    Ok((out, export_scale))
}
