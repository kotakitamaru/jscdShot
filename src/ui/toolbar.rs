use iced::widget::{button, column, container, mouse_area, row, text, tooltip};
use iced::{Alignment, Background, Border, Color, Element, Length, Padding, Shadow, Vector, mouse};

use crate::annotations::{COLOR_PALETTE, ToolKind};
use crate::app::{AppEvent, AppState};
use crate::ui::icons::{IconKind, icon};
use crate::ui::theme::{self, ACCENT, PANEL_BG, PANEL_BORDER, PANEL_TEXT};

pub const TOOLS_BAR_WIDTH: f32 = 554.0;
pub const TOOLS_BAR_HEIGHT: f32 = 42.0;
pub const STYLE_BAR_WIDTH: f32 = 42.0;

const TOOL_GROUPS: [&[ToolKind]; 3] = [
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
const STROKE_BUTTON_HEIGHT: f32 = 42.0;
const STYLE_BAR_PADDING: f32 = 9.0;
const STYLE_BAR_SPACING: f32 = 7.0;
const TOGGLE_SPACING: f32 = 2.0;

const DIVIDER: Color = Color::from_rgba(1.0, 1.0, 1.0, 0.16);
const ACCENT_HOVER: Color = Color::from_rgb(0.32, 0.78, 0.99);
const ON_ACCENT: Color = Color::from_rgb(0.02, 0.125, 0.18);
const ACTIVE_BG: Color = Color::from_rgb(0.247, 0.373, 0.49);
const BTN_HOVER: Color = Color::from_rgba(1.0, 1.0, 1.0, 0.09);
const ICON_DISABLED: Color = Color::from_rgba(1.0, 1.0, 1.0, 0.28);

/// `None` when the tool has no style settings to show.
pub fn style_bar_height(tool: ToolKind) -> Option<f32> {
    let stroke_only = STYLE_BAR_PADDING * 2.0 + STROKE_BUTTON_HEIGHT;
    let colors = SWATCH_SIZE * COLOR_PALETTE.len() as f32 + 1.0 + STYLE_BAR_SPACING * 2.0;
    let toggle_count = if tool.can_fill() { 3.0 } else { 2.0 };
    let toggles = BUTTON_SIZE * toggle_count + TOGGLE_SPACING * (toggle_count - 1.0);
    match tool {
        ToolKind::Select => None,
        ToolKind::Blur => Some(stroke_only),
        _ => Some(stroke_only + colors + STYLE_BAR_SPACING + toggles),
    }
}

fn panel_shadow() -> Shadow {
    Shadow {
        color: Color::from_rgba(0.0, 0.0, 0.0, 0.48),
        offset: Vector::new(0.0, 8.0),
        blur_radius: 24.0,
    }
}

fn panel_style(radius: f32) -> container::Style {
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

pub fn view_tools_bar<'a, Message: Clone + 'a>(
    state: &'a AppState,
    map_event: fn(AppEvent) -> Message,
) -> Element<'a, Message> {
    let mut bar = row![].spacing(8).align_y(Alignment::Center);

    for group in TOOL_GROUPS {
        let tools = group.iter().map(|&tool| {
            icon_button(
                IconKind::Tool(tool),
                format!("{} ({})", tool.label(), tool.shortcut()),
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

    let action = |kind, tip: &str, tone, event: Option<AppEvent>| {
        icon_button(
            kind,
            tip.to_string(),
            tone,
            tooltip::Position::Top,
            event.map(map_event),
        )
    };

    let history = row![
        action(
            IconKind::Undo,
            "Undo (Ctrl+Z)",
            ButtonTone::Normal,
            state.annotations.can_undo().then_some(AppEvent::Undo),
        ),
        action(
            IconKind::Redo,
            "Redo (Ctrl+Y)",
            ButtonTone::Normal,
            state.annotations.can_redo().then_some(AppEvent::Redo),
        ),
    ]
    .spacing(2);

    let actions = row![
        action(
            IconKind::Close,
            "Cancel (Esc)",
            ButtonTone::Normal,
            Some(AppEvent::Cancel),
        ),
        action(
            IconKind::Save,
            "Save to file (Ctrl+S)",
            ButtonTone::Normal,
            Some(AppEvent::SaveSelection),
        ),
        action(
            IconKind::Copy,
            "Copy to clipboard (Ctrl+C)",
            ButtonTone::Primary,
            Some(AppEvent::CopySelection),
        ),
    ]
    .spacing(4);

    container(bar.push(history).push(v_divider()).push(actions))
        .padding(Padding::from([5, 8]))
        .style(|_theme| panel_style(13.0))
        .into()
}

pub fn view_style_bar<'a, Message: Clone + 'a>(
    state: &'a AppState,
    map_event: fn(AppEvent) -> Message,
) -> Element<'a, Message> {
    let stroke = stroke_button(state, map_event);
    let inner = if state.active_tool == ToolKind::Blur {
        column![stroke]
    } else {
        let swatches = column(COLOR_PALETTE.into_iter().map(|rgba| {
            color_swatch(
                rgba,
                state.style.color == rgba,
                map_event(AppEvent::SetColor(rgba)),
            )
        }));
        let toggle = |kind, label: &str, key: char, on: bool, event| {
            icon_button(
                kind,
                format!("{label}: {} ({key})", if on { "On" } else { "Off" }),
                if on {
                    ButtonTone::Active
                } else {
                    ButtonTone::Normal
                },
                tooltip::Position::Left,
                Some(map_event(event)),
            )
        };
        let mut toggles = column![
            toggle(
                IconKind::Sketch,
                "Hand-drawn style",
                'S',
                state.style.sketchy,
                AppEvent::ToggleSketchy,
            ),
            toggle(
                IconKind::Shadow,
                "Shadow",
                'D',
                state.style.shadow,
                AppEvent::ToggleShadow,
            ),
        ]
        .spacing(TOGGLE_SPACING);
        if state.active_tool.can_fill() {
            toggles = toggles.push(toggle(
                IconKind::Filled,
                "Filled",
                'F',
                state.style.filled,
                AppEvent::ToggleFilled,
            ));
        }
        column![swatches, h_divider(), stroke, toggles]
    };

    let capsule = container(
        inner
            .width(Length::Fill)
            .spacing(STYLE_BAR_SPACING)
            .align_x(Alignment::Center),
    )
    .width(Length::Fixed(STYLE_BAR_WIDTH))
    .padding(Padding::from([STYLE_BAR_PADDING, 0.0]))
    .style(|_theme| panel_style(STYLE_BAR_WIDTH * 0.5));

    mouse_area(capsule)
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

fn color_swatch<'a, Message: Clone + 'a>(
    rgba: [u8; 4],
    selected: bool,
    on_press: Message,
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

    button(dot)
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
        .on_press(on_press)
        .into()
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

fn tip_box<'a, Message: 'a>(label: String) -> Element<'a, Message> {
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

fn hover_background(status: button::Status) -> Color {
    if matches!(status, button::Status::Hovered | button::Status::Pressed) {
        BTN_HOVER
    } else {
        Color::TRANSPARENT
    }
}

fn button_style(background: Color) -> button::Style {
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
