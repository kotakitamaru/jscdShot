use tiny_skia::{FillRule, LineCap, LineJoin, PathBuilder, Pixmap, Stroke, Transform};

use crate::annotations::paint::{Paint, Shape};
use crate::annotations::shapes::PathSegment;

pub fn draw_shape(pixmap: &mut Pixmap, shape: &Shape, transform: Transform) {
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
