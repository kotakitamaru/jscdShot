use crate::annotations::shapes::{self, Path};
use crate::annotations::{Annotation, Style, badge, freehand, rough, text};
use crate::geometry::{Point, Rect};

const MIN_ELLIPSE_SIZE: f32 = 0.5;
const BADGE_RING_WIDTH: f32 = 2.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Paint {
    Fill,
    /// Round caps and joins.
    Stroke(f32),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Shape {
    pub path: Path,
    pub paint: Paint,
    pub color: [u8; 4],
}

/// What to draw for an annotation, back to front. The live preview and the export both draw
/// exactly this, so they always match. Blur is not a shape and is painted separately.
pub fn shapes_of(annotation: &Annotation) -> Vec<Shape> {
    match annotation {
        Annotation::Blur { .. } => Vec::new(),
        Annotation::Freehand {
            points,
            times_ms,
            style,
        } => {
            if points.len() < 2 {
                Vec::new()
            } else if style.sketchy {
                freehand::ink_outline(points, times_ms, style.stroke_width)
                    .map(|path| fill(path, style.color))
                    .into_iter()
                    .collect()
            } else {
                vec![stroke(shapes::polyline(points), style)]
            }
        }
        Annotation::Line { start, end, style } => {
            if style.sketchy {
                let passes = rough::rough_line(*start, *end, style.stroke_width, style.seed);
                sketch(passes, style)
            } else {
                vec![stroke(shapes::polyline(&[*start, *end]), style)]
            }
        }
        Annotation::Arrow { start, end, style } => {
            if style.sketchy {
                let passes = rough::rough_arrow(*start, *end, style.stroke_width, style.seed);
                sketch(passes, style)
            } else {
                clean_arrow(*start, *end, style)
            }
        }
        Annotation::Rect { rect, style } => {
            closed_shape(*rect, style, shapes::rectangle, rough::rough_rect)
        }
        Annotation::Ellipse { rect, style } => {
            if rect.width < MIN_ELLIPSE_SIZE || rect.height < MIN_ELLIPSE_SIZE {
                Vec::new()
            } else {
                closed_shape(*rect, style, shapes::ellipse, rough::rough_ellipse)
            }
        }
        Annotation::Text {
            pos,
            content,
            style,
        } => vec![fill(text::outline(content, *pos, *style), style.color)],
        Annotation::Number {
            center,
            value,
            style,
        } => number_badge(*center, *value, style),
    }
}

fn fill(path: Path, color: [u8; 4]) -> Shape {
    Shape {
        path,
        paint: Paint::Fill,
        color,
    }
}

fn stroke(path: Path, style: &Style) -> Shape {
    Shape {
        path,
        paint: Paint::Stroke(style.stroke_width),
        color: style.color,
    }
}

/// Hand-drawn passes overlap, so each one is slightly thinner than a clean stroke.
fn sketch(passes: Vec<Path>, style: &Style) -> Vec<Shape> {
    let paint = Paint::Stroke((style.stroke_width * 0.85).max(1.0));
    passes
        .into_iter()
        .map(|path| Shape {
            path,
            paint,
            color: style.color,
        })
        .collect()
}

fn closed_shape(
    rect: Rect,
    style: &Style,
    clean: fn(Rect) -> Path,
    rough: fn(Rect, f32, u32) -> Vec<Path>,
) -> Vec<Shape> {
    let mut shapes = Vec::new();
    if style.filled {
        shapes.push(fill(clean(rect), style.color));
    }
    if style.sketchy {
        shapes.extend(sketch(rough(rect, style.stroke_width, style.seed), style));
    } else {
        shapes.push(stroke(clean(rect), style));
    }
    shapes
}

fn clean_arrow(start: Point, end: Point, style: &Style) -> Vec<Shape> {
    let Some(arrow) = shapes::arrow_geometry(start, end, style.stroke_width) else {
        return Vec::new();
    };
    vec![
        stroke(shapes::polyline(&[start, arrow.shaft_end]), style),
        fill(shapes::polygon(&arrow.head), style.color),
    ]
}

fn number_badge(center: Point, value: u32, style: &Style) -> Vec<Shape> {
    let radius = badge::radius(style.stroke_width);
    let bounds = badge::bounds(center, radius);

    let mut badge = vec![fill(shapes::ellipse(bounds), style.color)];
    if style.sketchy {
        let ring = Style {
            stroke_width: BADGE_RING_WIDTH,
            ..*style
        };
        let passes = rough::rough_ellipse(bounds, BADGE_RING_WIDTH, style.seed);
        badge.extend(sketch(passes, &ring));
    }
    let digits = text::centered_outline(
        &value.to_string(),
        center,
        radius * 1.3,
        radius * 1.4,
        style.sketchy,
    );
    badge.push(fill(digits, badge::digit_color(style.color)));
    badge
}
