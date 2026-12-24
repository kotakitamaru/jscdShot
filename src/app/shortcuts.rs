use iced::keyboard::key::{Code, Named, Physical};
use iced::keyboard::{Key, Modifiers};
use iced::mouse;

use crate::app::AppEvent;
use crate::app::keymap::{Action, Keymap, Shortcut};

const NUDGE: f32 = 1.0;
const LARGE_NUDGE: f32 = 10.0;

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
    keymap: &Keymap,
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
        return map_key_shortcut(keymap, key, physical_key, modifiers);
    }
    let typed: String = text?.chars().filter(|c| !c.is_control()).collect();
    (!typed.is_empty()).then_some(AppEvent::TypeText(typed))
}

pub fn map_key_shortcut(
    keymap: &Keymap,
    key: &Key,
    physical_key: Physical,
    modifiers: Modifiers,
) -> Option<AppEvent> {
    if is_escape(key, physical_key) {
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

    let shortcut = Shortcut::from_press(key, physical_key, modifiers)?;
    match keymap.action(shortcut)? {
        Action::Undo if modifiers.shift() => Some(AppEvent::Redo),
        action => Some(action.event()),
    }
}

/// While the settings wait for a new shortcut. Other keys, such as `Ctrl` itself, are ignored.
pub fn map_new_shortcut(
    key: &Key,
    physical_key: Physical,
    modifiers: Modifiers,
) -> Option<AppEvent> {
    if is_escape(key, physical_key) {
        return Some(AppEvent::Dismiss);
    }
    Shortcut::from_press(key, physical_key, modifiers).map(AppEvent::Rebind)
}

/// The keys that text editors do not handle themselves, or handle differently.
pub fn map_text_panel_key(
    key: &Key,
    physical_key: Physical,
    modifiers: Modifiers,
) -> Option<AppEvent> {
    if is_escape(key, physical_key) {
        return Some(AppEvent::Dismiss);
    }
    let shortcut = Shortcut::from_press(key, physical_key, modifiers)?;
    if shortcut == Shortcut::ctrl('C') {
        Some(AppEvent::CopyReadText { selected: true })
    } else if shortcut == Shortcut::ctrl('X') {
        Some(AppEvent::CutReadText)
    } else {
        None
    }
}

pub fn map_key_release(keymap: &Keymap, key: &Key, physical_key: Physical) -> Option<AppEvent> {
    let released = Shortcut::from_press(key, physical_key, Modifiers::empty())?;
    let is_pick_key = released.key == keymap.shortcut(Action::PickWindow).key;
    is_pick_key.then_some(AppEvent::PickWindow(false))
}

pub fn is_paste(key: &Key, physical_key: Physical, modifiers: Modifiers) -> bool {
    Shortcut::from_press(key, physical_key, modifiers) == Some(Shortcut::ctrl('V'))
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

pub fn is_escape(key: &Key, physical_key: Physical) -> bool {
    matches!(key, Key::Named(Named::Escape)) || matches!(physical_key, Physical::Code(Code::Escape))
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
