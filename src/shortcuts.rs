use iced::keyboard::key::{Code, Named, Physical};
use iced::keyboard::{Key, Modifiers};
use iced::mouse;

use crate::annotations::ToolKind;
use crate::app::AppEvent;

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
    if matches!(key.as_ref(), Key::Named(Named::Escape))
        || matches!(physical_key, Physical::Code(Code::Escape))
    {
        return Some(AppEvent::Cancel);
    }

    if let Physical::Code(code) = physical_key {
        if modifiers.control() {
            return match code {
                Code::KeyC => Some(AppEvent::CopySelection),
                Code::KeyS => Some(AppEvent::SaveSelection),
                Code::KeyZ if modifiers.shift() => Some(AppEvent::Redo),
                Code::KeyZ => Some(AppEvent::Undo),
                Code::KeyY => Some(AppEvent::Redo),
                _ => None,
            };
        }
        if !modifiers.alt() {
            return match code {
                Code::KeyV => Some(AppEvent::SelectTool(ToolKind::Select)),
                Code::KeyP => Some(AppEvent::SelectTool(ToolKind::Freehand)),
                Code::KeyA => Some(AppEvent::SelectTool(ToolKind::Arrow)),
                Code::KeyL => Some(AppEvent::SelectTool(ToolKind::Line)),
                Code::KeyR => Some(AppEvent::SelectTool(ToolKind::Rect)),
                Code::KeyO => Some(AppEvent::SelectTool(ToolKind::Ellipse)),
                Code::KeyB => Some(AppEvent::SelectTool(ToolKind::Blur)),
                Code::KeyT => Some(AppEvent::SelectTool(ToolKind::Text)),
                Code::KeyN => Some(AppEvent::SelectTool(ToolKind::Number)),
                Code::KeyS => Some(AppEvent::ToggleSketchy),
                _ => None,
            };
        }
        return None;
    }

    match key.as_ref() {
        Key::Character(c) if modifiers.control() => {
            if c.eq_ignore_ascii_case("c") {
                Some(AppEvent::CopySelection)
            } else if c.eq_ignore_ascii_case("s") {
                Some(AppEvent::SaveSelection)
            } else if c.eq_ignore_ascii_case("z") {
                if modifiers.shift() {
                    Some(AppEvent::Redo)
                } else {
                    Some(AppEvent::Undo)
                }
            } else if c.eq_ignore_ascii_case("y") {
                Some(AppEvent::Redo)
            } else {
                None
            }
        }
        Key::Character(c) if !modifiers.control() && !modifiers.alt() => {
            match c.to_ascii_lowercase().as_str() {
                "v" => Some(AppEvent::SelectTool(ToolKind::Select)),
                "p" => Some(AppEvent::SelectTool(ToolKind::Freehand)),
                "a" => Some(AppEvent::SelectTool(ToolKind::Arrow)),
                "l" => Some(AppEvent::SelectTool(ToolKind::Line)),
                "r" => Some(AppEvent::SelectTool(ToolKind::Rect)),
                "o" => Some(AppEvent::SelectTool(ToolKind::Ellipse)),
                "b" => Some(AppEvent::SelectTool(ToolKind::Blur)),
                "t" => Some(AppEvent::SelectTool(ToolKind::Text)),
                "n" => Some(AppEvent::SelectTool(ToolKind::Number)),
                "s" => Some(AppEvent::ToggleSketchy),
                _ => None,
            }
        }
        _ => None,
    }
}
