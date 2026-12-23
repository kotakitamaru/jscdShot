use iced::Color;

pub const ACCENT: Color = Color::from_rgb(0.22, 0.71, 0.96);
pub const PANEL_BG: Color = Color::from_rgb(0.125, 0.145, 0.176);
pub const PANEL_BORDER: Color = Color::from_rgb(0.27, 0.30, 0.34);
pub const PANEL_TEXT: Color = Color::from_rgb(0.89, 0.91, 0.94);
pub const PROBLEM: Color = Color::from_rgb(1.0, 0.541, 0.502);

pub fn mix(from: Color, to: Color, share: f32) -> Color {
    let mix = |from: f32, to: f32| from + (to - from) * share;
    Color::from_rgba(
        mix(from.r, to.r),
        mix(from.g, to.g),
        mix(from.b, to.b),
        mix(from.a, to.a),
    )
}

pub fn from_rgba([r, g, b, a]: [u8; 4]) -> Color {
    Color::from_rgba8(r, g, b, a as f32 / 255.0)
}
