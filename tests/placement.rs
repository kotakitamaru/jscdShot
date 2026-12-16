mod common;

use common::{drag, monitor};
use iced::mouse::Button;
use jscd_shot::app::{AppEvent, AppState};
use jscd_shot::geometry::{Point, Rect};
use jscd_shot::ui::placement;

const SCREEN: Rect = Rect::new(0.0, 0.0, 1920.0, 1080.0);

#[test]
fn dual_pills_place_below_and_right_of_centered_selection() {
    let mut state = AppState::new(vec![monitor(SCREEN, 1.0, [0; 4])]);
    drag(
        &mut state,
        Point::new(400.0, 200.0),
        Point::new(1200.0, 700.0),
        Button::Left,
    );

    let (t_mon, t_pos) = placement::tools_bar(&state, 410.0, 46.0).unwrap();
    assert_eq!(t_mon, 0);
    assert!(t_pos.y > 700.0);

    let (s_mon, s_pos) = placement::style_bar(&state, 40.0, 296.0).unwrap();
    assert_eq!(s_mon, 0);
    assert!(s_pos.x > 1200.0);
}

#[test]
fn style_bar_flips_left_when_selection_touches_right_edge() {
    let mut state = AppState::new(vec![monitor(SCREEN, 1.0, [0; 4])]);
    drag(
        &mut state,
        Point::new(1400.0, 200.0),
        Point::new(1910.0, 700.0),
        Button::Left,
    );

    let (s_mon, s_pos) = placement::style_bar(&state, 40.0, 296.0).unwrap();
    assert_eq!(s_mon, 0);
    assert!(s_pos.x + 40.0 < 1400.0);
}

#[test]
fn tools_bar_flips_above_when_selection_touches_bottom_edge() {
    let mut state = AppState::new(vec![monitor(SCREEN, 1.0, [0; 4])]);
    drag(
        &mut state,
        Point::new(400.0, 600.0),
        Point::new(1200.0, 1070.0),
        Button::Left,
    );

    let (t_mon, t_pos) = placement::tools_bar(&state, 410.0, 46.0).unwrap();
    assert_eq!(t_mon, 0);
    assert!(t_pos.y + 46.0 < 600.0);
}

#[test]
fn drawing_tool_can_start_outside_selection_box() {
    let mut state = AppState::new(vec![monitor(SCREEN, 1.0, [0; 4])]);
    drag(
        &mut state,
        Point::new(400.0, 200.0),
        Point::new(800.0, 600.0),
        Button::Left,
    );

    state.handle_event(AppEvent::SelectTool(
        jscd_shot::annotations::ToolKind::Arrow,
    ));
    drag(
        &mut state,
        Point::new(100.0, 100.0),
        Point::new(500.0, 300.0),
        Button::Left,
    );

    assert_eq!(state.annotations.committed().len(), 1);
}
