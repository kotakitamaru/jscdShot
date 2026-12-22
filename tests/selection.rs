use jscd_shot::app::selection::Selection;
use jscd_shot::geometry::{Point, Rect};

const DESKTOP: Rect = Rect::new(0.0, 0.0, 3840.0, 1440.0);

#[test]
fn create_move_and_resize_with_flip() {
    let mut sel = Selection::default();

    sel.begin_drag(Point::new(100.0, 100.0), &DESKTOP);
    sel.update_drag(Point::new(300.0, 250.0), &DESKTOP);
    sel.finish_drag(None, &DESKTOP);
    assert_eq!(sel.rect(), Some(Rect::new(100.0, 100.0, 200.0, 150.0)));

    sel.begin_drag(Point::new(150.0, 150.0), &DESKTOP);
    sel.update_drag(Point::new(250.0, 200.0), &DESKTOP);
    sel.finish_drag(None, &DESKTOP);
    assert_eq!(sel.rect(), Some(Rect::new(200.0, 150.0, 200.0, 150.0)));

    sel.begin_drag(Point::new(400.0, 300.0), &DESKTOP);
    sel.update_drag(Point::new(100.0, 50.0), &DESKTOP);
    sel.finish_drag(None, &DESKTOP);
    assert_eq!(sel.rect(), Some(Rect::new(100.0, 50.0, 100.0, 100.0)));
}

#[test]
fn tiny_initial_click_discards_selection() {
    let mut sel = Selection::default();
    sel.begin_drag(Point::new(500.0, 500.0), &DESKTOP);
    sel.finish_drag(Some(Point::new(501.0, 502.0)), &DESKTOP);
    assert_eq!(sel.rect(), None);
}

#[test]
fn dragging_outside_replaces_selection() {
    let mut sel = Selection::default();
    sel.begin_drag(Point::new(100.0, 100.0), &DESKTOP);
    sel.finish_drag(Some(Point::new(300.0, 250.0)), &DESKTOP);

    sel.begin_drag(Point::new(900.0, 700.0), &DESKTOP);
    sel.update_drag(Point::new(700.0, 600.0), &DESKTOP);
    sel.finish_drag(None, &DESKTOP);
    assert_eq!(sel.rect(), Some(Rect::new(700.0, 600.0, 200.0, 100.0)));
}

#[test]
fn click_outside_keeps_selection() {
    let mut sel = Selection::default();
    sel.begin_drag(Point::new(100.0, 100.0), &DESKTOP);
    sel.finish_drag(Some(Point::new(300.0, 250.0)), &DESKTOP);

    sel.begin_drag(Point::new(900.0, 700.0), &DESKTOP);
    sel.finish_drag(Some(Point::new(901.0, 702.0)), &DESKTOP);
    assert_eq!(sel.rect(), Some(Rect::new(100.0, 100.0, 200.0, 150.0)));
}

#[test]
fn nudging_moves_the_selection_and_stops_at_the_desktop_edge() {
    let mut sel = Selection::default();
    sel.nudge(1.0, 0.0, &DESKTOP);
    assert_eq!(sel.rect(), None);

    sel.begin_drag(Point::new(5.0, 100.0), &DESKTOP);
    sel.nudge(1.0, 0.0, &DESKTOP);
    sel.finish_drag(Some(Point::new(205.0, 250.0)), &DESKTOP);
    assert_eq!(sel.rect(), Some(Rect::new(5.0, 100.0, 200.0, 150.0)));

    sel.nudge(1.0, -1.0, &DESKTOP);
    assert_eq!(sel.rect(), Some(Rect::new(6.0, 99.0, 200.0, 150.0)));

    sel.nudge(-10.0, 0.0, &DESKTOP);
    assert_eq!(sel.rect(), Some(Rect::new(0.0, 99.0, 200.0, 150.0)));
}
