use jscd_shot::annotations::shapes;
use jscd_shot::annotations::{AnnotationStore, Style, ToolKind};
use jscd_shot::geometry::{Point, Rect};

#[test]
fn arrow_geometry_points_along_direction() {
    let g = shapes::arrow_geometry(Point::new(0.0, 0.0), Point::new(100.0, 0.0), 4.0).unwrap();
    assert_eq!(g.head[0], Point::new(100.0, 0.0));
    assert!(g.shaft_end.x > 0.0 && g.shaft_end.x < 100.0);
    assert!((g.head[1].y + g.head[2].y).abs() < 1e-4);
}

#[test]
fn snap_angle_45_snaps_near_horizontal() {
    let p = shapes::snap_angle_45(Point::new(10.0, 10.0), Point::new(110.0, 15.0));
    assert!((p.y - 10.0).abs() < 1e-3);
    assert!(p.x > 100.0);
}

#[test]
fn constrain_square_preserves_quadrant() {
    let r = shapes::constrain_square(Point::new(100.0, 100.0), Point::new(60.0, 80.0));
    assert_eq!(r, Rect::new(60.0, 60.0, 40.0, 40.0));
}

#[test]
fn draw_commit_undo_redo_cycle() {
    let mut store = AnnotationStore::default();
    let style = Style::default();

    assert!(store.begin_draw(ToolKind::Arrow, Point::new(10.0, 10.0), style));
    store.update_draw(Point::new(100.0, 50.0), false);
    assert!(store.is_drawing());
    store.finish_draw(None, false);

    assert!(!store.is_drawing());
    assert_eq!(store.committed().len(), 1);
    assert!(store.can_undo());
    assert!(!store.can_redo());

    assert!(store.undo());
    assert_eq!(store.committed().len(), 0);
    assert!(store.can_redo());

    assert!(store.redo());
    assert_eq!(store.committed().len(), 1);
    assert!(!store.can_redo());
}

#[test]
fn new_stroke_clears_redo_stack() {
    let mut store = AnnotationStore::default();
    let style = Style::default();

    store.begin_draw(ToolKind::Line, Point::new(0.0, 0.0), style);
    store.finish_draw(Some(Point::new(50.0, 50.0)), false);
    store.undo();
    assert!(store.can_redo());

    store.begin_draw(ToolKind::Rect, Point::new(0.0, 0.0), style);
    store.finish_draw(Some(Point::new(30.0, 40.0)), false);
    assert!(!store.can_redo());
    assert_eq!(store.committed().len(), 1);
}

#[test]
fn adjusting_stroke_width_updates_active_draft() {
    let mut store = AnnotationStore::default();
    store.begin_draw(ToolKind::Rect, Point::new(0.0, 0.0), Style::default());
    store.update_draw(Point::new(40.0, 40.0), false);
    store.set_active_stroke_width(12.0);
    store.finish_draw(None, false);

    match &store.committed()[0] {
        jscd_shot::annotations::Annotation::Rect { style, .. } => {
            assert_eq!(style.stroke_width, 12.0);
        }
        other => panic!("expected Rect, got {other:?}"),
    }
}
