use iced::widget::scrollable::{Direction, Scrollable, Scrollbar};
use iced::widget::{
    button, column, container, mouse_area, opaque, row, scrollable, space, text, tooltip,
};
use iced::{Alignment, Background, Border, Color, Element, Length, Padding, Shadow, Vector, mouse};

use crate::annotations::{COLOR_PALETTE, ToolKind};
use crate::app::keymap::Action;
use crate::app::motion::StyleParts;
use crate::app::{AppEvent, AppState, Notice, UpdateStatus};
use crate::geometry::Rect;
use crate::ui::icons::{IconKind, icon};
use crate::ui::theme::{self, ACCENT, PANEL_BG, PANEL_BORDER, PANEL_TEXT};

pub const TOOLS_BAR_WIDTH: f32 = 590.0;
pub const TOOLS_BAR_HEIGHT: f32 = 42.0;
pub const STYLE_BAR_WIDTH: f32 = 42.0;

pub(super) const TOOL_GROUPS: [&[ToolKind]; 3] = [
    &[ToolKind::Select],
    &[
        ToolKind::Freehand,
        ToolKind::Arrow,
        ToolKind::Line,
        ToolKind::Rect,
        ToolKind::Ellipse,
    ],
    &[ToolKind::Text, ToolKind::Number, ToolKind::Blur],
];

const BUTTON_SIZE: f32 = 32.0;
const SWATCH_SIZE: f32 = 26.0;
const SWATCHES_HEIGHT: f32 = SWATCH_SIZE * COLOR_PALETTE.len() as f32;
const STROKE_BUTTON_HEIGHT: f32 = 42.0;
pub(super) const STYLE_BAR_PADDING: f32 = 9.0;
const STYLE_BAR_SPACING: f32 = 7.0;
const TOGGLE_SPACING: f32 = 2.0;

pub(super) const DIVIDER: Color = Color::from_rgba(1.0, 1.0, 1.0, 0.16);
pub(super) const ACCENT_HOVER: Color = Color::from_rgb(0.32, 0.78, 0.99);
pub(super) const ON_ACCENT: Color = Color::from_rgb(0.02, 0.125, 0.18);
pub(super) const ACTIVE_BG: Color = Color::from_rgb(0.247, 0.373, 0.49);
const BTN_HOVER: Color = Color::from_rgba(1.0, 1.0, 1.0, 0.09);
const ICON_DISABLED: Color = Color::from_rgba(1.0, 1.0, 1.0, 0.28);

const DIVIDER_HEIGHT: f32 = 1.0 + STYLE_BAR_SPACING * 2.0;
const COLORS_HEIGHT: f32 = SWATCHES_HEIGHT + DIVIDER_HEIGHT;
const TOGGLES_HEIGHT: f32 = STYLE_BAR_SPACING + BUTTON_SIZE * 2.0 + TOGGLE_SPACING;
const FILLED_HEIGHT: f32 = TOGGLE_SPACING + BUTTON_SIZE;

/// The settings pane shows the style bar with everything in it, whatever the tool.
pub const FULL_STYLE_BAR_HEIGHT: f32 = style_bar_height(StyleParts::ALL);

pub const fn style_bar_height(parts: StyleParts) -> f32 {
    STYLE_BAR_PADDING * 2.0
        + BUTTON_SIZE
        + (COLORS_HEIGHT + TOGGLES_HEIGHT) * parts.colors
        + (STROKE_BUTTON_HEIGHT + DIVIDER_HEIGHT) * parts.size
        + FILLED_HEIGHT * parts.filled
}

fn panel_shadow() -> Shadow {
    Shadow {
        color: Color::from_rgba(0.0, 0.0, 0.0, 0.48),
        offset: Vector::new(0.0, 8.0),
        blur_radius: 24.0,
    }
}

pub(super) fn panel_style(radius: f32) -> container::Style {
    container::Style {
        background: Some(Background::Color(PANEL_BG)),
        border: Border {
            color: PANEL_BORDER,
            width: 1.0,
            radius: radius.into(),
        },
        shadow: panel_shadow(),
        ..Default::default()
    }
}

#[derive(Clone, Copy)]
enum ButtonTone {
    Normal,
    Active,
    Primary,
}

/// `area` is smaller than the bar while it appears.
pub fn view_tools_bar<'a, Message: Clone + 'a>(
    state: &'a AppState,
    area: Rect,
    from_bottom: bool,
    map_event: fn(AppEvent) -> Message,
) -> Element<'a, Message> {
    let tip = |label: &str, action| format!("{label} ({})", state.keymap.shortcut(action));
    let mut bar = row![].spacing(8).align_y(Alignment::Center);

    for group in TOOL_GROUPS {
        let tools = group.iter().map(|&tool| {
            icon_button(
                IconKind::Tool(tool),
                tip(tool.label(), Action::Tool(tool)),
                if state.active_tool == tool {
                    ButtonTone::Active
                } else {
                    ButtonTone::Normal
                },
                tooltip::Position::Top,
                Some(map_event(AppEvent::SelectTool(tool))),
            )
        });
        bar = bar.push(row(tools).spacing(2)).push(v_divider());
    }

    let action = |kind, tip, tone, event: Option<AppEvent>| {
        icon_button(
            kind,
            tip,
            tone,
            tooltip::Position::Top,
            event.map(map_event),
        )
    };

    let history = row![
        action(
            IconKind::Undo,
            tip("Undo", Action::Undo),
            ButtonTone::Normal,
            state.annotations.can_undo().then_some(AppEvent::Undo),
        ),
        action(
            IconKind::Redo,
            tip("Redo", Action::Redo),
            ButtonTone::Normal,
            state.annotations.can_redo().then_some(AppEvent::Redo),
        ),
    ]
    .spacing(2);

    let actions = row![
        action(
            IconKind::Close,
            "Cancel (Esc)".to_string(),
            ButtonTone::Normal,
            Some(AppEvent::Cancel),
        ),
        action(
            IconKind::CopyText,
            if state.has_language() {
                tip("Copy text", Action::CopyText)
            } else {
                Notice::NoLanguages.text().to_string()
            },
            ButtonTone::Normal,
            state.has_language().then_some(AppEvent::CopyText),
        ),
        action(
            IconKind::Save,
            tip("Save to file", Action::Save),
            ButtonTone::Normal,
            Some(AppEvent::SaveSelection),
        ),
        action(
            IconKind::Copy,
            tip("Copy to clipboard", Action::Copy),
            ButtonTone::Primary,
            Some(AppEvent::CopySelection),
        ),
    ]
    .spacing(4);

    let content = container(bar.push(history).push(v_divider()).push(actions))
        .width(Length::Fixed(TOOLS_BAR_WIDTH))
        .height(Length::Fixed(TOOLS_BAR_HEIGHT))
        .padding(Padding::from([5, 8]));
    let content = window(content);
    let content = if from_bottom {
        content.anchor_bottom()
    } else {
        content
    };
    let bar = container(content)
        .width(Length::Fixed(area.width))
        .height(Length::Fixed(area.height))
        .style(|_theme| panel_style(13.0));
    opaque(bar)
}

pub fn view_style_bar<'a, Message: Clone + 'a>(
    state: &'a AppState,
    parts: StyleParts,
    area: Rect,
    from_right: bool,
    map_event: fn(AppEvent) -> Message,
) -> Element<'a, Message> {
    let content = window(style_buttons(state, parts, map_event));
    let content = if from_right {
        content.anchor_right()
    } else {
        content
    };
    let bar = container(content)
        .width(Length::Fixed(area.width))
        .height(Length::Fixed(area.height))
        .style(|_theme| panel_style(STYLE_BAR_WIDTH * 0.5));
    opaque(bar)
}

/// The content of the style bar, which stays in place when the settings open around it.
pub(super) fn style_buttons<'a, Message: Clone + 'a>(
    state: &'a AppState,
    parts: StyleParts,
    map_event: fn(AppEvent) -> Message,
) -> Element<'a, Message> {
    let swatches = state.palette.colors().into_iter().enumerate();
    let swatches = column(swatches.map(|(idx, rgba)| {
        color_swatch(
            rgba,
            state.palette.selected() == Some(idx),
            map_event(AppEvent::SelectColor(idx)),
            map_event(AppEvent::EditColor(idx)),
        )
    }));
    let toggle = |kind, action, on| style_toggle(state, kind, action, on, map_event);
    let style = &state.style;
    let toggles = column![
        toggle(IconKind::Sketch, Action::HandDrawn, style.sketchy),
        toggle(IconKind::Shadow, Action::Shadow, style.shadow),
    ]
    .spacing(TOGGLE_SPACING);
    let filled = toggle(IconKind::Filled, Action::Filled, style.filled);

    let has_update = matches!(state.update_status, UpdateStatus::Available(_));
    let gear = icon_button(
        IconKind::Gear {
            badge: has_update && !state.settings_open,
        },
        format!("Settings ({})", state.keymap.shortcut(Action::Settings)),
        if state.settings_open {
            ButtonTone::Active
        } else {
            ButtonTone::Normal
        },
        tooltip::Position::Left,
        Some(map_event(AppEvent::ToggleSettings)),
    );

    let buttons = column![]
        .push(part(
            column![swatches, space().height(STYLE_BAR_SPACING), h_divider()]
                .align_x(Alignment::Center),
            COLORS_HEIGHT,
            parts.colors,
        ))
        .push(part(
            stroke_button(state, map_event),
            STROKE_BUTTON_HEIGHT,
            parts.size,
        ))
        .push(part(
            column![space().height(STYLE_BAR_SPACING), toggles],
            TOGGLES_HEIGHT,
            parts.colors,
        ))
        .push(part(
            column![space().height(TOGGLE_SPACING), filled],
            FILLED_HEIGHT,
            parts.filled,
        ))
        .push(part(
            column![space().height(STYLE_BAR_SPACING), h_divider()],
            DIVIDER_HEIGHT,
            parts.size,
        ))
        .push(gear)
        .width(Length::Fill)
        .align_x(Alignment::Center);
    let content = container(buttons)
        .width(Length::Fixed(STYLE_BAR_WIDTH))
        .padding(Padding::from([STYLE_BAR_PADDING, 0.0]));
    mouse_area(content)
        .on_scroll(move |delta| {
            let dy = match delta {
                mouse::ScrollDelta::Lines { y, .. } => y,
                mouse::ScrollDelta::Pixels { y, .. } => y / 24.0,
            };
            let step = if dy >= 0.0 { 1.0 } else { -1.0 };
            map_event(AppEvent::AdjustStrokeWidth(step))
        })
        .into()
}

/// Cuts off the part of the style bar that does not show yet.
fn part<'a, Message: 'a>(
    content: impl Into<Element<'a, Message>>,
    height: f32,
    share: f32,
) -> Option<Element<'a, Message>> {
    let content = container(content)
        .center_x(Length::Fixed(STYLE_BAR_WIDTH))
        .height(Length::Fixed(height));
    if share <= 0.0 {
        None
    } else if share < 1.0 {
        Some(window(content).height(Length::Fixed(height * share)).into())
    } else {
        Some(content.into())
    }
}

/// Unlike a container, this does not squeeze content that is larger than itself.
pub(super) fn window<'a, Message: 'a>(
    content: impl Into<Element<'a, Message>>,
) -> Scrollable<'a, Message> {
    let hidden = Scrollbar::hidden();
    scrollable(content).direction(Direction::Both {
        vertical: hidden,
        horizontal: hidden,
    })
}

fn style_toggle<'a, Message: Clone + 'a>(
    state: &'a AppState,
    kind: IconKind,
    action: Action,
    on: bool,
    map_event: fn(AppEvent) -> Message,
) -> Element<'a, Message> {
    let tone = if on {
        ButtonTone::Active
    } else {
        ButtonTone::Normal
    };
    let tip = format!(
        "{}: {} ({})",
        action.label(),
        if on { "On" } else { "Off" },
        state.keymap.shortcut(action)
    );
    let event = Some(map_event(action.event()));
    icon_button(kind, tip, tone, tooltip::Position::Left, event)
}

fn color_swatch<'a, Message: Clone + 'a>(
    rgba: [u8; 4],
    selected: bool,
    on_press: Message,
    on_right_press: Message,
) -> Element<'a, Message> {
    let fill = theme::from_rgba(rgba);
    let dot = container(text(""))
        .width(Length::Fill)
        .height(Length::Fill)
        .style(move |_theme| container::Style {
            background: Some(Background::Color(fill)),
            border: Border {
                color: Color::from_rgba(1.0, 1.0, 1.0, 0.35),
                width: 1.0,
                radius: (SWATCH_SIZE * 0.5).into(),
            },
            ..Default::default()
        });

    let swatch = button(dot)
        .padding(4)
        .width(Length::Fixed(SWATCH_SIZE))
        .height(Length::Fixed(SWATCH_SIZE))
        .style(move |_theme, status| {
            let (ring, width) = if selected {
                (Color::WHITE, 2.0)
            } else if matches!(status, button::Status::Hovered) {
                (Color::from_rgba(1.0, 1.0, 1.0, 0.5), 1.5)
            } else {
                (Color::TRANSPARENT, 0.0)
            };
            button::Style {
                border: Border {
                    color: ring,
                    width,
                    radius: (SWATCH_SIZE * 0.5).into(),
                },
                ..Default::default()
            }
        })
        .on_press(on_press);
    mouse_area(swatch).on_right_press(on_right_press).into()
}

fn stroke_button<'a, Message: Clone + 'a>(
    state: &'a AppState,
    map_event: fn(AppEvent) -> Message,
) -> Element<'a, Message> {
    let width = state.style.stroke_width;
    let dot_radius = (width * 0.42 + 1.8).clamp(2.4, 7.6);
    let label = match state.active_tool {
        ToolKind::Blur => "Blur strength",
        ToolKind::Text => "Text size",
        ToolKind::Number => "Number size",
        _ => "Stroke",
    };

    let btn = button(
        column![
            icon(IconKind::Dot(dot_radius), PANEL_TEXT),
            text(format!("{width:.0}")).size(12).color(PANEL_TEXT),
        ]
        .width(Length::Fill)
        .align_x(Alignment::Center),
    )
    .padding(Padding::from([3, 0]))
    .width(Length::Fixed(BUTTON_SIZE))
    .height(Length::Fixed(STROKE_BUTTON_HEIGHT))
    .style(|_theme, status| button_style(hover_background(status)))
    .on_press(map_event(AppEvent::CycleStrokeWidth));

    tooltip(
        btn,
        tip_box(format!("{label}: {width:.0}px (click or scroll)")),
        tooltip::Position::Left,
    )
    .gap(8.0)
    .into()
}

fn v_divider<'a, Message: 'a>() -> Element<'a, Message> {
    container(text(""))
        .width(Length::Fixed(1.0))
        .height(Length::Fixed(20.0))
        .style(|_theme| container::Style {
            background: Some(Background::Color(DIVIDER)),
            ..Default::default()
        })
        .into()
}

fn h_divider<'a, Message: 'a>() -> Element<'a, Message> {
    container(text(""))
        .width(Length::Fixed(20.0))
        .height(Length::Fixed(1.0))
        .style(|_theme| container::Style {
            background: Some(Background::Color(DIVIDER)),
            ..Default::default()
        })
        .into()
}

pub(super) fn tip_box<'a, Message: 'a>(label: String) -> Element<'a, Message> {
    container(text(label).size(11).color(Color::WHITE))
        .padding(Padding::from([4, 8]))
        .style(|_theme| container::Style {
            background: Some(Background::Color(PANEL_BG)),
            border: Border {
                color: PANEL_BORDER,
                width: 1.0,
                radius: 6.0.into(),
            },
            ..Default::default()
        })
        .into()
}

pub(super) fn with_tip<'a, Message: 'a>(
    content: impl Into<Element<'a, Message>>,
    tip: &str,
) -> Element<'a, Message> {
    tooltip(content, tip_box(tip.to_string()), tooltip::Position::Top)
        .gap(8.0)
        .into()
}

pub(super) fn hover_background(status: button::Status) -> Color {
    if matches!(status, button::Status::Hovered | button::Status::Pressed) {
        BTN_HOVER
    } else {
        Color::TRANSPARENT
    }
}

pub(super) fn button_style(background: Color) -> button::Style {
    button::Style {
        background: Some(Background::Color(background)),
        border: Border {
            radius: 9.0.into(),
            ..Default::default()
        },
        ..Default::default()
    }
}

fn icon_button<'a, Message: Clone + 'a>(
    kind: IconKind,
    tip: String,
    tone: ButtonTone,
    tip_position: tooltip::Position,
    on_press: Option<Message>,
) -> Element<'a, Message> {
    let color = match tone {
        _ if on_press.is_none() => ICON_DISABLED,
        ButtonTone::Normal => PANEL_TEXT,
        ButtonTone::Active => Color::WHITE,
        ButtonTone::Primary => ON_ACCENT,
    };

    let btn = button(icon(kind, color))
        .padding(6)
        .style(move |_theme, status| {
            button_style(match (tone, status) {
                (ButtonTone::Active, _) => ACTIVE_BG,
                (ButtonTone::Primary, button::Status::Hovered | button::Status::Pressed) => {
                    ACCENT_HOVER
                }
                (ButtonTone::Primary, _) => ACCENT,
                (ButtonTone::Normal, status) => hover_background(status),
            })
        })
        .on_press_maybe(on_press);

    tooltip(btn, tip_box(tip), tip_position).gap(8.0).into()
}
