use std::time::Instant;

use crate::annotations::shapes::{constrain_square, snap_angle_45};
use crate::annotations::{Annotation, Style, ToolKind};
use crate::geometry::{Point, Rect};

const FREEHAND_MIN_SPACING_SQ: f32 = 0.5 * 0.5;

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
                    snap_angle_45(*start, current)
                } else {
                    current
                };
            }
            Annotation::Rect { rect, .. }
            | Annotation::Ellipse { rect, .. }
            | Annotation::Blur { rect, .. } => {
                *rect = if constrain {
                    constrain_square(draft.anchor, current)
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
