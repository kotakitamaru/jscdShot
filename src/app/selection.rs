use crate::geometry::{Point, Rect, ResizeHandle};

pub const MIN_SELECTION_SIZE: f32 = 4.0;
pub const HANDLE_HIT_RADIUS: f32 = 10.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SelectionHit {
    Handle(ResizeHandle),
    Inside,
    Outside,
}

#[derive(Debug, Clone, Copy)]
enum DragMode {
    Creating {
        anchor: Point,
        previous: Option<Rect>,
    },
    Moving {
        offset: Point,
        size: (f32, f32),
    },
    Resizing {
        handle: ResizeHandle,
        start_rect: Rect,
        grab: Point,
    },
}

#[derive(Debug, Default)]
pub struct Selection {
    rect: Option<Rect>,
    drag: Option<DragMode>,
    last_pointer: Option<Point>,
}

impl Selection {
    pub fn rect(&self) -> Option<Rect> {
        self.rect
    }

    pub fn select(&mut self, rect: Rect) {
        self.rect = Some(rect);
    }

    pub fn is_dragging(&self) -> bool {
        self.drag.is_some()
    }

    pub fn is_moving(&self) -> bool {
        matches!(self.drag, Some(DragMode::Moving { .. }))
    }

    pub fn resizing_handle(&self) -> Option<ResizeHandle> {
        match self.drag {
            Some(DragMode::Resizing { handle, .. }) => Some(handle),
            _ => None,
        }
    }

    pub fn hit_test(&self, global: Point) -> SelectionHit {
        let Some(rect) = self.rect else {
            return SelectionHit::Outside;
        };
        if let Some(handle) = rect.hit_test_handle(global, HANDLE_HIT_RADIUS) {
            return SelectionHit::Handle(handle);
        }
        if rect.contains(global) {
            SelectionHit::Inside
        } else {
            SelectionHit::Outside
        }
    }

    /// Resizes from a handle, moves from inside, or creates a new selection from outside.
    pub fn begin_drag(&mut self, global: Point, bounds: &Rect) {
        let p = bounds.clamp_point(global);
        match (self.hit_test(p), self.rect) {
            (SelectionHit::Handle(handle), Some(rect)) => {
                self.start_drag(
                    p,
                    DragMode::Resizing {
                        handle,
                        start_rect: rect,
                        grab: Point::default(),
                    },
                );
            }
            (SelectionHit::Inside, _) => self.begin_move(p, bounds),
            (_, previous) => {
                self.start_drag(
                    p,
                    DragMode::Creating {
                        anchor: p,
                        previous,
                    },
                );
            }
        }
    }

    pub fn begin_move(&mut self, global: Point, bounds: &Rect) {
        let Some(rect) = self.rect else {
            return;
        };
        let p = bounds.clamp_point(global);
        self.start_drag(
            p,
            DragMode::Moving {
                offset: Point::new(p.x - rect.x, p.y - rect.y),
                size: (rect.width, rect.height),
            },
        );
    }

    pub fn nudge(&mut self, dx: f32, dy: f32, bounds: &Rect) {
        if self.is_dragging() {
            return;
        }
        if let Some(rect) = &mut self.rect {
            *rect =
                Rect::new(rect.x + dx, rect.y + dy, rect.width, rect.height).clamp_inside(bounds);
        }
    }

    /// Resizes the nearest side or corner without moving it to the pointer.
    pub fn begin_resize(&mut self, global: Point, bounds: &Rect) {
        let Some(rect) = self.rect else {
            return;
        };
        let p = bounds.clamp_point(global);
        let handle = rect.nearest_handle(p);
        let edge = rect.handle_position(handle);
        self.start_drag(
            p,
            DragMode::Resizing {
                handle,
                start_rect: rect,
                grab: Point::new(p.x - edge.x, p.y - edge.y),
            },
        );
    }

    fn start_drag(&mut self, pointer: Point, mode: DragMode) {
        self.last_pointer = Some(pointer);
        self.drag = Some(mode);
    }

    pub fn update_drag(&mut self, global: Point, bounds: &Rect) {
        let Some(mode) = self.drag else {
            return;
        };
        let p = bounds.clamp_point(global);
        self.last_pointer = Some(p);
        self.apply_drag(mode, p, bounds);
    }

    pub fn finish_drag(&mut self, maybe_global: Option<Point>, bounds: &Rect) {
        let Some(mode) = self.drag.take() else {
            return;
        };
        let p = maybe_global
            .map(|g| bounds.clamp_point(g))
            .or(self.last_pointer);
        self.last_pointer = None;

        if let Some(p) = p {
            self.apply_drag(mode, p, bounds);
        }

        if let Some(r) = self.rect
            && (r.width < MIN_SELECTION_SIZE || r.height < MIN_SELECTION_SIZE)
        {
            match mode {
                DragMode::Creating { previous, .. } => self.rect = previous,
                DragMode::Resizing { start_rect, .. } => self.rect = Some(start_rect),
                DragMode::Moving { .. } => {}
            }
        }
    }

    fn apply_drag(&mut self, mode: DragMode, p: Point, bounds: &Rect) {
        match mode {
            DragMode::Creating { anchor, .. } => {
                self.rect = Some(Rect::from_points(anchor, p));
            }
            DragMode::Moving {
                offset,
                size: (w, h),
            } => {
                let candidate = Rect::new(p.x - offset.x, p.y - offset.y, w, h);
                self.rect = Some(candidate.clamp_inside(bounds));
            }
            DragMode::Resizing {
                handle,
                start_rect,
                grab,
            } => {
                let edge = bounds.clamp_point(Point::new(p.x - grab.x, p.y - grab.y));
                self.rect = Some(resize_rect(start_rect, handle, edge));
            }
        }
    }
}

fn resize_rect(start: Rect, handle: ResizeHandle, p: Point) -> Rect {
    use ResizeHandle::*;

    let (mut x0, mut y0) = (start.x, start.y);
    let (mut x1, mut y1) = (start.right(), start.bottom());
    match handle {
        NorthWest | West | SouthWest => x0 = p.x,
        NorthEast | East | SouthEast => x1 = p.x,
        North | South => {}
    }
    match handle {
        NorthWest | North | NorthEast => y0 = p.y,
        SouthWest | South | SouthEast => y1 = p.y,
        East | West => {}
    }
    Rect::from_points(Point::new(x0, y0), Point::new(x1, y1))
}
