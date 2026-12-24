mod common;

use std::cell::RefCell;
use std::sync::mpsc::channel;

use common::monitor;
use iced::mouse::Button;
use iced::widget::text_editor::{Action, Edit};
use jscd_shot::app::{AppCommand, AppEvent, AppState, Notice, PackStatus, TextStatus};
use jscd_shot::geometry::{Point, Rect};
use jscd_shot::ocr::alphabet::Alphabet;
use jscd_shot::ocr::layout::Layout;
use jscd_shot::ocr::pack::Pack;
use jscd_shot::ocr::reveal::line_by_line;
use jscd_shot::ocr::{Area, Progress};

fn area(x: u32, y: u32) -> Area {
    let (width, height) = (100, 20);
    Area {
        x,
        y,
        width,
        height,
    }
}

fn read(texts: &[&str]) -> Vec<Option<String>> {
    texts.iter().map(|text| Some(text.to_string())).collect()
}

#[test]
fn alphabet_comes_from_letters_that_only_one_has() {
    assert_eq!(Alphabet::of("мова"), Some(Alphabet::Cyrillic));
    assert_eq!(Alphabet::of("Rust"), Some(Alphabet::Latin));
    assert_eq!(Alphabet::of("Руthоn"), Some(Alphabet::Latin));
    assert_eq!(Alphabet::of("ОСатӀ"), Some(Alphabet::Latin));
    assert_eq!(Alphabet::of("рос"), None);
    assert_eq!(Alphabet::of("2010"), None);
}

#[test]
fn lookalike_letters_change_to_the_alphabet_of_the_word() {
    assert_eq!(Alphabet::Cyrillic.unify("cиcтeмa"), "система");
    assert_eq!(Alphabet::Latin.unify("Руthоn"), "Python");
}

#[test]
fn pieces_of_a_line_go_from_left_to_right() {
    let layout = Layout::new(&[area(200, 13), area(0, 40), area(0, 10)]);
    assert_eq!(layout.order(), [2, 0, 1]);
    let progress = layout.progress(&read(&["world", "second", "hello"]));
    assert_eq!(progress.text, "hello world\nsecond");
}

#[test]
fn a_wider_distance_starts_a_paragraph() {
    let layout = Layout::new(&[0, 26, 52, 94, 120].map(|y| area(0, y)));
    let progress = layout.progress(&read(&["a", "b", "c", "d", "e"]));
    assert_eq!(progress.text, "a\nb\nc\n\nd\ne");
    assert_eq!((progress.lines, progress.height), (5, 6));
    let progress = layout.progress(&read(&["a", "b", "c", "", "e"]));
    assert_eq!(progress.text, "a\nb\nc\n\ne");
}

#[test]
fn lines_wait_for_the_ones_above_them() {
    let layout = Layout::new(&[0, 26, 52].map(|y| area(0, y)));
    let text = |text: &str| Some(text.to_string());
    let progress = layout.progress(&[text("a"), None, text("c")]);
    assert_eq!(progress.text, "a");
    assert_eq!((progress.lines_read, progress.lines), (2, 3));
}

#[test]
fn lines_read_together_are_shown_one_by_one() {
    let (sender, updates) = channel();
    let progress = Progress {
        text: "a\nb\nc".to_string(),
        lines_read: 3,
        lines: 3,
        height: 3,
    };
    sender.send(progress).unwrap();
    drop(sender);
    let shown = RefCell::new(Vec::new());
    line_by_line(&updates, |progress| {
        shown.borrow_mut().push(progress.text);
        true
    });
    assert_eq!(shown.into_inner(), ["a", "a\nb", "a\nb\nc", "a\nb\nc"]);
}

fn state_with_selection() -> AppState {
    let screen = Rect::new(0.0, 0.0, 400.0, 300.0);
    let mut state = AppState::new(vec![monitor(screen, 1.0, [0; 4])]);
    state.selection.select(Rect::new(10.0, 10.0, 50.0, 50.0));
    state
}

/// With the text panel open, and `text` in it.
fn state_with_text(text: &str) -> AppState {
    let mut state = state_with_selection();
    state.handle_event(AppEvent::PackChanged(Pack::Latin, PackStatus::Installed));
    let area = state.selection.rect().unwrap();
    let command = state.handle_event(AppEvent::CopyText);
    assert_eq!(command, AppCommand::ReadText(area));
    assert_eq!(status(&state), Some(TextStatus::Reading));
    let progress = Progress {
        text: "part".to_string(),
        lines_read: 1,
        lines: 2,
        height: 2,
    };
    state.handle_event(AppEvent::TextProgress { area, progress });
    assert_eq!(self::text(&state), "part");
    assert_eq!(status(&state), Some(TextStatus::Reading));
    let copy = AppEvent::CopyReadText { selected: true };
    assert_eq!(state.handle_event(copy), AppCommand::None);
    let text = Ok(text.to_string());
    let command = state.handle_event(AppEvent::TextRead { area, text });
    assert_eq!(command, AppCommand::FocusReadText);
    state
}

fn status(state: &AppState) -> Option<TextStatus> {
    state.text_panel.as_ref().map(|panel| panel.status)
}

fn text(state: &AppState) -> String {
    state.text_panel.as_ref().unwrap().content.text()
}

fn click_screenshot(state: &mut AppState) {
    state.handle_event(AppEvent::PointerDown {
        monitor_idx: 0,
        local: Point::new(200.0, 200.0),
        button: Button::Left,
    });
}

#[test]
fn copying_text_needs_a_language() {
    let mut state = state_with_selection();
    assert_eq!(state.handle_event(AppEvent::CopyText), AppCommand::None);
    assert_eq!(state.notice, Some(Notice::NoLanguages));
    assert!(state.text_panel.is_none());
}

#[test]
fn text_can_be_changed_before_copying() {
    let mut state = state_with_text("one\ntwo");
    assert_eq!(status(&state), Some(TextStatus::Ready));
    let insert = Action::Edit(Edit::Insert('x'));
    state.handle_event(AppEvent::EditReadText(insert));
    assert_eq!(text(&state), "one\ntwox");

    click_screenshot(&mut state);
    assert_eq!(status(&state), Some(TextStatus::Ready));
    assert_eq!(state.handle_event(AppEvent::Dismiss), AppCommand::None);
    assert_eq!(status(&state), None);
    assert!(state.selection.rect().is_some());
}

#[test]
fn unchanged_text_closes_by_clicking_the_screenshot() {
    let mut state = state_with_text("one");
    click_screenshot(&mut state);
    assert_eq!(status(&state), None);
    assert!(state.selection.rect().is_some());
}

#[test]
fn an_empty_result_is_explained() {
    let state = state_with_text("");
    assert_eq!(status(&state), Some(TextStatus::Nothing));
}

#[test]
fn text_that_arrives_after_closing_is_ignored() {
    let mut state = state_with_selection();
    state.handle_event(AppEvent::PackChanged(Pack::Latin, PackStatus::Installed));
    let area = state.selection.rect().unwrap();
    state.handle_event(AppEvent::CopyText);
    state.handle_event(AppEvent::CloseText);
    let text = Ok("late".to_string());
    let command = state.handle_event(AppEvent::TextRead { area, text });
    assert_eq!(command, AppCommand::None);
    assert_eq!(status(&state), None);
}
