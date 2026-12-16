use std::f32::consts::TAU;

use crate::annotations::shapes::{Path, PathSegment};
use crate::geometry::{Point, Rect};

struct Rng(u64);

impl Rng {
    fn new(seed: u32) -> Self {
        let s = (seed as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0xBF58_476D_1CE4_E5B9;
        Self(if s == 0 { 0xCAFE_BABE } else { s })
    }

    fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }

    fn unit(&mut self) -> f32 {
        ((self.next_u64() >> 40) as f32) / ((1u32 << 24) as f32)
    }

    fn signed(&mut self) -> f32 {
        self.unit() * 2.0 - 1.0
    }
}

pub fn rough_line(start: Point, end: Point, stroke_width: f32, seed: u32) -> Vec<Path> {
    let mut rng = Rng::new(seed);
    let mut out = Vec::with_capacity(2);
    push_double_line(&mut out, start, end, stroke_width, &mut rng);
    out
}

pub fn rough_rect(rect: Rect, stroke_width: f32, seed: u32) -> Vec<Path> {
    if rect.width < 0.5 || rect.height < 0.5 {
        return Vec::new();
    }
    let mut rng = Rng::new(seed);
    let tl = Point::new(rect.x, rect.y);
    let tr = Point::new(rect.right(), rect.y);
    let br = Point::new(rect.right(), rect.bottom());
    let bl = Point::new(rect.x, rect.bottom());

    let mut out = Vec::with_capacity(8);
    push_double_line(&mut out, tl, tr, stroke_width, &mut rng);
    push_double_line(&mut out, tr, br, stroke_width, &mut rng);
    push_double_line(&mut out, br, bl, stroke_width, &mut rng);
    push_double_line(&mut out, bl, tl, stroke_width, &mut rng);
    out
}

pub fn rough_arrow(start: Point, end: Point, stroke_width: f32, seed: u32) -> Vec<Path> {
    let dx = end.x - start.x;
    let dy = end.y - start.y;
    let len = (dx * dx + dy * dy).sqrt();
    if len < 1.0 {
        return Vec::new();
    }

    let mut rng = Rng::new(seed);
    let mut out = Vec::with_capacity(6);
    push_double_line(&mut out, start, end, stroke_width, &mut rng);

    let angle = dy.atan2(dx);
    let head_len = (stroke_width * 4.2)
        .clamp(14.0, 42.0)
        .max(stroke_width * 2.2)
        .min(len * 0.75);
    let spread = 0.46_f32;

    let left_angle = angle + std::f32::consts::PI - spread + rng.signed() * 0.05;
    let right_angle = angle + std::f32::consts::PI + spread + rng.signed() * 0.05;

    let left_len = head_len * (1.0 + rng.signed() * 0.06);
    let right_len = head_len * (1.0 + rng.signed() * 0.06);

    let left_wing = Point::new(
        end.x + left_angle.cos() * left_len,
        end.y + left_angle.sin() * left_len,
    );
    let right_wing = Point::new(
        end.x + right_angle.cos() * right_len,
        end.y + right_angle.sin() * right_len,
    );

    push_double_line(&mut out, left_wing, end, stroke_width, &mut rng);
    push_double_line(&mut out, right_wing, end, stroke_width, &mut rng);
    out
}

pub fn rough_ellipse(rect: Rect, stroke_width: f32, seed: u32) -> Vec<Path> {
    if rect.width < 1.0 || rect.height < 1.0 {
        return Vec::new();
    }

    let mut rng = Rng::new(seed);
    let rx = rect.width * 0.5;
    let ry = rect.height * 0.5;

    let perimeter = TAU * ((rx * rx + ry * ry) * 0.5).sqrt();
    let steps = ((perimeter / 28.0).round() as usize).clamp(12, 24);
    let roughness = (1.1 + stroke_width * 0.06).min(2.0);
    let jitter = (roughness * 1.4).min(rx.min(ry) * 0.06);

    let first = ellipse_pass(rect, steps, jitter, 0.0, 0.06, &mut rng);
    let start_angle = rng.signed() * 0.4;
    let second = ellipse_pass(rect, steps, jitter * 1.35, start_angle, 0.04, &mut rng);
    first.into_iter().chain(second).collect()
}

fn push_double_line(
    out: &mut Vec<Path>,
    start: Point,
    end: Point,
    stroke_width: f32,
    rng: &mut Rng,
) {
    let dx = end.x - start.x;
    let dy = end.y - start.y;
    let len = (dx * dx + dy * dy).sqrt();
    if len < 0.5 {
        return;
    }

    let roughness = (1.15 + stroke_width * 0.05).min(2.2);
    let max_offset = (roughness * (len / 200.0).min(1.0) * 2.0).clamp(0.45, 2.6);

    out.push(single_rough_line(start, end, len, max_offset, 1.0, rng));
    out.push(single_rough_line(
        start,
        end,
        len,
        max_offset * 1.25,
        0.85,
        rng,
    ));
}

fn single_rough_line(
    start: Point,
    end: Point,
    len: f32,
    max_offset: f32,
    bow_scale: f32,
    rng: &mut Rng,
) -> Path {
    let dx = end.x - start.x;
    let dy = end.y - start.y;
    let nx = -dy / len;
    let ny = dx / len;

    let s = Point::new(
        start.x + rng.signed() * max_offset,
        start.y + rng.signed() * max_offset,
    );
    let e = Point::new(
        end.x + rng.signed() * max_offset,
        end.y + rng.signed() * max_offset,
    );

    let bow = rng.signed() * bow_scale * (len * 0.012).clamp(0.6, 5.5);
    let d1 = 0.35 + rng.signed() * 0.08;
    let d2 = 0.68 + rng.signed() * 0.08;

    let c1 = Point::new(
        s.x + (e.x - s.x) * d1 + nx * bow + rng.signed() * max_offset * 0.7,
        s.y + (e.y - s.y) * d1 + ny * bow + rng.signed() * max_offset * 0.7,
    );
    let c2 = Point::new(
        s.x + (e.x - s.x) * d2 + nx * bow + rng.signed() * max_offset * 0.7,
        s.y + (e.y - s.y) * d2 + ny * bow + rng.signed() * max_offset * 0.7,
    );

    vec![PathSegment::Move(s), PathSegment::Cubic(c1, c2, e)]
}

fn ellipse_pass(
    rect: Rect,
    steps: usize,
    jitter: f32,
    start_angle: f32,
    overlap_ratio: f32,
    rng: &mut Rng,
) -> Option<Path> {
    let step_angle = TAU / steps as f32;
    let total_steps = steps + ((steps as f32 * overlap_ratio).ceil() as usize).max(1);
    let mut pts = Vec::with_capacity(total_steps + 2);

    let rx = rect.width * 0.5 + rng.signed() * jitter * 0.6;
    let ry = rect.height * 0.5 + rng.signed() * jitter * 0.6;

    for i in 0..=total_steps {
        let theta = start_angle + (i as f32) * step_angle;
        let ox = rng.signed() * jitter;
        let oy = rng.signed() * jitter;
        pts.push(Point::new(
            rect.center_x() + rx * theta.cos() + ox,
            rect.center_y() + ry * theta.sin() + oy,
        ));
    }

    catmull_rom(&pts)
}

fn catmull_rom(pts: &[Point]) -> Option<Path> {
    if pts.len() < 4 {
        return None;
    }
    let mut path = Vec::with_capacity(pts.len() - 2);
    path.push(PathSegment::Move(pts[1]));
    for i in 1..pts.len() - 2 {
        let p0 = pts[i - 1];
        let p1 = pts[i];
        let p2 = pts[i + 1];
        let p3 = pts[i + 2];

        let c1 = Point::new(p1.x + (p2.x - p0.x) / 6.0, p1.y + (p2.y - p0.y) / 6.0);
        let c2 = Point::new(p2.x - (p3.x - p1.x) / 6.0, p2.y - (p3.y - p1.y) / 6.0);
        path.push(PathSegment::Cubic(c1, c2, p2));
    }
    Some(path)
}
