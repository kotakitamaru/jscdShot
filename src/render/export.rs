use image::codecs::png::{CompressionType, FilterType as PngFilterType, PngEncoder};
use image::{ExtendedColorType, ImageEncoder, RgbaImage};
use tiny_skia::{FilterQuality, Pixmap, PixmapPaint, PixmapRef, PremultipliedColorU8, Transform};

use crate::annotations::Annotation;
use crate::annotations::paint::shapes_of;
use crate::capture::{MonitorCapture, composite};
use crate::geometry::Rect;
use crate::render::blur::Mosaic;
use crate::render::raster::draw_shape;
use crate::render::shadow::Shadow;

pub fn export_selection_png(
    monitors: &[MonitorCapture],
    selection: Rect,
    annotations: &[Annotation],
) -> Result<Vec<u8>, String> {
    let (mut image, export_scale) = composite(monitors, selection)?;
    paint_blurs(&mut image, monitors, selection, export_scale, annotations);
    if !annotations.is_empty() {
        rasterize_annotations(&mut image, selection, export_scale, annotations)?;
    }
    encode_png(&image)
}

fn paint_blurs(
    image: &mut RgbaImage,
    monitors: &[MonitorCapture],
    selection: Rect,
    export_scale: f32,
    annotations: &[Annotation],
) {
    for annotation in annotations {
        let Annotation::Blur { rect, style, .. } = annotation else {
            continue;
        };
        if let Some(mosaic) = Mosaic::new(monitors, *rect, style.stroke_width) {
            let target = Rect::new(
                (rect.x - selection.x) * export_scale,
                (rect.y - selection.y) * export_scale,
                rect.width * export_scale,
                rect.height * export_scale,
            );
            mosaic.paint(image, target);
        }
    }
}

pub fn rasterize_annotations(
    image: &mut RgbaImage,
    selection: Rect,
    export_scale: f32,
    annotations: &[Annotation],
) -> Result<(), String> {
    let (w, h) = image.dimensions();
    let mut pixmap = Pixmap::new(w, h)
        .ok_or_else(|| format!("Failed to allocate tiny-skia pixmap ({w}x{h})"))?;

    let dst = pixmap.pixels_mut();
    for (src_px, dst_px) in image.pixels().zip(dst.iter_mut()) {
        let [r, g, b, a] = src_px.0;
        *dst_px = premultiply_u8(r, g, b, a);
    }

    let transform = Transform::from_translate(-selection.x, -selection.y)
        .post_scale(export_scale, export_scale);

    for shadow in annotations.iter().filter_map(|a| Shadow::of(a, selection)) {
        draw_shadow(&mut pixmap, &shadow, transform);
    }
    for shape in annotations.iter().flat_map(shapes_of) {
        draw_shape(&mut pixmap, &shape, transform);
    }

    for (src_px, dst_px) in pixmap.pixels().iter().zip(image.pixels_mut()) {
        let c = src_px.demultiply();
        dst_px.0 = [c.red(), c.green(), c.blue(), c.alpha()];
    }

    Ok(())
}

fn premultiply_u8(r: u8, g: u8, b: u8, a: u8) -> PremultipliedColorU8 {
    if a == 255 {
        PremultipliedColorU8::from_rgba(r, g, b, 255).unwrap()
    } else if a == 0 {
        PremultipliedColorU8::TRANSPARENT
    } else {
        let af = a as u16;
        let pr = ((r as u16 * af + 127) / 255) as u8;
        let pg = ((g as u16 * af + 127) / 255) as u8;
        let pb = ((b as u16 * af + 127) / 255) as u8;
        PremultipliedColorU8::from_rgba(pr, pg, pb, a).unwrap()
    }
}

fn draw_shadow(pixmap: &mut Pixmap, shadow: &Shadow, transform: Transform) {
    let (width, height) = shadow.image.dimensions();
    // Black needs no premultiplying.
    let Some(image) = PixmapRef::from_bytes(shadow.image.as_raw(), width, height) else {
        return;
    };
    let paint = PixmapPaint {
        quality: FilterQuality::Bilinear,
        ..PixmapPaint::default()
    };
    let placement = Transform::from_scale(1.0 / shadow.scale, 1.0 / shadow.scale)
        .post_translate(shadow.area.x, shadow.area.y)
        .post_concat(transform);
    pixmap.draw_pixmap(0, 0, image, &paint, placement, None);
}

fn encode_png(image: &RgbaImage) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    let encoder =
        PngEncoder::new_with_quality(&mut bytes, CompressionType::Fast, PngFilterType::Adaptive);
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
