use crate::geometry::{Point, Rect};

const KAPPA: f32 = 0.552_284_8;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PathSegment {
    Move(Point),
    Line(Point),
    Quad(Point, Point),
    Cubic(Point, Point, Point),
    Close,
}

pub type Path = Vec<PathSegment>;

/// Contains the whole path, though curves may not reach its edges.
pub fn bounds(path: &[PathSegment]) -> Option<Rect> {
    let mut points = path.iter().flat_map(|segment| match *segment {
        PathSegment::Move(p) | PathSegment::Line(p) => vec![p],
        PathSegment::Quad(a, p) => vec![a, p],
        PathSegment::Cubic(a, b, p) => vec![a, b, p],
        PathSegment::Close => vec![],
    });
    let first = points.next()?;
    let (min, max) = points.fold((first, first), |(min, max), p| {
        (
            Point::new(min.x.min(p.x), min.y.min(p.y)),
            Point::new(max.x.max(p.x), max.y.max(p.y)),
        )
    });
    Some(Rect::from_points(min, max))
}

pub fn polyline(points: &[Point]) -> Path {
    let mut path: Path = points.iter().map(|&p| PathSegment::Line(p)).collect();
    if let Some(&start) = points.first() {
        path[0] = PathSegment::Move(start);
    }
    path
}

pub fn polygon(points: &[Point]) -> Path {
    let mut path = polyline(points);
    path.push(PathSegment::Close);
    path
}

pub fn rectangle(rect: Rect) -> Path {
    polygon(&[
        Point::new(rect.x, rect.y),
        Point::new(rect.right(), rect.y),
        Point::new(rect.right(), rect.bottom()),
        Point::new(rect.x, rect.bottom()),
    ])
}

pub fn ellipse(rect: Rect) -> Path {
    let cx = rect.center_x();
    let cy = rect.center_y();
    let rx = rect.width * 0.5;
    let ry = rect.height * 0.5;
    let ox = rx * KAPPA;
    let oy = ry * KAPPA;

    let top = Point::new(cx, cy - ry);
    let right = Point::new(cx + rx, cy);
    let bottom = Point::new(cx, cy + ry);
    let left = Point::new(cx - rx, cy);

    vec![
        PathSegment::Move(top),
        PathSegment::Cubic(
            Point::new(cx + ox, cy - ry),
            Point::new(cx + rx, cy - oy),
            right,
        ),
        PathSegment::Cubic(
            Point::new(cx + rx, cy + oy),
            Point::new(cx + ox, cy + ry),
            bottom,
        ),
        PathSegment::Cubic(
            Point::new(cx - ox, cy + ry),
            Point::new(cx - rx, cy + oy),
            left,
        ),
        PathSegment::Cubic(
            Point::new(cx - rx, cy - oy),
            Point::new(cx - ox, cy - ry),
            top,
        ),
        PathSegment::Close,
    ]
}

#[derive(Debug, Clone, Copy)]
pub struct ArrowGeometry {
    pub shaft_end: Point,
    pub head: [Point; 3],
}

pub fn arrow_geometry(start: Point, end: Point, stroke_width: f32) -> Option<ArrowGeometry> {
    let dx = end.x - start.x;
    let dy = end.y - start.y;
    let len = (dx * dx + dy * dy).sqrt();
    if len < 1.0 {
        return None;
    }

    let ux = dx / len;
    let uy = dy / len;
    let px = -uy;
    let py = ux;

    let head_len = (stroke_width * 4.0)
        .clamp(12.0, 40.0)
        .max(stroke_width * 2.2)
        .min(len * 0.85);
    let head_half_width = head_len * 0.42;

    let base_x = end.x - ux * head_len;
    let base_y = end.y - uy * head_len;

    let left = Point::new(base_x + px * head_half_width, base_y + py * head_half_width);
    let right = Point::new(base_x - px * head_half_width, base_y - py * head_half_width);

    let shaft_pullback = (head_len * 0.65).min(len);
    let shaft_end = Point::new(end.x - ux * shaft_pullback, end.y - uy * shaft_pullback);

    Some(ArrowGeometry {
        shaft_end,
        head: [end, left, right],
    })
}

pub fn snap_angle_45(start: Point, end: Point) -> Point {
    let dx = end.x - start.x;
    let dy = end.y - start.y;
    let len = (dx * dx + dy * dy).sqrt();
    if len < 1e-3 {
        return end;
    }
    let angle = dy.atan2(dx);
    let step = std::f32::consts::FRAC_PI_4;
    let snapped = (angle / step).round() * step;
    Point::new(start.x + snapped.cos() * len, start.y + snapped.sin() * len)
}

pub fn constrain_square(anchor: Point, current: Point) -> Rect {
    let dx = current.x - anchor.x;
    let dy = current.y - anchor.y;
    let side = dx.abs().max(dy.abs());
    let end = Point::new(anchor.x + side * dx.signum(), anchor.y + side * dy.signum());
    Rect::from_points(anchor, end)
}
