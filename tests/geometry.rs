use jscd_shot::geometry::{Point, Rect, ResizeHandle};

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

    assert_eq!(
        sel.intersect(&m1),
        Some(Rect::new(1800.0, 200.0, 120.0, 300.0))
    );
    assert_eq!(
        sel.intersect(&m2),
        Some(Rect::new(1920.0, 200.0, 280.0, 300.0))
    );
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

#[test]
fn unrolling_keeps_one_edge_in_place() {
    let bar = Rect::new(10.0, 20.0, 100.0, 40.0);
    assert_eq!(
        bar.unrolled_down(0.5, false),
        Rect::new(10.0, 20.0, 100.0, 20.0)
    );
    assert_eq!(bar.unrolled_down(0.5, true).bottom(), bar.bottom());
    assert_eq!(bar.unrolled_right(0.25, true).right(), bar.right());
    assert_eq!(bar.unrolled_right(1.0, true), bar);
}
