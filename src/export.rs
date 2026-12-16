use image::codecs::png::{CompressionType, FilterType as PngFilterType, PngEncoder};
use image::{ExtendedColorType, ImageEncoder, RgbaImage};
use tiny_skia::{
    FillRule, LineCap, LineJoin, PathBuilder, Pixmap, PremultipliedColorU8, Stroke, Transform,
};

use crate::annotations::Annotation;
use crate::annotations::paint::{Paint, Shape, shapes_of};
use crate::annotations::shapes::PathSegment;
use crate::blur::Mosaic;
use crate::capture::{MonitorCapture, composite};
use crate::geometry::Rect;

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

    let transform =
        Transform::from_translate(-selection.x, -selection.y).post_scale(export_scale, export_scale);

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

fn draw_shape(pixmap: &mut Pixmap, shape: &Shape, transform: Transform) {
    let mut builder = PathBuilder::new();
    for segment in &shape.path {
        match *segment {
            PathSegment::Move(p) => builder.move_to(p.x, p.y),
            PathSegment::Line(p) => builder.line_to(p.x, p.y),
            PathSegment::Quad(c, p) => builder.quad_to(c.x, c.y, p.x, p.y),
            PathSegment::Cubic(a, b, p) => builder.cubic_to(a.x, a.y, b.x, b.y, p.x, p.y),
            PathSegment::Close => builder.close(),
        }
    }
    let Some(path) = builder.finish() else {
        return;
    };

    let [r, g, b, a] = shape.color;
    let mut color = tiny_skia::Paint::default();
    color.set_color_rgba8(r, g, b, a);

    match shape.paint {
        Paint::Fill => pixmap.fill_path(&path, &color, FillRule::Winding, transform, None),
        Paint::Stroke(width) => {
            let stroke = Stroke {
                width,
                line_cap: LineCap::Round,
                line_join: LineJoin::Round,
                ..Stroke::default()
            };
            pixmap.stroke_path(&path, &color, &stroke, transform, None);
        }
    }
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
