pub type Rgba = [u8; 4];

/// Hue in degrees, the rest from 0 to 1.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Hsv {
    pub hue: f32,
    pub saturation: f32,
    pub value: f32,
}

impl Hsv {
    pub fn from_rgba([r, g, b, _]: Rgba) -> Self {
        let [r, g, b] = [r, g, b].map(|channel| f32::from(channel) / 255.0);
        let max = r.max(g).max(b);
        let range = max - r.min(g).min(b);
        let hue = if range == 0.0 {
            0.0
        } else if max == r {
            ((g - b) / range).rem_euclid(6.0)
        } else if max == g {
            (b - r) / range + 2.0
        } else {
            (r - g) / range + 4.0
        };
        Self {
            hue: hue * 60.0,
            saturation: if max == 0.0 { 0.0 } else { range / max },
            value: max,
        }
    }

    pub fn to_rgba(self) -> Rgba {
        let channel = |offset: f32| {
            let k = (offset + self.hue / 60.0).rem_euclid(6.0);
            let fade = self.saturation * k.min(4.0 - k).clamp(0.0, 1.0);
            (self.value * (1.0 - fade) * 255.0).round() as u8
        };
        [channel(5.0), channel(3.0), channel(1.0), 0xFF]
    }
}

pub fn format([r, g, b, a]: Rgba) -> String {
    if a == 0xFF {
        format!("#{r:02X}{g:02X}{b:02X}")
    } else {
        format!("#{r:02X}{g:02X}{b:02X}{a:02X}")
    }
}

pub fn parse(code: &str) -> Option<Rgba> {
    let hex = code.strip_prefix('#')?;
    let byte = |i| u8::from_str_radix(hex.get(i..i + 2)?, 16).ok();
    match hex.len() {
        6 => Some([byte(0)?, byte(2)?, byte(4)?, 0xFF]),
        8 => Some([byte(0)?, byte(2)?, byte(4)?, byte(6)?]),
        _ => None,
    }
}
