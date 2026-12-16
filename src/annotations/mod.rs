pub mod badge;
pub mod rough;
pub mod shapes;
pub mod text;

use std::time::Instant;

use crate::blur::BlurPreview;
use crate::geometry::{Point, Rect};

const FREEHAND_MIN_SPACING_SQ: f32 = 0.5 * 0.5;

pub const MIN_STROKE_WIDTH: f32 = 1.0;
pub const MAX_STROKE_WIDTH: f32 = 32.0;
pub const STROKE_PRESETS: [f32; 4] = [2.0, 4.0, 8.0, 14.0];

pub const COLOR_PALETTE: [[u8; 4]; 8] = [
    [0xFF, 0x3B, 0x30, 0xFF],
    [0xFF, 0x95, 0x00, 0xFF],
    [0xFF, 0xCC, 0x00, 0xFF],
    [0x34, 0xC7, 0x59, 0xFF],
    [0x00, 0xC7, 0xBE, 0xFF],
    [0x00, 0x7A, 0xFF, 0xFF],
    [0xFF, 0xFF, 0xFF, 0xFF],
    [0x1C, 0x1C, 0x1E, 0xFF],
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ToolKind {
    #[default]
    Select,
    Freehand,
    Arrow,
    Line,
    Rect,
    Ellipse,
    Blur,
    Text,
    Number,
}

impl ToolKind {
    pub const ALL: [ToolKind; 9] = [
        ToolKind::Select,
        ToolKind::Freehand,
        ToolKind::Arrow,
        ToolKind::Line,
        ToolKind::Rect,
        ToolKind::Ellipse,
        ToolKind::Blur,
        ToolKind::Text,
        ToolKind::Number,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            ToolKind::Select => "Move",
            ToolKind::Freehand => "Pen",
            ToolKind::Arrow => "Arrow",
            ToolKind::Line => "Line",
            ToolKind::Rect => "Rect",
            ToolKind::Ellipse => "Circle",
            ToolKind::Blur => "Blur",
            ToolKind::Text => "Text",
            ToolKind::Number => "Number",
        }
    }

    pub const fn shortcut(self) -> &'static str {
        match self {
            ToolKind::Select => "V",
            ToolKind::Freehand => "P",
            ToolKind::Arrow => "A",
            ToolKind::Line => "L",
            ToolKind::Rect => "R",
            ToolKind::Ellipse => "O",
            ToolKind::Blur => "B",
            ToolKind::Text => "T",
            ToolKind::Number => "N",
        }
    }

    pub const fn is_drawing(self) -> bool {
        !matches!(self, ToolKind::Select)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Style {
    pub color: [u8; 4],
    pub stroke_width: f32,
    pub sketchy: bool,
    pub seed: u32,
}

impl Default for Style {
    fn default() -> Self {
        Self {
            color: COLOR_PALETTE[0],
            stroke_width: 4.0,
            sketchy: true,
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

#[derive(Debug, Clone)]
struct Draft {
    anchor: Point,
    started_at: Instant,
    annotation: Annotation,
}

#[derive(Debug)]
pub struct AnnotationStore {
    committed: Vec<Annotation>,
    redo_stack: Vec<Annotation>,
    draft: Option<Draft>,
    next_seed: u32,
}

impl Default for AnnotationStore {
    fn default() -> Self {
        Self {
            committed: Vec::new(),
            redo_stack: Vec::new(),
            draft: None,
            next_seed: 1,
        }
    }
}

impl AnnotationStore {
    pub fn committed(&self) -> &[Annotation] {
        &self.committed
    }

    pub fn active(&self) -> Option<&Annotation> {
        self.draft.as_ref().map(|d| &d.annotation)
    }

    pub fn active_mut(&mut self) -> Option<&mut Annotation> {
        self.draft.as_mut().map(|d| &mut d.annotation)
    }

    pub fn is_drawing(&self) -> bool {
        self.draft.is_some() && !self.is_editing_text()
    }

    pub fn is_editing_text(&self) -> bool {
        matches!(self.active(), Some(Annotation::Text { .. }))
    }

    pub fn active_text_mut(&mut self) -> Option<&mut String> {
        match self.active_mut() {
            Some(Annotation::Text { content, .. }) => Some(content),
            _ => None,
        }
    }

    pub fn can_undo(&self) -> bool {
        !self.committed.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    pub fn iter_visible(&self) -> impl Iterator<Item = &Annotation> {
        self.committed.iter().chain(self.active())
    }

    pub fn begin_draw(&mut self, tool: ToolKind, start: Point, mut style: Style) -> bool {
        style.seed = self.next_seed;
        self.next_seed = self.next_seed.wrapping_add(1).max(1);

        let annotation = match tool {
            ToolKind::Select => return false,
            ToolKind::Freehand => Annotation::Freehand {
                points: vec![start],
                times_ms: vec![0.0],
                style,
            },
            ToolKind::Line => Annotation::Line {
                start,
                end: start,
                style,
            },
            ToolKind::Arrow => Annotation::Arrow {
                start,
                end: start,
                style,
            },
            ToolKind::Rect => Annotation::Rect {
                rect: Rect::from_points(start, start),
                style,
            },
            ToolKind::Ellipse => Annotation::Ellipse {
                rect: Rect::from_points(start, start),
                style,
            },
            ToolKind::Blur => Annotation::Blur {
                rect: Rect::from_points(start, start),
                style,
                preview: None,
            },
            ToolKind::Text => Annotation::Text {
                pos: start,
                content: String::new(),
                style,
            },
            ToolKind::Number => Annotation::Number {
                center: start,
                value: self.next_number(),
                style,
            },
        };

        self.draft = Some(Draft {
            anchor: start,
            started_at: Instant::now(),
            annotation,
        });
        true
    }

    fn next_number(&self) -> u32 {
        let last = self.committed.iter().filter_map(|a| match a {
            Annotation::Number { value, .. } => Some(*value),
            _ => None,
        });
        last.max().unwrap_or(0) + 1
    }

    pub fn update_draw(&mut self, current: Point, constrain: bool) {
        let Some(draft) = self.draft.as_mut() else {
            return;
        };

        match &mut draft.annotation {
            Annotation::Text { .. } => {}
            Annotation::Number { center, .. } => *center = current,
            Annotation::Freehand {
                points, times_ms, ..
            } => {
                if points
                    .last()
                    .is_none_or(|prev| prev.dist_sq(current) >= FREEHAND_MIN_SPACING_SQ)
                {
                    points.push(current);
                    times_ms.push(draft.started_at.elapsed().as_secs_f32() * 1000.0);
                }
            }
            Annotation::Line { start, end, .. } | Annotation::Arrow { start, end, .. } => {
                *end = if constrain {
                    shapes::snap_angle_45(*start, current)
                } else {
                    current
                };
            }
            Annotation::Rect { rect, .. }
            | Annotation::Ellipse { rect, .. }
            | Annotation::Blur { rect, .. } => {
                *rect = if constrain {
                    shapes::constrain_square(draft.anchor, current)
                } else {
                    Rect::from_points(draft.anchor, current)
                };
            }
        }
    }

    pub fn finish_draw(&mut self, maybe_end: Option<Point>, constrain: bool) {
        if let Some(end) = maybe_end {
            self.update_draw(end, constrain);
        }
        let Some(draft) = self.draft.take() else {
            return;
        };
        if draft.annotation.is_meaningful() {
            self.committed.push(draft.annotation);
            self.redo_stack.clear();
        }
    }

    pub fn set_active_stroke_width(&mut self, width: f32) {
        if let Some(draft) = self.draft.as_mut() {
            draft.annotation.style_mut().stroke_width = width;
        }
    }

    pub fn set_active_color(&mut self, color: [u8; 4]) {
        if let Some(draft) = self.draft.as_mut() {
            draft.annotation.style_mut().color = color;
        }
    }

    pub fn set_active_sketchy(&mut self, sketchy: bool) {
        if let Some(draft) = self.draft.as_mut() {
            draft.annotation.style_mut().sketchy = sketchy;
        }
    }

    pub fn undo(&mut self) -> bool {
        if let Some(last) = self.committed.pop() {
            self.redo_stack.push(last);
            true
        } else {
            false
        }
    }

    pub fn redo(&mut self) -> bool {
        if let Some(next) = self.redo_stack.pop() {
            self.committed.push(next);
            true
        } else {
            false
        }
    }
}
