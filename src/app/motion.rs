use std::time::{Duration, Instant};

use iced::Animation;
use iced::animation::Easing;

use crate::annotations::ToolKind;
use crate::app::SettingsTab;

const DURATION: Duration = Duration::from_millis(200);
const KEY_FLASH: Duration = Duration::from_millis(1200);

/// How much of each part of the style bar shows, from 0 to 1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StyleParts {
    /// Also the hand-drawn and shadow toggles.
    pub colors: f32,
    pub size: f32,
    pub filled: f32,
}

impl StyleParts {
    pub const ALL: Self = Self {
        colors: 1.0,
        size: 1.0,
        filled: 1.0,
    };

    pub fn of(tool: ToolKind) -> Self {
        let share = |shows| if shows { 1.0 } else { 0.0 };
        Self {
            colors: share(tool.has_color()),
            size: share(tool.is_drawing()),
            filled: share(tool.can_fill()),
        }
    }
}

pub struct Motion {
    /// Can only be changed in the config file. Without it, everything changes at once.
    pub is_enabled: bool,
    bars: Animation<bool>,
    swapped_key: Animation<bool>,
    settings: Animation<bool>,
    tabs: [Animation<bool>; SettingsTab::ALL.len()],
    colors: Animation<bool>,
    size: Animation<bool>,
    filled: Animation<bool>,
}

impl Motion {
    pub fn new(tool: ToolKind, is_enabled: bool) -> Self {
        Self {
            is_enabled,
            bars: start(true),
            swapped_key: Animation::new(false),
            settings: start(false),
            tabs: first_tab(),
            colors: start(tool.has_color()),
            size: start(tool.is_drawing()),
            filled: start(tool.can_fill()),
        }
    }

    /// After the selection changed, which hides them.
    pub fn show_bars(&mut self) {
        self.bars = start(false);
        go(&mut self.bars, true, self.is_enabled);
    }

    pub fn flash_swapped_key(&mut self) {
        self.swapped_key = Animation::new(true)
            .duration(KEY_FLASH)
            .easing(Easing::EaseInCubic)
            .go(false, Instant::now());
    }

    pub fn show_settings(&mut self, open: bool) {
        if open && !self.settings.value() {
            self.tabs = first_tab();
        }
        go(&mut self.settings, open, self.is_enabled);
    }

    pub fn show_tab(&mut self, open: SettingsTab) {
        for (tab, shown) in SettingsTab::ALL.into_iter().zip(&mut self.tabs) {
            go(shown, tab == open, self.is_enabled);
        }
    }

    pub fn show_tool(&mut self, tool: ToolKind) {
        go(&mut self.colors, tool.has_color(), self.is_enabled);
        go(&mut self.size, tool.is_drawing(), self.is_enabled);
        go(&mut self.filled, tool.can_fill(), self.is_enabled);
    }

    pub fn is_active(&self) -> bool {
        let now = Instant::now();
        [
            &self.bars,
            &self.swapped_key,
            &self.settings,
            &self.colors,
            &self.size,
            &self.filled,
        ]
        .into_iter()
        .chain(&self.tabs)
        .any(|part| part.is_animating(now))
    }

    /// From 0 for hidden to 1 for shown.
    pub fn bars(&self) -> f32 {
        share(&self.bars, Instant::now())
    }

    /// From 1 right after the swap to 0.
    pub fn swapped_key(&self) -> f32 {
        share(&self.swapped_key, Instant::now())
    }

    pub fn are_settings_moving(&self) -> bool {
        self.settings.is_animating(Instant::now())
    }

    /// From 0 for closed to 1 for open.
    pub fn settings(&self) -> f32 {
        share(&self.settings, Instant::now())
    }

    /// From 0 for a closed tab to 1 for the open one.
    pub fn tab(&self, tab: SettingsTab) -> f32 {
        share(&self.tabs[tab as usize], Instant::now())
    }

    pub fn style_parts(&self) -> StyleParts {
        let now = Instant::now();
        StyleParts {
            colors: share(&self.colors, now),
            size: share(&self.size, now),
            filled: share(&self.filled, now),
        }
    }
}

fn start(shows: bool) -> Animation<bool> {
    Animation::new(shows)
        .duration(DURATION)
        .easing(Easing::EaseOutCubic)
}

fn go(part: &mut Animation<bool>, shows: bool, is_animated: bool) {
    if is_animated {
        part.go_mut(shows, Instant::now());
    } else {
        *part = start(shows);
    }
}

fn first_tab() -> [Animation<bool>; SettingsTab::ALL.len()] {
    SettingsTab::ALL.map(|tab| start(tab == SettingsTab::default()))
}

fn share(part: &Animation<bool>, now: Instant) -> f32 {
    part.interpolate(0.0, 1.0, now)
}
