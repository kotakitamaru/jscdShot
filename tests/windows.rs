mod common;

use common::{drag, monitor, press, release};
use iced::keyboard::Modifiers;
use iced::mouse::Button;
use jscd_shot::annotations::ToolKind;
use jscd_shot::app::{AppEvent, AppState};
use jscd_shot::geometry::{Point, Rect};
use jscd_shot::platform::{windows_hyprland, windows_kwin};

const SCREEN: Rect = Rect::new(0.0, 0.0, 1920.0, 1080.0);
const FRONT: Rect = Rect::new(100.0, 100.0, 400.0, 300.0);
const BACK: Rect = Rect::new(300.0, 200.0, 1800.0, 700.0);

fn state() -> AppState {
    let mut state = AppState::new(vec![monitor(SCREEN, 1.0, [0; 4])]);
    state.windows = vec![FRONT, BACK];
    state
}

fn hold_key(state: &mut AppState, held: bool) {
    state.handle_event(AppEvent::PickWindow(held));
}

fn click(state: &mut AppState, at: Point) {
    press(state, at, Button::Left);
    release(state, at, Button::Left);
}

fn hover(state: &mut AppState, at: Point) -> Option<Rect> {
    state.handle_event(AppEvent::PointerMoved {
        monitor_idx: 0,
        local: at,
    });
    state.hovered_window()
}

#[test]
fn picking_selects_the_front_window_even_over_a_selection() {
    let mut state = state();
    hold_key(&mut state, true);
    click(&mut state, Point::new(350.0, 250.0));
    assert_eq!(state.selection.rect(), Some(FRONT));

    state.handle_event(AppEvent::SelectTool(ToolKind::Arrow));
    click(&mut state, Point::new(1000.0, 500.0));
    let on_screen = Rect::new(300.0, 200.0, 1620.0, 700.0);
    assert_eq!(state.selection.rect(), Some(on_screen));

    click(&mut state, Point::new(50.0, 1000.0));
    assert_eq!(state.selection.rect(), Some(on_screen));
    assert!(state.annotations.committed().is_empty());
}

#[test]
fn windows_are_highlighted_only_while_the_key_is_held() {
    let mut state = state();
    let (inside, outside) = (Point::new(150.0, 150.0), Point::new(20.0, 20.0));
    assert_eq!(hover(&mut state, inside), None);
    state.handle_event(AppEvent::ModifiersChanged(Modifiers::CTRL));
    assert_eq!(hover(&mut state, inside), None);

    hold_key(&mut state, true);
    assert_eq!(hover(&mut state, inside), Some(FRONT));
    assert_eq!(hover(&mut state, outside), None);

    assert_eq!(hover(&mut state, inside), Some(FRONT));
    hold_key(&mut state, false);
    assert_eq!(state.hovered_window(), None);
}

#[test]
fn without_the_key_windows_do_not_matter() {
    let mut state = state();
    click(&mut state, Point::new(150.0, 150.0));
    assert_eq!(state.selection.rect(), None);

    let (start, end) = (Point::new(150.0, 150.0), Point::new(350.0, 250.0));
    drag(&mut state, start, end, Button::Left);
    assert_eq!(
        state.selection.rect(),
        Some(Rect::new(150.0, 150.0, 200.0, 100.0))
    );
}

#[test]
fn reads_windows_from_kwin() {
    assert_eq!(
        windows_kwin::parse("0 20 1920 1060\n-55.5 710.25 373 210"),
        [
            Rect::new(0.0, 20.0, 1920.0, 1060.0),
            Rect::new(-55.5, 710.25, 373.0, 210.0),
        ]
    );
    assert!(windows_kwin::parse("").is_empty());
}

#[test]
fn reads_visible_windows_from_hyprland_front_to_back() {
    let monitors = r#"[
        {"activeWorkspace": {"id": 1, "name": "1"}, "specialWorkspace": {"id": 0, "name": ""}},
        {"activeWorkspace": {"id": 3, "name": "3"},
         "specialWorkspace": {"id": -99, "name": "special:magic"}}
    ]"#;
    let window = |x: i32, workspace: &str, more: &str| {
        format!(
            r#"{{"at": [{x}, 0], "size": [10, 10], "workspace": {{"name": "{workspace}"}},
                "mapped": true, "hidden": false, {more}}}"#
        )
    };
    let clients = [
        window(1, "1", r#""floating": true, "fullscreen": 0"#),
        window(2, "1", r#""floating": false, "fullscreen": 0"#),
        window(3, "3", r#""floating": false, "fullscreen": 2"#),
        window(4, "special:magic", r#""floating": true"#),
        window(5, "2", r#""floating": true"#),
        window(6, "1", r#""floating": true, "visible": false"#),
        window(7, "1", r#""floating": false, "fullscreen": false"#),
    ];
    let clients = format!("[{}]", clients.join(","));
    let found = windows_hyprland::parse(monitors, &clients).unwrap();
    let order: Vec<f32> = found.iter().map(|w| w.x).collect();
    assert_eq!(order, [3.0, 4.0, 1.0, 7.0, 2.0]);

    assert!(windows_hyprland::parse("unknown request", "[]").is_err());
}
