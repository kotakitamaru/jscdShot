use iced::mouse::Button;
use image::RgbaImage;
use jscd_shot::app::{AppEvent, AppState};
use jscd_shot::geometry::{Point, Rect};
use jscd_shot::platform::MonitorCapture;

fn monitor(name: &str, rect: Rect) -> MonitorCapture {
    MonitorCapture {
        name: name.to_string(),
        logical_rect: rect,
        physical_size: (rect.width as u32, rect.height as u32),
        scale: 1.0,
        rgba: RgbaImage::new(1, 1),
    }
}

fn select(state: &mut AppState, start: Point, end: Point) {
    state.handle_event(AppEvent::PointerDown {
        monitor_idx: 0,
        local: start,
        button: Button::Left,
    });
    state.handle_event(AppEvent::PointerMoved {
        monitor_idx: 0,
        local: end,
    });
    state.handle_event(AppEvent::PointerUp {
        monitor_idx: 0,
        local: Some(end),
        button: Button::Left,
    });
}

#[test]
fn dual_pills_place_below_and_right_of_centered_selection() {
    let mut state = AppState::new(vec![monitor("DP-1", Rect::new(0.0, 0.0, 1920.0, 1080.0))]);
    select(&mut state, Point::new(400.0, 200.0), Point::new(1200.0, 700.0));

    let (t_mon, t_pos) = state.tools_bar_placement(410.0, 46.0).unwrap();
    assert_eq!(t_mon, 0);
    assert!(t_pos.y > 700.0);

    let (s_mon, s_pos) = state.style_bar_placement(40.0, 296.0).unwrap();
    assert_eq!(s_mon, 0);
    assert!(s_pos.x > 1200.0);
}

#[test]
fn style_bar_flips_left_when_selection_touches_right_edge() {
    let mut state = AppState::new(vec![monitor("DP-1", Rect::new(0.0, 0.0, 1920.0, 1080.0))]);
    select(&mut state, Point::new(1400.0, 200.0), Point::new(1910.0, 700.0));

    let (s_mon, s_pos) = state.style_bar_placement(40.0, 296.0).unwrap();
    assert_eq!(s_mon, 0);
    assert!(s_pos.x + 40.0 < 1400.0);
}

#[test]
fn tools_bar_flips_above_when_selection_touches_bottom_edge() {
    let mut state = AppState::new(vec![monitor("DP-1", Rect::new(0.0, 0.0, 1920.0, 1080.0))]);
    select(&mut state, Point::new(400.0, 600.0), Point::new(1200.0, 1070.0));

    let (t_mon, t_pos) = state.tools_bar_placement(410.0, 46.0).unwrap();
    assert_eq!(t_mon, 0);
    assert!(t_pos.y + 46.0 < 600.0);
}

#[test]
fn drawing_tool_can_start_outside_selection_box() {
    let mut state = AppState::new(vec![monitor("DP-1", Rect::new(0.0, 0.0, 1920.0, 1080.0))]);
    select(&mut state, Point::new(400.0, 200.0), Point::new(800.0, 600.0));

    state.handle_event(AppEvent::SelectTool(
        jscd_shot::annotations::ToolKind::Arrow,
    ));
    state.handle_event(AppEvent::PointerDown {
        monitor_idx: 0,
        local: Point::new(100.0, 100.0),
        button: Button::Left,
    });
    state.handle_event(AppEvent::PointerMoved {
        monitor_idx: 0,
        local: Point::new(500.0, 300.0),
    });
    state.handle_event(AppEvent::PointerUp {
        monitor_idx: 0,
        local: Some(Point::new(500.0, 300.0)),
        button: Button::Left,
    });

    assert_eq!(state.annotations.committed().len(), 1);
}
