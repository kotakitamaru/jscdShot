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
    Creating { anchor: Point },
    Moving { offset: Point, size: (f32, f32) },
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

    pub fn begin_drag(&mut self, global: Point, allow_move: bool, bounds: &Rect) -> bool {
        let p = bounds.clamp_point(global);
        self.last_pointer = Some(p);

        match self.hit_test(p) {
            SelectionHit::Handle(handle) => {
                if let Some(start_rect) = self.rect {
                    self.drag = Some(DragMode::Resizing {
                        handle,
                        start_rect,
                        grab: Point::default(),
                    });
                    return true;
                }
            }
            SelectionHit::Inside if allow_move => return self.begin_move(p, bounds),
            SelectionHit::Outside if self.rect.is_none() => {
                self.drag = Some(DragMode::Creating { anchor: p });
                self.rect = Some(Rect::from_points(p, p));
                return true;
            }
            _ => {}
        }

        false
    }

    pub fn begin_move(&mut self, global: Point, bounds: &Rect) -> bool {
        let Some(rect) = self.rect else {
            return false;
        };
        let p = bounds.clamp_point(global);
        self.last_pointer = Some(p);
        self.drag = Some(DragMode::Moving {
            offset: Point::new(p.x - rect.x, p.y - rect.y),
            size: (rect.width, rect.height),
        });
        true
    }

    pub fn begin_resize(&mut self, global: Point, bounds: &Rect) -> bool {
        let Some(rect) = self.rect else {
            return false;
        };
        let p = bounds.clamp_point(global);
        let handle = rect.nearest_handle(p);
        let edge = rect.handle_position(handle);
        self.last_pointer = Some(p);
        self.drag = Some(DragMode::Resizing {
            handle,
            start_rect: rect,
            grab: Point::new(p.x - edge.x, p.y - edge.y),
        });
        true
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
                DragMode::Creating { .. } => self.rect = None,
                DragMode::Resizing { start_rect, .. } => self.rect = Some(start_rect),
                DragMode::Moving { .. } => {}
            }
        }
    }

    fn apply_drag(&mut self, mode: DragMode, p: Point, bounds: &Rect) {
        match mode {
            DragMode::Creating { anchor } => {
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
    let mut x0 = start.x;
    let mut y0 = start.y;
    let mut x1 = start.right();
    let mut y1 = start.bottom();

    match handle {
        ResizeHandle::NorthWest => {
            x0 = p.x;
            y0 = p.y;
        }
        ResizeHandle::North => {
            y0 = p.y;
        }
        ResizeHandle::NorthEast => {
            x1 = p.x;
            y0 = p.y;
        }
        ResizeHandle::East => {
            x1 = p.x;
        }
        ResizeHandle::SouthEast => {
            x1 = p.x;
            y1 = p.y;
        }
        ResizeHandle::South => {
            y1 = p.y;
        }
        ResizeHandle::SouthWest => {
            x0 = p.x;
            y1 = p.y;
        }
        ResizeHandle::West => {
            x0 = p.x;
        }
    }

    Rect::from_points(Point::new(x0, y0), Point::new(x1, y1))
}
