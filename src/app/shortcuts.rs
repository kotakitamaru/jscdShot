use iced::keyboard::key::{Code, Named, Physical};
use iced::keyboard::{Key, Modifiers};
use iced::mouse;

use crate::annotations::ToolKind;
use crate::app::AppEvent;

const NUDGE: f32 = 1.0;
const LARGE_NUDGE: f32 = 10.0;
const PICK_WINDOW_KEY: char = 'W';

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PointerAction {
    UseTool,
    MoveSelection,
    ResizeSelection,
}

pub fn map_pointer_shortcut(button: mouse::Button, modifiers: Modifiers) -> Option<PointerAction> {
    match button {
        mouse::Button::Left if modifiers.alt() => Some(PointerAction::MoveSelection),
        mouse::Button::Left => Some(PointerAction::UseTool),
        mouse::Button::Right if modifiers.alt() => Some(PointerAction::ResizeSelection),
        _ => None,
    }
}

/// Key mapping while a text annotation is being typed: only Ctrl shortcuts stay active.
pub fn map_text_key(
    key: &Key,
    physical_key: Physical,
    modifiers: Modifiers,
    text: Option<&str>,
) -> Option<AppEvent> {
    match key {
        Key::Named(Named::Escape) => return Some(AppEvent::FinishText),
        Key::Named(Named::Enter) => return Some(AppEvent::TypeText("\n".to_string())),
        Key::Named(Named::Backspace) => return Some(AppEvent::DeleteText),
        _ => {}
    }
    if modifiers.control() {
        return map_key_shortcut(key, physical_key, modifiers);
    }
    let typed: String = text?.chars().filter(|c| !c.is_control()).collect();
    (!typed.is_empty()).then_some(AppEvent::TypeText(typed))
}

pub fn map_key_shortcut(
    key: &Key,
    physical_key: Physical,
    modifiers: Modifiers,
) -> Option<AppEvent> {
    if matches!(key, Key::Named(Named::Escape))
        || matches!(physical_key, Physical::Code(Code::Escape))
    {
        return Some(AppEvent::Dismiss);
    }

    if let Some((x, y)) = arrow_direction(key) {
        let step = if modifiers.shift() {
            LARGE_NUDGE
        } else {
            NUDGE
        };
        return (!modifiers.control() && !modifiers.alt()).then_some(AppEvent::NudgeSelection {
            dx: x * step,
            dy: y * step,
        });
    }

    let letter = shortcut_letter(key, physical_key)?;
    if modifiers.control() {
        return match letter {
            'C' => Some(AppEvent::CopySelection),
            'S' => Some(AppEvent::SaveSelection),
            'Z' if modifiers.shift() => Some(AppEvent::Redo),
            'Z' => Some(AppEvent::Undo),
            'Y' => Some(AppEvent::Redo),
            ',' => Some(AppEvent::ToggleSettings),
            _ => None,
        };
    }
    match letter {
        _ if modifiers.alt() => None,
        'S' => Some(AppEvent::ToggleSketchy),
        'D' => Some(AppEvent::ToggleShadow),
        'F' => Some(AppEvent::ToggleFilled),
        PICK_WINDOW_KEY => Some(AppEvent::PickWindow(true)),
        _ => ToolKind::from_shortcut(letter).map(AppEvent::SelectTool),
    }
}

pub fn map_key_release(key: &Key, physical_key: Physical) -> Option<AppEvent> {
    let is_pick_key = shortcut_letter(key, physical_key) == Some(PICK_WINDOW_KEY);
    is_pick_key.then_some(AppEvent::PickWindow(false))
}

pub fn is_paste(key: &Key, physical_key: Physical, modifiers: Modifiers) -> bool {
    modifiers.control() && shortcut_letter(key, physical_key) == Some('V')
}

/// Whether holding the key down keeps triggering the event.
pub fn repeats_while_held(event: &AppEvent) -> bool {
    matches!(
        event,
        AppEvent::NudgeSelection { .. }
            | AppEvent::TypeText(_)
            | AppEvent::DeleteText
            | AppEvent::Undo
            | AppEvent::Redo
    )
}

fn arrow_direction(key: &Key) -> Option<(f32, f32)> {
    match key {
        Key::Named(Named::ArrowLeft) => Some((-1.0, 0.0)),
        Key::Named(Named::ArrowRight) => Some((1.0, 0.0)),
        Key::Named(Named::ArrowUp) => Some((0.0, -1.0)),
        Key::Named(Named::ArrowDown) => Some((0.0, 1.0)),
        _ => None,
    }
}

/// Uses the key position so shortcuts work on every layout, and the typed character only when the
/// position is unknown.
fn shortcut_letter(key: &Key, physical_key: Physical) -> Option<char> {
    let Physical::Code(code) = physical_key else {
        let Key::Character(typed) = key else {
            return None;
        };
        return typed.chars().next().map(|c| c.to_ascii_uppercase());
    };
    match code {
        Code::KeyA => Some('A'),
        Code::KeyB => Some('B'),
        Code::KeyC => Some('C'),
        Code::KeyD => Some('D'),
        Code::KeyF => Some('F'),
        Code::KeyL => Some('L'),
        Code::KeyN => Some('N'),
        Code::KeyO => Some('O'),
        Code::KeyP => Some('P'),
        Code::KeyR => Some('R'),
        Code::KeyS => Some('S'),
        Code::KeyT => Some('T'),
        Code::KeyV => Some('V'),
        Code::KeyW => Some('W'),
        Code::KeyY => Some('Y'),
        Code::KeyZ => Some('Z'),
        Code::Comma => Some(','),
        _ => None,
    }
}
