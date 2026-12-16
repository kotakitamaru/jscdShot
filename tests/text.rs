use iced::keyboard::key::{Code, Named, Physical};
use iced::keyboard::{Key, Modifiers};
use iced::mouse::Button;
use image::{Rgba, RgbaImage};
use jscd_shot::annotations::{Annotation, Style, ToolKind, text};
use jscd_shot::app::{AppCommand, AppEvent, AppState};
use jscd_shot::export::export_selection_png;
use jscd_shot::geometry::{Point, Rect};
use jscd_shot::platform::MonitorCapture;
use jscd_shot::shortcuts::map_text_key;

const SCREEN: Rect = Rect::new(0.0, 0.0, 400.0, 200.0);

fn monitor() -> MonitorCapture {
    MonitorCapture {
        name: "DP-1".to_string(),
        logical_rect: SCREEN,
        physical_size: (400, 200),
        scale: 1.0,
        rgba: RgbaImage::from_pixel(400, 200, Rgba([255, 255, 255, 255])),
    }
}

fn click(state: &mut AppState, x: f32, y: f32) {
    let local = Point::new(x, y);
    state.handle_event(AppEvent::PointerDown {
        monitor_idx: 0,
        local,
        button: Button::Left,
    });
    state.handle_event(AppEvent::PointerUp {
        monitor_idx: 0,
        local: Some(local),
        button: Button::Left,
    });
}

fn type_text(state: &mut AppState, content: &str) {
    for c in content.chars() {
        state.handle_event(AppEvent::TypeText(c.to_string()));
    }
}

fn editing_state() -> AppState {
    let mut state = AppState::new(vec![monitor()]);
    state.handle_event(AppEvent::PointerDown {
        monitor_idx: 0,
        local: Point::new(0.0, 0.0),
        button: Button::Left,
    });
    state.handle_event(AppEvent::PointerUp {
        monitor_idx: 0,
        local: Some(Point::new(400.0, 200.0)),
        button: Button::Left,
    });
    state.handle_event(AppEvent::SelectTool(ToolKind::Text));
    click(&mut state, 50.0, 60.0);
    state
}

fn committed_texts(state: &AppState) -> Vec<&str> {
    state
        .annotations
        .committed()
        .iter()
        .filter_map(|a| match a {
            Annotation::Text { content, .. } => Some(content.as_str()),
            _ => None,
        })
        .collect()
}

#[test]
fn typing_editing_and_finishing_text() {
    let mut state = editing_state();
    type_text(&mut state, "Їжакк");
    state.handle_event(AppEvent::DeleteText);
    type_text(&mut state, "\n2");
    assert!(state.annotations.is_editing_text());
    state.handle_event(AppEvent::FinishText);

    assert!(!state.annotations.is_editing_text());
    assert_eq!(committed_texts(&state), ["Їжак\n2"]);
}

#[test]
fn clicking_elsewhere_finishes_text_and_next_click_starts_new_one() {
    let mut state = editing_state();
    type_text(&mut state, "a");
    click(&mut state, 200.0, 100.0);
    assert_eq!(committed_texts(&state), ["a"]);
    assert!(!state.annotations.is_editing_text());

    click(&mut state, 200.0, 100.0);
    assert!(state.annotations.is_editing_text());
}

#[test]
fn empty_text_is_discarded() {
    let mut state = editing_state();
    type_text(&mut state, "  ");
    state.handle_event(AppEvent::FinishText);
    assert!(state.annotations.committed().is_empty());
}

#[test]
fn undo_while_typing_removes_the_text() {
    let mut state = editing_state();
    type_text(&mut state, "oops");
    state.handle_event(AppEvent::Undo);
    assert!(!state.annotations.is_editing_text());
    assert!(state.annotations.committed().is_empty());
}

#[test]
fn style_changes_apply_while_typing() {
    let mut state = editing_state();
    type_text(&mut state, "a");
    state.handle_event(AppEvent::SetColor([1, 2, 3, 255]));
    state.handle_event(AppEvent::SetStrokeWidth(10.0));
    state.handle_event(AppEvent::FinishText);
    assert!(matches!(
        state.annotations.committed(),
        [Annotation::Text { style: Style { color: [1, 2, 3, 255], stroke_width: 10.0, .. }, .. }]
    ));
}

#[test]
fn keys_type_letters_instead_of_triggering_shortcuts() {
    let key = Key::Character("к".into());
    let physical = Physical::Code(Code::KeyR);
    assert!(matches!(
        map_text_key(&key, physical, Modifiers::empty(), Some("к")),
        Some(AppEvent::TypeText(t)) if t == "к"
    ));
    assert!(matches!(
        map_text_key(&Key::Character("с".into()), Physical::Code(Code::KeyC), Modifiers::CTRL, Some("\u{3}")),
        Some(AppEvent::CopySelection)
    ));
    let escape = map_text_key(
        &Key::Named(Named::Escape),
        Physical::Code(Code::Escape),
        Modifiers::empty(),
        Some("\u{1b}"),
    );
    assert!(matches!(escape, Some(AppEvent::FinishText)));
    let mut state = editing_state();
    assert_eq!(state.handle_event(escape.unwrap()), AppCommand::None);
}

#[test]
fn both_fonts_cover_ukrainian_and_render_differently() {
    let style = |sketchy| Style {
        sketchy,
        ..Style::default()
    };
    let origin = Point::new(0.0, 0.0);
    for sketchy in [true, false] {
        let missing = text::outline("\u{10FFFF}", origin, style(sketchy));
        for c in "абвгґдеєжзиіїйклмнопрстуфхцчшщьюяАБВГҐДЕЄЖЗИІЇЙЩ→№".chars() {
            let glyph = text::outline(&c.to_string(), origin, style(sketchy));
            assert!(!glyph.is_empty() && glyph != missing, "{c} sketchy={sketchy}");
        }
    }
    assert_ne!(
        text::outline("a", origin, style(true)),
        text::outline("a", origin, style(false))
    );
}

#[test]
fn text_is_rendered_into_export() {
    let text = Annotation::Text {
        pos: Point::new(50.0, 60.0),
        content: "Hi".to_string(),
        style: Style::default(),
    };
    let png = export_selection_png(&[monitor()], SCREEN, &[text]).unwrap();
    let img = image::load_from_memory(&png).unwrap().into_rgba8();
    let red: Vec<_> = img
        .enumerate_pixels()
        .filter(|(_, _, p)| p.0 == [0xFF, 0x3B, 0x30, 0xFF])
        .collect();
    assert!(red.len() > 20);
    assert!(red.iter().all(|(x, y, _)| (50..80).contains(x) && (45..75).contains(y)));
}
