use std::time::{Duration, Instant};

use iced::Animation;
use iced::animation::Easing;

use crate::annotations::ToolKind;

const DURATION: Duration = Duration::from_millis(200);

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

/// Animations of the settings and of the style bar, which changes with the tool.
pub struct Motion {
    settings: Animation<bool>,
    colors: Animation<bool>,
    size: Animation<bool>,
    filled: Animation<bool>,
}

impl Motion {
    pub fn new(tool: ToolKind) -> Self {
        let start = |shows| {
            Animation::new(shows)
                .duration(DURATION)
                .easing(Easing::EaseOutCubic)
        };
        Self {
            settings: start(false),
            colors: start(tool.has_color()),
            size: start(tool.is_drawing()),
            filled: start(tool.can_fill()),
        }
    }

    pub fn show_settings(&mut self, open: bool) {
        self.settings.go_mut(open, Instant::now());
    }

    pub fn show_tool(&mut self, tool: ToolKind) {
        let now = Instant::now();
        self.colors.go_mut(tool.has_color(), now);
        self.size.go_mut(tool.is_drawing(), now);
        self.filled.go_mut(tool.can_fill(), now);
    }

    pub fn is_active(&self) -> bool {
        let now = Instant::now();
        [&self.settings, &self.colors, &self.size, &self.filled]
            .iter()
            .any(|part| part.is_animating(now))
    }

    pub fn are_settings_moving(&self) -> bool {
        self.settings.is_animating(Instant::now())
    }

    /// From 0 for closed to 1 for open.
    pub fn settings(&self) -> f32 {
        share(&self.settings, Instant::now())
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

fn share(part: &Animation<bool>, now: Instant) -> f32 {
    part.interpolate(0.0, 1.0, now)
}
