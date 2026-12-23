#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

impl Point {
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }

    pub fn dist_sq(self, other: Point) -> f32 {
        let dx = self.x - other.x;
        let dy = self.y - other.y;
        dx * dx + dy * dy
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResizeHandle {
    NorthWest,
    North,
    NorthEast,
    East,
    SouthEast,
    South,
    SouthWest,
    West,
}

impl ResizeHandle {
    pub const ALL: [ResizeHandle; 8] = [
        ResizeHandle::NorthWest,
        ResizeHandle::North,
        ResizeHandle::NorthEast,
        ResizeHandle::East,
        ResizeHandle::SouthEast,
        ResizeHandle::South,
        ResizeHandle::SouthWest,
        ResizeHandle::West,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    pub fn from_points(a: Point, b: Point) -> Self {
        let min_x = a.x.min(b.x);
        let min_y = a.y.min(b.y);
        let max_x = a.x.max(b.x);
        let max_y = a.y.max(b.y);
        Self {
            x: min_x,
            y: min_y,
            width: max_x - min_x,
            height: max_y - min_y,
        }
    }

    pub fn right(&self) -> f32 {
        self.x + self.width
    }

    pub fn bottom(&self) -> f32 {
        self.y + self.height
    }

    pub fn center_x(&self) -> f32 {
        self.x + self.width * 0.5
    }

    pub fn center_y(&self) -> f32 {
        self.y + self.height * 0.5
    }

    pub fn contains(&self, p: Point) -> bool {
        p.x >= self.x && p.x <= self.right() && p.y >= self.y && p.y <= self.bottom()
    }

    pub fn intersect(&self, other: &Rect) -> Option<Rect> {
        let x0 = self.x.max(other.x);
        let y0 = self.y.max(other.y);
        let x1 = self.right().min(other.right());
        let y1 = self.bottom().min(other.bottom());
        if x1 > x0 && y1 > y0 {
            Some(Rect::new(x0, y0, x1 - x0, y1 - y0))
        } else {
            None
        }
    }

    /// The rect on the way from this one to `other`, for `progress` from 0 to 1.
    pub fn towards(&self, other: &Rect, progress: f32) -> Rect {
        let mix = |from: f32, to: f32| from + (to - from) * progress;
        Rect::new(
            mix(self.x, other.x),
            mix(self.y, other.y),
            mix(self.width, other.width),
            mix(self.height, other.height),
        )
    }

    /// The first `share` of the height, measured from the bottom if `from_bottom`.
    pub fn unrolled_down(&self, share: f32, from_bottom: bool) -> Rect {
        let height = self.height * share;
        let y = if from_bottom {
            self.bottom() - height
        } else {
            self.y
        };
        Rect::new(self.x, y, self.width, height)
    }

    /// The first `share` of the width, measured from the right if `from_right`.
    pub fn unrolled_right(&self, share: f32, from_right: bool) -> Rect {
        let width = self.width * share;
        let x = if from_right {
            self.right() - width
        } else {
            self.x
        };
        Rect::new(x, self.y, width, self.height)
    }

    pub fn to_local(&self, origin_rect: &Rect) -> Rect {
        Rect::new(
            self.x - origin_rect.x,
            self.y - origin_rect.y,
            self.width,
            self.height,
        )
    }

    pub fn union_all(rects: &[Rect]) -> Option<Rect> {
        let first = rects.first()?;
        let mut min_x = first.x;
        let mut min_y = first.y;
        let mut max_x = first.right();
        let mut max_y = first.bottom();
        for r in &rects[1..] {
            min_x = min_x.min(r.x);
            min_y = min_y.min(r.y);
            max_x = max_x.max(r.right());
            max_y = max_y.max(r.bottom());
        }
        Some(Rect::new(min_x, min_y, max_x - min_x, max_y - min_y))
    }

    pub fn clamp_point(&self, p: Point) -> Point {
        Point::new(
            p.x.clamp(self.x, self.right()),
            p.y.clamp(self.y, self.bottom()),
        )
    }

    pub fn clamp_inside(&self, bounds: &Rect) -> Rect {
        let w = self.width.min(bounds.width);
        let h = self.height.min(bounds.height);
        let x = self.x.clamp(bounds.x, (bounds.right() - w).max(bounds.x));
        let y = self.y.clamp(bounds.y, (bounds.bottom() - h).max(bounds.y));
        Rect::new(x, y, w, h)
    }

    pub fn handle_position(&self, handle: ResizeHandle) -> Point {
        match handle {
            ResizeHandle::NorthWest => Point::new(self.x, self.y),
            ResizeHandle::North => Point::new(self.center_x(), self.y),
            ResizeHandle::NorthEast => Point::new(self.right(), self.y),
            ResizeHandle::East => Point::new(self.right(), self.center_y()),
            ResizeHandle::SouthEast => Point::new(self.right(), self.bottom()),
            ResizeHandle::South => Point::new(self.center_x(), self.bottom()),
            ResizeHandle::SouthWest => Point::new(self.x, self.bottom()),
            ResizeHandle::West => Point::new(self.x, self.center_y()),
        }
    }

    /// Splits the rect into a 3x3 grid: outer cells pick their side or corner, the center cell
    /// picks the nearest corner.
    pub fn nearest_handle(&self, p: Point) -> ResizeHandle {
        let u = (p.x - self.x) / self.width;
        let v = (p.y - self.y) / self.height;
        let middle = 1.0 / 3.0..2.0 / 3.0;

        match (middle.contains(&u), middle.contains(&v)) {
            (true, false) if v < 0.5 => ResizeHandle::North,
            (true, false) => ResizeHandle::South,
            (false, true) if u < 0.5 => ResizeHandle::West,
            (false, true) => ResizeHandle::East,
            _ => match (u < 0.5, v < 0.5) {
                (true, true) => ResizeHandle::NorthWest,
                (false, true) => ResizeHandle::NorthEast,
                (true, false) => ResizeHandle::SouthWest,
                (false, false) => ResizeHandle::SouthEast,
            },
        }
    }

    pub fn hit_test_handle(&self, p: Point, radius: f32) -> Option<ResizeHandle> {
        let r2 = radius * radius;
        let mut best: Option<(ResizeHandle, f32)> = None;
        for handle in ResizeHandle::ALL {
            let d2 = self.handle_position(handle).dist_sq(p);
            if d2 <= r2 && best.is_none_or(|(_, best_d2)| d2 < best_d2) {
                best = Some((handle, d2));
            }
        }
        best.map(|(h, _)| h)
    }
}
