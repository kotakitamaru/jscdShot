use crate::geometry::{Point, Rect};

const KAPPA: f32 = 0.552_284_8;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CubicSegment {
    pub c1: Point,
    pub c2: Point,
    pub to: Point,
}

pub fn ellipse_beziers(rect: Rect) -> (Point, [CubicSegment; 4]) {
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

    let segments = [
        CubicSegment {
            c1: Point::new(cx + ox, cy - ry),
            c2: Point::new(cx + rx, cy - oy),
            to: right,
        },
        CubicSegment {
            c1: Point::new(cx + rx, cy + oy),
            c2: Point::new(cx + ox, cy + ry),
            to: bottom,
        },
        CubicSegment {
            c1: Point::new(cx - ox, cy + ry),
            c2: Point::new(cx - rx, cy + oy),
            to: left,
        },
        CubicSegment {
            c1: Point::new(cx - rx, cy - oy),
            c2: Point::new(cx - ox, cy - ry),
            to: top,
        },
    ];

    (top, segments)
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

    let head_len = (stroke_width * 4.0).clamp(12.0, 40.0).min(len * 0.85);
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
    let end = Point::new(
        anchor.x + side * dx.signum(),
        anchor.y + side * dy.signum(),
    );
    Rect::from_points(anchor, end)
}
