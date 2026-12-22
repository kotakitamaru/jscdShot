pub mod badge;
pub mod freehand;
pub mod paint;
pub mod rough;
pub mod shapes;
mod store;
pub mod text;
mod tool;

pub use store::AnnotationStore;
pub use tool::ToolKind;

use crate::color::Rgba;
use crate::geometry::{Point, Rect};
use crate::render::blur::BlurPreview;

pub const MIN_STROKE_WIDTH: f32 = 1.0;
pub const MAX_STROKE_WIDTH: f32 = 96.0;
pub const STROKE_PRESETS: [f32; 4] = [2.0, 4.0, 8.0, 14.0];

pub const COLOR_PALETTE: [Rgba; 8] = [
    [0xFF, 0x3B, 0x30, 0xFF],
    [0xFF, 0x95, 0x00, 0xFF],
    [0xFF, 0xCC, 0x00, 0xFF],
    [0x34, 0xC7, 0x59, 0xFF],
    [0x00, 0xC7, 0xBE, 0xFF],
    [0x00, 0x7A, 0xFF, 0xFF],
    [0xFF, 0xFF, 0xFF, 0xFF],
    [0x1C, 0x1C, 0x1E, 0xFF],
];

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Style {
    pub color: [u8; 4],
    pub stroke_width: f32,
    pub sketchy: bool,
    pub shadow: bool,
    /// Only rectangles and circles use this.
    pub filled: bool,
    pub seed: u32,
}

impl Default for Style {
    fn default() -> Self {
        Self {
            color: COLOR_PALETTE[0],
            stroke_width: 4.0,
            sketchy: true,
            shadow: false,
            filled: false,
            seed: 1,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Annotation {
    Freehand {
        points: Vec<Point>,
        times_ms: Vec<f32>,
        style: Style,
    },
    Line {
        start: Point,
        end: Point,
        style: Style,
    },
    Arrow {
        start: Point,
        end: Point,
        style: Style,
    },
    Rect {
        rect: Rect,
        style: Style,
    },
    Ellipse {
        rect: Rect,
        style: Style,
    },
    Blur {
        rect: Rect,
        style: Style,
        preview: Option<BlurPreview>,
    },
    Text {
        pos: Point,
        content: String,
        style: Style,
    },
    Number {
        center: Point,
        value: u32,
        style: Style,
    },
}

impl Annotation {
    pub fn style(&self) -> &Style {
        match self {
            Annotation::Freehand { style, .. }
            | Annotation::Line { style, .. }
            | Annotation::Arrow { style, .. }
            | Annotation::Rect { style, .. }
            | Annotation::Ellipse { style, .. }
            | Annotation::Blur { style, .. }
            | Annotation::Text { style, .. }
            | Annotation::Number { style, .. } => style,
        }
    }

    pub fn style_mut(&mut self) -> &mut Style {
        match self {
            Annotation::Freehand { style, .. }
            | Annotation::Line { style, .. }
            | Annotation::Arrow { style, .. }
            | Annotation::Rect { style, .. }
            | Annotation::Ellipse { style, .. }
            | Annotation::Blur { style, .. }
            | Annotation::Text { style, .. }
            | Annotation::Number { style, .. } => style,
        }
    }

    pub fn is_meaningful(&self) -> bool {
        match self {
            Annotation::Freehand { points, .. } => points.len() >= 2,
            Annotation::Line { start, end, .. } | Annotation::Arrow { start, end, .. } => {
                start.dist_sq(*end) >= 4.0
            }
            Annotation::Number { .. } => true,
            Annotation::Text { content, .. } => !content.trim().is_empty(),
            Annotation::Blur { rect, .. } => rect.width >= 2.0 && rect.height >= 2.0,
            Annotation::Rect { rect, .. } | Annotation::Ellipse { rect, .. } => {
                rect.width >= 2.0 || rect.height >= 2.0
            }
        }
    }
}
