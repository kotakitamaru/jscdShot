/// 2D point in logical screen coordinates (global or monitor-local).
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

/// One of the 8 resize handles on a selection rectangle.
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

/// Axis-aligned rectangle with non-negative `width` and `height`.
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

    /// Returns the overlapping rectangle between `self` and `other`, if non-empty.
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

    /// Translates `self` into the local coordinate space of `origin_rect`.
    pub fn to_local(&self, origin_rect: &Rect) -> Rect {
        Rect::new(
            self.x - origin_rect.x,
            self.y - origin_rect.y,
            self.width,
            self.height,
        )
    }

    /// Bounding box enclosing all given rectangles.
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

    /// Clamps `self` (preserving its size when possible) to stay within `bounds`.
    pub fn clamp_inside(&self, bounds: &Rect) -> Rect {
        let w = self.width.min(bounds.width);
        let h = self.height.min(bounds.height);
        let x = self.x.clamp(bounds.x, (bounds.right() - w).max(bounds.x));
        let y = self.y.clamp(bounds.y, (bounds.bottom() - h).max(bounds.y));
        Rect::new(x, y, w, h)
    }

    /// Position of a given resize handle on this rectangle.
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

    /// Hit-tests the 8 resize handles, returning the closest handle within `radius`.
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn from_points_normalizes_inverted_drag() {
        let r = Rect::from_points(Point::new(200.0, 150.0), Point::new(50.0, 20.0));
        assert_eq!(r, Rect::new(50.0, 20.0, 150.0, 130.0));
    }

    #[test]
    fn intersect_across_adjacent_monitors() {
        let m1 = Rect::new(0.0, 0.0, 1920.0, 1080.0);
        let m2 = Rect::new(1920.0, 100.0, 2560.0, 1440.0);
        let sel = Rect::new(1800.0, 200.0, 400.0, 300.0);

        assert_eq!(sel.intersect(&m1), Some(Rect::new(1800.0, 200.0, 120.0, 300.0)));
        assert_eq!(sel.intersect(&m2), Some(Rect::new(1920.0, 200.0, 280.0, 300.0)));
    }

    #[test]
    fn hit_test_handle_picks_closest_corner() {
        let r = Rect::new(100.0, 100.0, 200.0, 100.0);
        assert_eq!(
            r.hit_test_handle(Point::new(103.0, 104.0), 10.0),
            Some(ResizeHandle::NorthWest)
        );
        assert_eq!(
            r.hit_test_handle(Point::new(200.0, 202.0), 10.0),
            Some(ResizeHandle::South)
        );
        assert_eq!(r.hit_test_handle(Point::new(150.0, 150.0), 10.0), None);
    }
}
