use iced::keyboard::Modifiers;
use iced::mouse::Button;
use image::RgbaImage;
use jscd_shot::annotations::ToolKind;
use jscd_shot::app::{AppEvent, AppState};
use jscd_shot::geometry::{Point, Rect, ResizeHandle};
use jscd_shot::platform::MonitorCapture;

fn down(state: &mut AppState, x: f32, y: f32, button: Button) {
    state.handle_event(AppEvent::PointerDown {
        monitor_idx: 0,
        local: Point::new(x, y),
        button,
    });
}

fn up(state: &mut AppState, x: f32, y: f32, button: Button) {
    state.handle_event(AppEvent::PointerUp {
        monitor_idx: 0,
        local: Some(Point::new(x, y)),
        button,
    });
}

fn drag(state: &mut AppState, from: (f32, f32), to: (f32, f32), button: Button) {
    down(state, from.0, from.1, button);
    up(state, to.0, to.1, button);
}

fn state_with_pen_and_selection() -> AppState {
    let mut state = AppState::new(vec![MonitorCapture {
        name: "DP-1".to_string(),
        logical_rect: Rect::new(0.0, 0.0, 1920.0, 1080.0),
        physical_size: (1920, 1080),
        scale: 1.0,
        rgba: RgbaImage::new(1, 1),
    }]);
    drag(&mut state, (300.0, 300.0), (600.0, 600.0), Button::Left);
    state.handle_event(AppEvent::SelectTool(ToolKind::Freehand));
    state
}

fn hold_alt(state: &mut AppState) {
    state.handle_event(AppEvent::ModifiersChanged(Modifiers::ALT));
}

#[test]
fn alt_left_drag_moves_selection_without_drawing() {
    let mut state = state_with_pen_and_selection();
    hold_alt(&mut state);
    drag(&mut state, (450.0, 450.0), (500.0, 430.0), Button::Left);
    assert_eq!(state.selection.rect(), Some(Rect::new(350.0, 280.0, 300.0, 300.0)));
    assert!(state.annotations.committed().is_empty());
}

#[test]
fn alt_right_drag_resizes_corner_relative_to_pointer() {
    let mut state = state_with_pen_and_selection();
    hold_alt(&mut state);
    drag(&mut state, (550.0, 550.0), (600.0, 580.0), Button::Right);
    assert_eq!(state.selection.rect(), Some(Rect::new(300.0, 300.0, 350.0, 330.0)));
}

#[test]
fn alt_right_drag_near_edge_resizes_both_axes() {
    let mut state = state_with_pen_and_selection();
    hold_alt(&mut state);
    drag(&mut state, (320.0, 450.0), (270.0, 500.0), Button::Right);
    assert_eq!(state.selection.rect(), Some(Rect::new(250.0, 300.0, 350.0, 350.0)));
}

#[test]
fn right_button_without_alt_does_nothing() {
    let mut state = state_with_pen_and_selection();
    drag(&mut state, (550.0, 550.0), (600.0, 580.0), Button::Right);
    assert_eq!(state.selection.rect(), Some(Rect::new(300.0, 300.0, 300.0, 300.0)));
    assert!(state.annotations.committed().is_empty());
}

#[test]
fn other_button_does_not_interrupt_drag() {
    let mut state = state_with_pen_and_selection();
    hold_alt(&mut state);
    down(&mut state, 550.0, 550.0, Button::Right);
    drag(&mut state, (560.0, 560.0), (560.0, 560.0), Button::Left);
    assert!(state.selection.is_dragging());
    up(&mut state, 600.0, 600.0, Button::Right);
    assert!(!state.selection.is_dragging());
    assert_eq!(state.selection.rect(), Some(Rect::new(300.0, 300.0, 350.0, 350.0)));
}

#[test]
fn nearest_corner_splits_rect_into_quadrants() {
    let rect = Rect::new(0.0, 0.0, 300.0, 300.0);
    for (x, y, corner) in [
        (140.0, 140.0, ResizeHandle::NorthWest),
        (160.0, 140.0, ResizeHandle::NorthEast),
        (140.0, 160.0, ResizeHandle::SouthWest),
        (160.0, 160.0, ResizeHandle::SouthEast),
        (-50.0, 400.0, ResizeHandle::SouthWest),
    ] {
        assert_eq!(rect.nearest_corner(Point::new(x, y)), corner, "at {x},{y}");
    }
}
