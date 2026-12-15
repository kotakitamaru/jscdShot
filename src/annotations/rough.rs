use std::f32::consts::TAU;

use crate::annotations::shapes::CubicSegment;
use crate::geometry::{Point, Rect};

#[derive(Debug, Clone, PartialEq)]
pub struct RoughStroke {
    pub start: Point,
    pub segments: Vec<CubicSegment>,
}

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

pub fn rough_line(start: Point, end: Point, stroke_width: f32, seed: u32) -> Vec<RoughStroke> {
    let mut rng = Rng::new(seed);
    let mut out = Vec::with_capacity(2);
    push_double_line(&mut out, start, end, stroke_width, &mut rng);
    out
}

pub fn rough_rect(rect: Rect, stroke_width: f32, seed: u32) -> Vec<RoughStroke> {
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

pub fn rough_arrow(start: Point, end: Point, stroke_width: f32, seed: u32) -> Vec<RoughStroke> {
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
    let head_len = (stroke_width * 4.2).clamp(14.0, 42.0).min(len * 0.75);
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

pub fn rough_ellipse(rect: Rect, stroke_width: f32, seed: u32) -> Vec<RoughStroke> {
    if rect.width < 1.0 || rect.height < 1.0 {
        return Vec::new();
    }

    let mut rng = Rng::new(seed);
    let cx = rect.center_x();
    let cy = rect.center_y();
    let rx = rect.width * 0.5;
    let ry = rect.height * 0.5;

    let perimeter = TAU * ((rx * rx + ry * ry) * 0.5).sqrt();
    let steps = ((perimeter / 28.0).round() as usize).clamp(12, 24);
    let roughness = (1.1 + stroke_width * 0.06).min(2.0);
    let radial_jitter = (roughness * 1.4).min(rx.min(ry) * 0.06);

    let pass1 = ellipse_pass(cx, cy, rx, ry, steps, radial_jitter, 0.0, 0.06, &mut rng);
    let pass2 = ellipse_pass(
        cx,
        cy,
        rx,
        ry,
        steps,
        radial_jitter * 1.35,
        rng.signed() * 0.4,
        0.04,
        &mut rng,
    );

    let mut out = Vec::with_capacity(2);
    if let Some(s) = pass1 {
        out.push(s);
    }
    if let Some(s) = pass2 {
        out.push(s);
    }
    out
}

struct StrokePoint {
    point: Point,
    vector: Point,
    cum_len: f32,
    time_ms: f32,
    pressure: f32,
}

pub fn freehand_outline(
    points: &[Point],
    times_ms: &[f32],
    stroke_width: f32,
) -> Option<RoughStroke> {
    if points.len() < 2 {
        return None;
    }

    let smoothing = 0.55_f32;
    let streamline = 0.55_f32;
    let t = 0.15 + (1.0 - streamline) * 0.85;

    let mut pts: Vec<StrokePoint> = Vec::with_capacity(points.len());
    pts.push(StrokePoint {
        point: points[0],
        vector: Point::new(1.0, 0.0),
        cum_len: 0.0,
        time_ms: times_ms.first().copied().unwrap_or(0.0),
        pressure: 0.5,
    });

    let mut running_length = 0.0_f32;
    for (idx, &raw) in points.iter().enumerate().skip(1) {
        let prev = pts.last().unwrap().point;
        let next = lerp(prev, raw, t);
        let dx = prev.x - next.x;
        let dy = prev.y - next.y;
        let dist = (dx * dx + dy * dy).sqrt();
        if dist < 1e-3 {
            continue;
        }
        running_length += dist;
        let time_ms = times_ms.get(idx).copied().unwrap_or(idx as f32 * 8.0);
        pts.push(StrokePoint {
            point: next,
            vector: Point::new(dx / dist, dy / dist),
            cum_len: running_length,
            time_ms,
            pressure: 0.5,
        });
    }

    if pts.len() < 2 || running_length < 0.5 {
        return None;
    }
    pts[0].vector = pts[1].vector;

    let min_speed = 60.0_f32;
    let max_speed = 1400.0_f32;
    let log_span = (max_speed / min_speed).ln();
    let window_ms = 70.0_f32;

    let mut pressures = Vec::with_capacity(pts.len());
    let mut win_start = 0usize;
    for i in 0..pts.len() {
        let t_now = pts[i].time_ms;
        while win_start + 1 < i && t_now - pts[win_start + 1].time_ms >= window_ms {
            win_start += 1;
        }
        let dt_ms = (t_now - pts[win_start].time_ms).max(1.0);
        let d_len = (pts[i].cum_len - pts[win_start].cum_len).max(0.0);
        let speed = d_len / (dt_ms * 0.001);
        let log_norm = ((speed / min_speed).max(1.0).ln() / log_span).clamp(0.0, 1.0);
        pressures.push(1.0 - log_norm);
    }
    if pressures.len() >= 2 {
        pressures[0] = pressures[1];
    }

    for i in 1..pressures.len() {
        pressures[i] = pressures[i - 1] * 0.84 + pressures[i] * 0.16;
    }
    for i in (0..pressures.len().saturating_sub(1)).rev() {
        pressures[i] = pressures[i + 1] * 0.84 + pressures[i] * 0.16;
    }
    for (pt, p) in pts.iter_mut().zip(pressures) {
        pt.pressure = p;
    }

    let min_distance = (stroke_width * smoothing).powi(2);

    let mut left: Vec<Point> = Vec::with_capacity(pts.len());
    let mut right: Vec<Point> = Vec::with_capacity(pts.len());
    let mut prev_vector = pts[0].vector;
    let mut pl = pts[0].point;
    let mut pr = pts[0].point;

    let mut first_radius = stroke_width * 0.5;
    let mut last_radius = stroke_width * 0.5;

    for i in 0..pts.len() {
        let pt = &pts[i];
        let diameter = stroke_width * (0.38 + 1.27 * pt.pressure);
        let r = (diameter * 0.5).max(0.45);

        if i == 0 {
            first_radius = r;
        }
        last_radius = r;

        let next_vector = if i + 1 < pts.len() {
            pts[i + 1].vector
        } else {
            pt.vector
        };
        let next_dpr = dot(pt.vector, next_vector);
        let prev_dpr = dot(pt.vector, prev_vector);

        if next_dpr < 0.0 || prev_dpr < 0.0 {
            let offset = Point::new(prev_vector.y * r, -prev_vector.x * r);
            for step in 0..=8 {
                let angle = std::f32::consts::PI * (step as f32 / 8.0);
                let tl = rotate_around(
                    Point::new(pt.point.x - offset.x, pt.point.y - offset.y),
                    pt.point,
                    angle,
                );
                let tr = rotate_around(
                    Point::new(pt.point.x + offset.x, pt.point.y + offset.y),
                    pt.point,
                    -angle,
                );
                left.push(tl);
                right.push(tr);
            }
            pl = *left.last().unwrap();
            pr = *right.last().unwrap();
            prev_vector = next_vector;
            continue;
        }

        let avg = lerp(next_vector, pt.vector, 0.5);
        let offset = Point::new(avg.y * r, -avg.x * r);
        let tl = Point::new(pt.point.x - offset.x, pt.point.y - offset.y);
        let tr = Point::new(pt.point.x + offset.x, pt.point.y + offset.y);

        if i <= 1 || tl.dist_sq(pl) > min_distance {
            left.push(tl);
            pl = tl;
        }
        if i <= 1 || tr.dist_sq(pr) > min_distance {
            right.push(tr);
            pr = tr;
        }
        prev_vector = pt.vector;
    }

    if left.is_empty() || right.is_empty() {
        return None;
    }

    let first_pt = pts[0].point;
    let last_pt = pts.last().unwrap().point;
    let mut ring = Vec::with_capacity(left.len() + right.len() + 20);

    let start_from = right[0];
    let start_dir = Point::new(start_from.x - first_pt.x, start_from.y - first_pt.y);
    let start_base = start_dir.y.atan2(start_dir.x);
    for k in 1..8 {
        let a = start_base + std::f32::consts::PI * (k as f32 / 8.0);
        ring.push(Point::new(
            first_pt.x + a.cos() * first_radius,
            first_pt.y + a.sin() * first_radius,
        ));
    }

    ring.extend_from_slice(&left);

    let end_from = *left.last().unwrap();
    let end_dir = Point::new(end_from.x - last_pt.x, end_from.y - last_pt.y);
    let end_base = end_dir.y.atan2(end_dir.x);
    for k in 1..8 {
        let a = end_base + std::f32::consts::PI * (k as f32 / 8.0);
        ring.push(Point::new(
            last_pt.x + a.cos() * last_radius,
            last_pt.y + a.sin() * last_radius,
        ));
    }

    ring.extend(right.into_iter().rev());

    closed_smooth_contour(&ring)
}

fn dot(a: Point, b: Point) -> f32 {
    a.x * b.x + a.y * b.y
}

fn rotate_around(p: Point, center: Point, angle: f32) -> Point {
    let s = angle.sin();
    let c = angle.cos();
    let dx = p.x - center.x;
    let dy = p.y - center.y;
    Point::new(center.x + dx * c - dy * s, center.y + dx * s + dy * c)
}

fn closed_smooth_contour(ring: &[Point]) -> Option<RoughStroke> {
    let m = ring.len();
    if m < 3 {
        return None;
    }
    let start = lerp(ring[m - 1], ring[0], 0.5);
    let mut segments = Vec::with_capacity(m);
    let mut prev = start;
    for i in 0..m {
        let ctrl = ring[i];
        let next = lerp(ring[i], ring[(i + 1) % m], 0.5);
        segments.push(quad_to_cubic(prev, ctrl, next));
        prev = next;
    }
    Some(RoughStroke { start, segments })
}

fn push_double_line(
    out: &mut Vec<RoughStroke>,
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
    out.push(single_rough_line(start, end, len, max_offset * 1.25, 0.85, rng));
}

fn single_rough_line(
    start: Point,
    end: Point,
    len: f32,
    max_offset: f32,
    bow_scale: f32,
    rng: &mut Rng,
) -> RoughStroke {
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

    RoughStroke {
        start: s,
        segments: vec![CubicSegment { c1, c2, to: e }],
    }
}

fn ellipse_pass(
    cx: f32,
    cy: f32,
    rx: f32,
    ry: f32,
    steps: usize,
    jitter: f32,
    start_angle: f32,
    overlap_ratio: f32,
    rng: &mut Rng,
) -> Option<RoughStroke> {
    let step_angle = TAU / steps as f32;
    let total_steps = steps + ((steps as f32 * overlap_ratio).ceil() as usize).max(1);
    let mut pts = Vec::with_capacity(total_steps + 2);

    let rx_var = rx + rng.signed() * jitter * 0.6;
    let ry_var = ry + rng.signed() * jitter * 0.6;

    for i in 0..=total_steps {
        let theta = start_angle + (i as f32) * step_angle;
        let ox = rng.signed() * jitter;
        let oy = rng.signed() * jitter;
        pts.push(Point::new(
            cx + rx_var * theta.cos() + ox,
            cy + ry_var * theta.sin() + oy,
        ));
    }

    catmull_rom_to_stroke(&pts)
}

fn catmull_rom_to_stroke(pts: &[Point]) -> Option<RoughStroke> {
    if pts.len() < 4 {
        return None;
    }
    let mut segments = Vec::with_capacity(pts.len() - 3);
    for i in 1..pts.len() - 2 {
        let p0 = pts[i - 1];
        let p1 = pts[i];
        let p2 = pts[i + 1];
        let p3 = pts[i + 2];

        let c1 = Point::new(p1.x + (p2.x - p0.x) / 6.0, p1.y + (p2.y - p0.y) / 6.0);
        let c2 = Point::new(p2.x - (p3.x - p1.x) / 6.0, p2.y - (p3.y - p1.y) / 6.0);
        segments.push(CubicSegment { c1, c2, to: p2 });
    }
    Some(RoughStroke {
        start: pts[1],
        segments,
    })
}

fn lerp(a: Point, b: Point, t: f32) -> Point {
    Point::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t)
}

fn quad_to_cubic(p0: Point, ctrl: Point, p2: Point) -> CubicSegment {
    CubicSegment {
        c1: Point::new(
            p0.x + (2.0 / 3.0) * (ctrl.x - p0.x),
            p0.y + (2.0 / 3.0) * (ctrl.y - p0.y),
        ),
        c2: Point::new(
            p2.x + (2.0 / 3.0) * (ctrl.x - p2.x),
            p2.y + (2.0 / 3.0) * (ctrl.y - p2.y),
        ),
        to: p2,
    }
}
