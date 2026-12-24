use std::fmt;

use iced::keyboard::key::{Code, Physical};
use iced::keyboard::{Key, Modifiers};

use crate::annotations::ToolKind;
use crate::app::AppEvent;

const KEYS: [(Code, char); 47] = [
    (Code::KeyA, 'A'),
    (Code::KeyB, 'B'),
    (Code::KeyC, 'C'),
    (Code::KeyD, 'D'),
    (Code::KeyE, 'E'),
    (Code::KeyF, 'F'),
    (Code::KeyG, 'G'),
    (Code::KeyH, 'H'),
    (Code::KeyI, 'I'),
    (Code::KeyJ, 'J'),
    (Code::KeyK, 'K'),
    (Code::KeyL, 'L'),
    (Code::KeyM, 'M'),
    (Code::KeyN, 'N'),
    (Code::KeyO, 'O'),
    (Code::KeyP, 'P'),
    (Code::KeyQ, 'Q'),
    (Code::KeyR, 'R'),
    (Code::KeyS, 'S'),
    (Code::KeyT, 'T'),
    (Code::KeyU, 'U'),
    (Code::KeyV, 'V'),
    (Code::KeyW, 'W'),
    (Code::KeyX, 'X'),
    (Code::KeyY, 'Y'),
    (Code::KeyZ, 'Z'),
    (Code::Digit0, '0'),
    (Code::Digit1, '1'),
    (Code::Digit2, '2'),
    (Code::Digit3, '3'),
    (Code::Digit4, '4'),
    (Code::Digit5, '5'),
    (Code::Digit6, '6'),
    (Code::Digit7, '7'),
    (Code::Digit8, '8'),
    (Code::Digit9, '9'),
    (Code::Backquote, '`'),
    (Code::Minus, '-'),
    (Code::Equal, '='),
    (Code::BracketLeft, '['),
    (Code::BracketRight, ']'),
    (Code::Backslash, '\\'),
    (Code::Semicolon, ';'),
    (Code::Quote, '\''),
    (Code::Comma, ','),
    (Code::Period, '.'),
    (Code::Slash, '/'),
];

/// Everything whose key can be changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Tool(ToolKind),
    HandDrawn,
    Shadow,
    Filled,
    Settings,
    PickWindow,
    Copy,
    Save,
    CopyText,
    Undo,
    Redo,
}

impl Action {
    pub const ALL: [Action; 19] = [
        Action::Tool(ToolKind::Select),
        Action::Tool(ToolKind::Freehand),
        Action::Tool(ToolKind::Arrow),
        Action::Tool(ToolKind::Line),
        Action::Tool(ToolKind::Rect),
        Action::Tool(ToolKind::Ellipse),
        Action::Tool(ToolKind::Text),
        Action::Tool(ToolKind::Number),
        Action::Tool(ToolKind::Blur),
        Action::HandDrawn,
        Action::Shadow,
        Action::Filled,
        Action::Settings,
        Action::PickWindow,
        Action::Copy,
        Action::Save,
        Action::CopyText,
        Action::Undo,
        Action::Redo,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Action::Tool(tool) => tool.label(),
            Action::HandDrawn => "Hand-drawn style",
            Action::Shadow => "Shadow",
            Action::Filled => "Filled",
            Action::Settings => "Settings",
            Action::PickWindow => "Window (hold)",
            Action::Copy => "Copy",
            Action::Save => "Save",
            Action::CopyText => "Copy text",
            Action::Undo => "Undo",
            Action::Redo => "Redo",
        }
    }

    /// The name in the config file.
    pub fn id(self) -> String {
        match self {
            Action::HandDrawn => "hand_drawn".to_string(),
            Action::PickWindow => "window".to_string(),
            Action::CopyText => "copy_text".to_string(),
            _ => self.label().to_ascii_lowercase(),
        }
    }

    pub const fn default_shortcut(self) -> Shortcut {
        match self {
            Action::Tool(tool) => Shortcut::plain(tool.default_key()),
            Action::HandDrawn => Shortcut::plain('S'),
            Action::Shadow => Shortcut::plain('D'),
            Action::Filled => Shortcut::plain('F'),
            Action::PickWindow => Shortcut::plain('W'),
            Action::Settings => Shortcut::ctrl(','),
            Action::Copy => Shortcut::ctrl('C'),
            Action::Save => Shortcut::ctrl('S'),
            Action::CopyText => Shortcut::ctrl('T'),
            Action::Undo => Shortcut::ctrl('Z'),
            Action::Redo => Shortcut::ctrl('Y'),
        }
    }

    pub fn event(self) -> AppEvent {
        match self {
            Action::Tool(tool) => AppEvent::SelectTool(tool),
            Action::HandDrawn => AppEvent::ToggleSketchy,
            Action::Shadow => AppEvent::ToggleShadow,
            Action::Filled => AppEvent::ToggleFilled,
            Action::Settings => AppEvent::ToggleSettings,
            Action::PickWindow => AppEvent::PickWindow(true),
            Action::Copy => AppEvent::CopySelection,
            Action::Save => AppEvent::SaveSelection,
            Action::CopyText => AppEvent::CopyText,
            Action::Undo => AppEvent::Undo,
            Action::Redo => AppEvent::Redo,
        }
    }
}

/// `Shift` is not part of a shortcut, because it changes what drawing tools do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shortcut {
    pub ctrl: bool,
    pub key: char,
}

impl Shortcut {
    pub const fn plain(key: char) -> Self {
        Self { ctrl: false, key }
    }

    pub const fn ctrl(key: char) -> Self {
        Self { ctrl: true, key }
    }

    /// Uses the key position so shortcuts work on every layout, and the typed character only when
    /// the position is unknown. `None` for keys that cannot be in a shortcut.
    pub fn from_press(key: &Key, physical_key: Physical, modifiers: Modifiers) -> Option<Self> {
        let known = match (physical_key, key) {
            (Physical::Code(code), _) => KEYS.iter().find(|(known, _)| *known == code),
            (_, Key::Character(typed)) => {
                let typed = typed.chars().next()?.to_ascii_uppercase();
                KEYS.iter().find(|(_, known)| *known == typed)
            }
            _ => None,
        };
        let ctrl = modifiers.control();
        known
            .filter(|_| !modifiers.alt())
            .map(|&(_, key)| Self { ctrl, key })
    }

    pub fn parse(text: &str) -> Option<Self> {
        let text = text.trim().to_ascii_uppercase();
        let (ctrl, key) = match text.strip_prefix("CTRL+") {
            Some(key) => (true, key),
            None => (false, text.as_str()),
        };
        let (_, key) = KEYS.iter().find(|(_, known)| key == known.to_string())?;
        Some(Self { ctrl, key: *key })
    }
}

impl fmt::Display for Shortcut {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}{}", if self.ctrl { "Ctrl+" } else { "" }, self.key)
    }
}

/// The shortcut of every action, in the order of `Action::ALL`. No two are the same.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Keymap([Shortcut; Action::ALL.len()]);

impl Default for Keymap {
    fn default() -> Self {
        Self(Action::ALL.map(Action::default_shortcut))
    }
}

impl Keymap {
    pub fn shortcut(&self, action: Action) -> Shortcut {
        self.iter()
            .find(|(known, _)| *known == action)
            .map_or(action.default_shortcut(), |(_, shortcut)| shortcut)
    }

    pub fn action(&self, shortcut: Shortcut) -> Option<Action> {
        self.iter()
            .find(|(_, known)| *known == shortcut)
            .map(|(action, _)| action)
    }

    pub fn is_changed(&self, action: Action) -> bool {
        self.shortcut(action) != action.default_shortcut()
    }

    pub fn changed(&self) -> impl Iterator<Item = (Action, Shortcut)> {
        self.iter()
            .filter(|(action, shortcut)| *shortcut != action.default_shortcut())
    }

    /// An action that already has this shortcut gets the old one of `action`, and is returned.
    pub fn assign(&mut self, action: Action, shortcut: Shortcut) -> Option<Action> {
        let old = self.shortcut(action);
        let mut swapped = None;
        for (known, current) in Action::ALL.into_iter().zip(&mut self.0) {
            if known == action {
                *current = shortcut;
            } else if *current == shortcut {
                *current = old;
                swapped = Some(known);
            }
        }
        swapped
    }

    fn iter(&self) -> impl Iterator<Item = (Action, Shortcut)> {
        Action::ALL.into_iter().zip(self.0)
    }
}
