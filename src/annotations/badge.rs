use crate::geometry::{Point, Rect};

const LIGHT: [u8; 4] = [0xFF, 0xFF, 0xFF, 0xFF];
const DARK: [u8; 4] = [0x1C, 0x1C, 0x1E, 0xFF];

pub fn radius(stroke_width: f32) -> f32 {
    10.0 + stroke_width * 1.5
}

pub fn bounds(center: Point, radius: f32) -> Rect {
    Rect::new(
        center.x - radius,
        center.y - radius,
        radius * 2.0,
        radius * 2.0,
    )
}

pub fn digit_color([r, g, b, _]: [u8; 4]) -> [u8; 4] {
    let luminance = 0.299 * r as f32 + 0.587 * g as f32 + 0.114 * b as f32;
    if luminance > 160.0 { DARK } else { LIGHT }
}
