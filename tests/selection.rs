use jscd_shot::geometry::{Point, Rect};
use jscd_shot::selection::Selection;

const DESKTOP: Rect = Rect::new(0.0, 0.0, 3840.0, 1440.0);

#[test]
fn create_move_and_resize_with_flip() {
    let mut sel = Selection::default();

    assert!(sel.begin_drag(Point::new(100.0, 100.0), true, &DESKTOP));
    sel.update_drag(Point::new(300.0, 250.0), &DESKTOP);
    sel.finish_drag(None, &DESKTOP);
    assert_eq!(sel.rect(), Some(Rect::new(100.0, 100.0, 200.0, 150.0)));

    assert!(sel.begin_drag(Point::new(150.0, 150.0), true, &DESKTOP));
    sel.update_drag(Point::new(250.0, 200.0), &DESKTOP);
    sel.finish_drag(None, &DESKTOP);
    assert_eq!(sel.rect(), Some(Rect::new(200.0, 150.0, 200.0, 150.0)));

    assert!(sel.begin_drag(Point::new(400.0, 300.0), true, &DESKTOP));
    sel.update_drag(Point::new(100.0, 50.0), &DESKTOP);
    sel.finish_drag(None, &DESKTOP);
    assert_eq!(sel.rect(), Some(Rect::new(100.0, 50.0, 100.0, 100.0)));
}

#[test]
fn tiny_initial_click_discards_selection() {
    let mut sel = Selection::default();
    assert!(sel.begin_drag(Point::new(500.0, 500.0), true, &DESKTOP));
    sel.finish_drag(Some(Point::new(501.0, 502.0)), &DESKTOP);
    assert_eq!(sel.rect(), None);
}
