use image::codecs::png::{CompressionType, FilterType as PngFilterType, PngEncoder};
use image::imageops::{self, FilterType};
use image::{ExtendedColorType, ImageEncoder, RgbaImage};
use tiny_skia::{
    Color, FillRule, LineCap, LineJoin, Paint, PathBuilder, Pixmap, PremultipliedColorU8, Stroke,
    Transform,
};

use crate::annotations::badge;
use crate::annotations::rough::{self, RoughStroke};
use crate::annotations::shapes;
use crate::annotations::text::{self, PathSegment};
use crate::annotations::{Annotation, Style};
use crate::blur::Mosaic;
use crate::geometry::Rect;
use crate::platform::MonitorCapture;

pub fn export_selection_png(
    monitors: &[MonitorCapture],
    selection: Rect,
    annotations: &[Annotation],
) -> Result<Vec<u8>, String> {
    let (mut image, export_scale) = composite_selection(monitors, selection)?;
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

pub fn composite_selection(
    monitors: &[MonitorCapture],
    selection: Rect,
) -> Result<(RgbaImage, f32), String> {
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

    Ok((out, export_scale))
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

    for annotation in annotations {
        draw_annotation(&mut pixmap, annotation, transform);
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

fn paint_for(style: Style) -> Paint<'static> {
    let [r, g, b, a] = style.color;
    let mut paint = Paint::default();
    paint.set_color(Color::from_rgba8(r, g, b, a));
    paint.anti_alias = true;
    paint
}

fn stroke_for(style: Style) -> Stroke {
    Stroke {
        width: style.stroke_width,
        line_cap: LineCap::Round,
        line_join: LineJoin::Round,
        ..Stroke::default()
    }
}

fn draw_rough_strokes(
    pixmap: &mut Pixmap,
    strokes: &[RoughStroke],
    mut style: Style,
    transform: Transform,
) {
    style.stroke_width = (style.stroke_width * 0.85).max(1.0);
    let paint = paint_for(style);
    let stroke = stroke_for(style);
    for rs in strokes {
        if rs.segments.is_empty() {
            continue;
        }
        let mut pb = PathBuilder::new();
        pb.move_to(rs.start.x, rs.start.y);
        for seg in &rs.segments {
            pb.cubic_to(seg.c1.x, seg.c1.y, seg.c2.x, seg.c2.y, seg.to.x, seg.to.y);
        }
        if let Some(path) = pb.finish() {
            pixmap.stroke_path(&path, &paint, &stroke, transform, None);
        }
    }
}

fn fill_outline(pixmap: &mut Pixmap, outline: &[PathSegment], style: Style, transform: Transform) {
    let mut pb = PathBuilder::new();
    for segment in outline {
        match *segment {
            PathSegment::Move(p) => pb.move_to(p.x, p.y),
            PathSegment::Line(p) => pb.line_to(p.x, p.y),
            PathSegment::Quad(c, p) => pb.quad_to(c.x, c.y, p.x, p.y),
            PathSegment::Cubic(a, b, p) => pb.cubic_to(a.x, a.y, b.x, b.y, p.x, p.y),
            PathSegment::Close => pb.close(),
        }
    }
    if let Some(path) = pb.finish() {
        pixmap.fill_path(&path, &paint_for(style), FillRule::Winding, transform, None);
    }
}

fn draw_annotation(pixmap: &mut Pixmap, annotation: &Annotation, transform: Transform) {
    match annotation {
        Annotation::Blur { .. } => {}
        Annotation::Text {
            pos,
            content,
            style,
        } => {
            let outline = text::outline(content, *pos, *style);
            fill_outline(pixmap, &outline, *style, transform);
        }
        Annotation::Number {
            center,
            value,
            style,
        } => {
            let badge = badge::number_badge(*center, *value, *style);
            let digit_style = Style {
                color: badge.digit_color,
                ..*style
            };
            fill_outline(pixmap, &badge.circle, *style, transform);
            draw_rough_strokes(pixmap, &badge.ring, badge.ring_style, transform);
            fill_outline(pixmap, &badge.digits, digit_style, transform);
        }
        Annotation::Freehand {
            points,
            times_ms,
            style,
        } => {
            if points.len() < 2 {
                return;
            }
            if style.sketchy {
                if let Some(outline) =
                    rough::freehand_outline(points, times_ms, style.stroke_width)
                {
                    let mut pb = PathBuilder::new();
                    pb.move_to(outline.start.x, outline.start.y);
                    for seg in &outline.segments {
                        pb.cubic_to(seg.c1.x, seg.c1.y, seg.c2.x, seg.c2.y, seg.to.x, seg.to.y);
                    }
                    pb.close();
                    if let Some(path) = pb.finish() {
                        pixmap.fill_path(
                            &path,
                            &paint_for(*style),
                            FillRule::Winding,
                            transform,
                            None,
                        );
                    }
                }
                return;
            }
            let mut pb = PathBuilder::new();
            pb.move_to(points[0].x, points[0].y);
            for p in &points[1..] {
                pb.line_to(p.x, p.y);
            }
            if let Some(path) = pb.finish() {
                pixmap.stroke_path(&path, &paint_for(*style), &stroke_for(*style), transform, None);
            }
        }
        Annotation::Line { start, end, style } => {
            if style.sketchy {
                let strokes = rough::rough_line(*start, *end, style.stroke_width, style.seed);
                draw_rough_strokes(pixmap, &strokes, *style, transform);
                return;
            }
            let mut pb = PathBuilder::new();
            pb.move_to(start.x, start.y);
            pb.line_to(end.x, end.y);
            if let Some(path) = pb.finish() {
                pixmap.stroke_path(&path, &paint_for(*style), &stroke_for(*style), transform, None);
            }
        }
        Annotation::Arrow { start, end, style } => {
            if style.sketchy {
                let strokes = rough::rough_arrow(*start, *end, style.stroke_width, style.seed);
                draw_rough_strokes(pixmap, &strokes, *style, transform);
                return;
            }
            let Some(geo) = shapes::arrow_geometry(*start, *end, style.stroke_width) else {
                return;
            };
            let paint = paint_for(*style);

            let mut shaft = PathBuilder::new();
            shaft.move_to(start.x, start.y);
            shaft.line_to(geo.shaft_end.x, geo.shaft_end.y);
            if let Some(path) = shaft.finish() {
                pixmap.stroke_path(&path, &paint, &stroke_for(*style), transform, None);
            }

            let mut head = PathBuilder::new();
            head.move_to(geo.head[0].x, geo.head[0].y);
            head.line_to(geo.head[1].x, geo.head[1].y);
            head.line_to(geo.head[2].x, geo.head[2].y);
            head.close();
            if let Some(path) = head.finish() {
                pixmap.fill_path(&path, &paint, FillRule::Winding, transform, None);
            }
        }
        Annotation::Rect { rect, style } => {
            if style.sketchy {
                let strokes = rough::rough_rect(*rect, style.stroke_width, style.seed);
                draw_rough_strokes(pixmap, &strokes, *style, transform);
                return;
            }
            let Some(skia_rect) = tiny_skia::Rect::from_xywh(
                rect.x,
                rect.y,
                rect.width.max(0.1),
                rect.height.max(0.1),
            ) else {
                return;
            };
            let path = PathBuilder::from_rect(skia_rect);
            pixmap.stroke_path(&path, &paint_for(*style), &stroke_for(*style), transform, None);
        }
        Annotation::Ellipse { rect, style } => {
            if rect.width < 0.1 || rect.height < 0.1 {
                return;
            }
            if style.sketchy {
                let strokes = rough::rough_ellipse(*rect, style.stroke_width, style.seed);
                draw_rough_strokes(pixmap, &strokes, *style, transform);
                return;
            }
            let (start, segs) = shapes::ellipse_beziers(*rect);
            let mut pb = PathBuilder::new();
            pb.move_to(start.x, start.y);
            for s in segs {
                pb.cubic_to(s.c1.x, s.c1.y, s.c2.x, s.c2.y, s.to.x, s.to.y);
            }
            pb.close();
            if let Some(path) = pb.finish() {
                pixmap.stroke_path(&path, &paint_for(*style), &stroke_for(*style), transform, None);
            }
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
