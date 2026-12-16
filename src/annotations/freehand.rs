use std::f32::consts::PI;

use crate::annotations::shapes::{Path, PathSegment};
use crate::geometry::Point;

const FOLLOW: f32 = 0.5325;
const MIN_OUTLINE_SPACING: f32 = 0.55;
const SPEED_WINDOW_MS: f32 = 70.0;
const MIN_SPEED: f32 = 60.0;
const MAX_SPEED: f32 = 1400.0;
const PRESSURE_INERTIA: f32 = 0.84;

struct StrokePoint {
    point: Point,
    /// Unit vector towards the previous point.
    back: Point,
    distance: f32,
    time_ms: f32,
}

/// Outline of a pen stroke that gets thinner the faster it was drawn.
pub fn ink_outline(points: &[Point], times_ms: &[f32], stroke_width: f32) -> Option<Path> {
    let stroke = streamline(points, times_ms)?;
    let radii: Vec<f32> = pressures(&stroke)
        .into_iter()
        .map(|pressure| (stroke_width * (0.38 + 1.27 * pressure) * 0.5).max(0.45))
        .collect();
    let min_spacing_sq = (stroke_width * MIN_OUTLINE_SPACING).powi(2);
    let (left, right) = sides(&stroke, &radii, min_spacing_sq);

    let (first, last) = (stroke.first()?, stroke.last()?);
    let mut ring = Vec::with_capacity(left.len() + right.len() + 14);
    ring.extend(round_cap(first.point, *right.first()?, *radii.first()?));
    ring.extend_from_slice(&left);
    ring.extend(round_cap(last.point, *left.last()?, *radii.last()?));
    ring.extend(right.into_iter().rev());
    Some(smooth_contour(&ring))
}

/// Makes every point lag behind the pointer, which evens out hand jitter.
fn streamline(points: &[Point], times_ms: &[f32]) -> Option<Vec<StrokePoint>> {
    let mut prev_raw = *points.first()?;
    let mut raw_distance = 0.0;
    let mut stroke = vec![StrokePoint {
        point: prev_raw,
        back: Point::default(),
        distance: 0.0,
        time_ms: *times_ms.first()?,
    }];

    for (&raw, &time_ms) in points.iter().zip(times_ms).skip(1) {
        let prev = stroke.last()?;
        let point = lerp(prev.point, raw, FOLLOW);
        let dx = prev.point.x - point.x;
        let dy = prev.point.y - point.y;
        let step = (dx * dx + dy * dy).sqrt();
        raw_distance += (raw.x - prev_raw.x).hypot(raw.y - prev_raw.y);
        prev_raw = raw;
        if step < 1e-3 {
            continue;
        }
        stroke.push(StrokePoint {
            point,
            back: Point::new(dx / step, dy / step),
            distance: raw_distance,
            time_ms,
        });
    }

    if stroke.len() < 2 || stroke.last()?.distance < 0.5 {
        return None;
    }
    stroke[0].back = stroke[1].back;
    Some(stroke)
}

/// 1.0 for slow movement down to 0.0 for fast, smoothed along the stroke.
fn pressures(stroke: &[StrokePoint]) -> Vec<f32> {
    if stroke.len() < 3 {
        return vec![0.5; stroke.len()];
    }
    let log_span = (MAX_SPEED / MIN_SPEED).ln();
    let speed_to_pressure = |from: &StrokePoint, to: &StrokePoint| {
        let elapsed_ms = (to.time_ms - from.time_ms).max(1.0);
        let speed = (to.distance - from.distance).max(0.0) / (elapsed_ms * 0.001);
        let slowdown = ((speed / MIN_SPEED).max(1.0).ln() / log_span).clamp(0.0, 1.0);
        1.0 - slowdown
    };

    // Start measuring speed at index 1 so idle time between mouse-down and first motion
    // does not inflate the beginning of a fast stroke.
    let mut first_window_end = stroke[2..]
        .iter()
        .position(|p| p.time_ms - stroke[1].time_ms >= SPEED_WINDOW_MS)
        .map_or(stroke.len() - 1, |offset| offset + 2);
    if first_window_end > 2
        && stroke[first_window_end].time_ms - stroke[1].time_ms > SPEED_WINDOW_MS * 1.5
    {
        first_window_end -= 1;
    }
    let initial = speed_to_pressure(&stroke[1], &stroke[first_window_end]);

    let mut window_start = 1;
    let mut pressures = Vec::with_capacity(stroke.len());
    pressures.push(initial);
    pressures.push(initial);
    for (i, current) in stroke.iter().enumerate().skip(2) {
        if i < first_window_end {
            pressures.push(initial);
            continue;
        }
        while window_start + 1 < i
            && current.time_ms - stroke[window_start + 1].time_ms >= SPEED_WINDOW_MS
        {
            window_start += 1;
        }
        pressures.push(speed_to_pressure(&stroke[window_start], current));
    }

    let blend = |from: f32, to: f32| from * PRESSURE_INERTIA + to * (1.0 - PRESSURE_INERTIA);
    for i in 1..pressures.len() {
        pressures[i] = blend(pressures[i - 1], pressures[i]);
    }
    for i in (0..pressures.len() - 1).rev() {
        pressures[i] = blend(pressures[i + 1], pressures[i]);
    }
    pressures
}

/// Points along both edges of the stroke.
fn sides(stroke: &[StrokePoint], radii: &[f32], min_spacing_sq: f32) -> (Vec<Point>, Vec<Point>) {
    let mut left: Vec<Point> = Vec::with_capacity(stroke.len());
    let mut right: Vec<Point> = Vec::with_capacity(stroke.len());
    let mut prev_back = stroke[0].back;

    for (i, (current, &radius)) in stroke.iter().zip(radii).enumerate() {
        let center = current.point;
        let next_back = stroke.get(i + 1).map_or(current.back, |next| next.back);

        let is_sharp_turn =
            dot(current.back, next_back) < 0.0 || dot(current.back, prev_back) < 0.0;
        if is_sharp_turn {
            let (from_left, from_right) = edges(center, prev_back, radius);
            for step in 0..=8 {
                let angle = PI * (step as f32 / 8.0);
                left.push(rotate_around(from_left, center, angle));
                right.push(rotate_around(from_right, center, -angle));
            }
            prev_back = next_back;
            continue;
        }

        let (l, r) = edges(center, lerp(next_back, current.back, 0.5), radius);
        let is_spaced = |side: &[Point], p: Point| {
            i <= 1
                || side
                    .last()
                    .is_none_or(|last| p.dist_sq(*last) > min_spacing_sq)
        };
        if is_spaced(&left, l) {
            left.push(l);
        }
        if is_spaced(&right, r) {
            right.push(r);
        }
        prev_back = current.back;
    }
    (left, right)
}

fn edges(center: Point, back: Point, radius: f32) -> (Point, Point) {
    let offset = Point::new(back.y * radius, -back.x * radius);
    (
        Point::new(center.x - offset.x, center.y - offset.y),
        Point::new(center.x + offset.x, center.y + offset.y),
    )
}

/// Half circle around `center`, starting next to `from`.
fn round_cap(center: Point, from: Point, radius: f32) -> impl Iterator<Item = Point> {
    let start = (from.y - center.y).atan2(from.x - center.x);
    (1..8).map(move |step| {
        let angle = start + PI * (step as f32 / 8.0);
        Point::new(
            center.x + angle.cos() * radius,
            center.y + angle.sin() * radius,
        )
    })
}

fn smooth_contour(ring: &[Point]) -> Path {
    let middle = |i: usize| lerp(ring[i], ring[(i + 1) % ring.len()], 0.5);
    let mut path = vec![PathSegment::Move(middle(ring.len() - 1))];
    path.extend((0..ring.len()).map(|i| PathSegment::Quad(ring[i], middle(i))));
    path.push(PathSegment::Close);
    path
}

fn lerp(a: Point, b: Point, t: f32) -> Point {
    Point::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t)
}

fn dot(a: Point, b: Point) -> f32 {
    a.x * b.x + a.y * b.y
}

fn rotate_around(p: Point, center: Point, angle: f32) -> Point {
    let (sin, cos) = angle.sin_cos();
    let dx = p.x - center.x;
    let dy = p.y - center.y;
    Point::new(
        center.x + dx * cos - dy * sin,
        center.y + dx * sin + dy * cos,
    )
}
