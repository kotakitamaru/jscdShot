use crate::annotations::rough::{self, RoughStroke};
use crate::annotations::text::{self, PathSegment};
use crate::annotations::{Style, shapes};
use crate::geometry::{Point, Rect};

const RING_WIDTH: f32 = 2.0;
const LIGHT: [u8; 4] = [0xFF, 0xFF, 0xFF, 0xFF];
const DARK: [u8; 4] = [0x1C, 0x1C, 0x1E, 0xFF];

pub struct Badge {
    pub circle: Vec<PathSegment>,
    pub ring: Vec<RoughStroke>,
    pub ring_style: Style,
    pub digits: Vec<PathSegment>,
    pub digit_color: [u8; 4],
}

pub fn radius(stroke_width: f32) -> f32 {
    10.0 + stroke_width * 1.5
}

pub fn number_badge(center: Point, value: u32, style: Style) -> Badge {
    let r = radius(style.stroke_width);
    let rect = Rect::new(center.x - r, center.y - r, r * 2.0, r * 2.0);

    let (start, curves) = shapes::ellipse_beziers(rect);
    let mut circle = vec![PathSegment::Move(start)];
    circle.extend(
        curves
            .into_iter()
            .map(|s| PathSegment::Cubic(s.c1, s.c2, s.to)),
    );
    circle.push(PathSegment::Close);

    let ring = if style.sketchy {
        rough::rough_ellipse(rect, RING_WIDTH, style.seed)
    } else {
        Vec::new()
    };

    Badge {
        circle,
        ring,
        ring_style: Style {
            stroke_width: RING_WIDTH,
            ..style
        },
        digits: text::centered_outline(&value.to_string(), center, r * 1.3, r * 1.4, style.sketchy),
        digit_color: contrasting(style.color),
    }
}

fn contrasting([r, g, b, _]: [u8; 4]) -> [u8; 4] {
    let luminance = 0.299 * r as f32 + 0.587 * g as f32 + 0.114 * b as f32;
    if luminance > 160.0 { DARK } else { LIGHT }
}
