use iced::widget::{button, column, container, mouse_area, row, text, tooltip};
use iced::{Alignment, Background, Border, Color, Element, Length, Padding, Shadow, Vector, mouse};

use crate::annotations::{COLOR_PALETTE, ToolKind};
use crate::app::{AppEvent, AppState};
use crate::ui::icons::{IconKind, icon};

pub const TOOLS_BAR_WIDTH: f32 = 613.0;
pub const TOOLS_BAR_HEIGHT: f32 = 46.0;
pub const STYLE_BAR_WIDTH: f32 = 40.0;
pub const STYLE_BAR_HEIGHT: f32 = 296.0;

const PANEL_BG: Color = Color::from_rgba(0.13, 0.145, 0.175, 0.89);
const PANEL_BORDER: Color = Color::from_rgba(1.0, 1.0, 1.0, 0.16);
const DIVIDER: Color = Color::from_rgba(1.0, 1.0, 1.0, 0.13);
const ACCENT: Color = Color::from_rgb(0.22, 0.71, 0.96);
const ACTIVE_TOOL_BG: Color = Color::from_rgba(0.36, 0.48, 0.62, 0.48);
const ACTIVE_TOOL_BORDER: Color = Color::from_rgba(0.55, 0.74, 0.92, 0.38);
const BTN_HOVER: Color = Color::from_rgba(1.0, 1.0, 1.0, 0.09);
const ICON_IDLE: Color = Color::from_rgba(0.92, 0.94, 0.97, 0.90);
const ICON_SUBTLE: Color = Color::from_rgba(0.86, 0.89, 0.94, 0.72);
const ICON_DISABLED: Color = Color::from_rgba(1.0, 1.0, 1.0, 0.24);

fn panel_shadow() -> Shadow {
    Shadow {
        color: Color::from_rgba(0.0, 0.0, 0.0, 0.48),
        offset: Vector::new(0.0, 8.0),
        blur_radius: 24.0,
    }
}

#[derive(Clone, Copy)]
enum ButtonTone {
    Normal,
    Subtle,
    ActiveTool,
    PrimaryAction,
    Disabled,
}

pub fn view_tools_bar<'a, Message: Clone + 'a>(
    state: &'a AppState,
    map_event: fn(AppEvent) -> Message,
) -> Element<'a, Message> {
    let mut tools_row = row![].spacing(4).align_y(Alignment::Center);
    for tool in ToolKind::ALL {
        let tone = if state.active_tool == tool {
            ButtonTone::ActiveTool
        } else {
            ButtonTone::Normal
        };
        let tip = format!("{} ({})", tool.label(), tool.shortcut());
        tools_row = tools_row.push(icon_button(
            IconKind::Tool(tool),
            tip,
            tone,
            Some(map_event(AppEvent::SelectTool(tool))),
        ));
    }

    let can_undo = state.annotations.can_undo();
    let can_redo = state.annotations.can_redo();
    let history_row = row![
        icon_button(
            IconKind::Undo,
            "Undo (Ctrl+Z)".to_string(),
            if can_undo {
                ButtonTone::Subtle
            } else {
                ButtonTone::Disabled
            },
            can_undo.then(|| map_event(AppEvent::Undo)),
        ),
        icon_button(
            IconKind::Redo,
            "Redo (Ctrl+Y)".to_string(),
            if can_redo {
                ButtonTone::Subtle
            } else {
                ButtonTone::Disabled
            },
            can_redo.then(|| map_event(AppEvent::Redo)),
        ),
    ]
    .spacing(3)
    .align_y(Alignment::Center);

    let actions_row = row![
        icon_button(
            IconKind::Copy,
            "Copy to clipboard (Ctrl+C)".to_string(),
            ButtonTone::PrimaryAction,
            Some(map_event(AppEvent::CopySelection)),
        ),
        icon_button(
            IconKind::Save,
            "Save to file (Ctrl+S)".to_string(),
            ButtonTone::Normal,
            Some(map_event(AppEvent::SaveSelection)),
        ),
        icon_button(
            IconKind::Close,
            "Cancel (Esc)".to_string(),
            ButtonTone::Subtle,
            Some(map_event(AppEvent::Cancel)),
        ),
    ]
    .spacing(5)
    .align_y(Alignment::Center);

    let sketch_btn = icon_button(
        IconKind::Sketch,
        if state.style.sketchy {
            "Hand-drawn style: On (S)".to_string()
        } else {
            "Hand-drawn style: Off (S)".to_string()
        },
        if state.style.sketchy {
            ButtonTone::ActiveTool
        } else {
            ButtonTone::Normal
        },
        Some(map_event(AppEvent::ToggleSketchy)),
    );

    let bar = row![
        tools_row,
        v_divider(),
        sketch_btn,
        v_divider(),
        history_row,
        v_divider(),
        actions_row,
    ]
    .spacing(9)
    .align_y(Alignment::Center);

    container(bar)
        .padding(Padding::from([6, 10]))
        .style(|_theme| container::Style {
            background: Some(Background::Color(PANEL_BG)),
            border: Border {
                color: PANEL_BORDER,
                width: 1.0,
                radius: 13.0.into(),
            },
            shadow: panel_shadow(),
            ..Default::default()
        })
        .into()
}

pub fn view_style_bar<'a, Message: Clone + 'a>(
    state: &'a AppState,
    map_event: fn(AppEvent) -> Message,
) -> Element<'a, Message> {
    let mut swatches = column![].spacing(7).align_x(Alignment::Center);
    for rgba in COLOR_PALETTE {
        let selected = state.style.color == rgba;
        let fill = Color::from_rgba8(rgba[0], rgba[1], rgba[2], rgba[3] as f32 / 255.0);
        let swatch = button(container(text("")).width(16).height(16))
            .padding(0)
            .width(Length::Fixed(20.0))
            .height(Length::Fixed(20.0))
            .style(move |_theme, status| {
                let (border_color, border_w) = if selected {
                    (Color::WHITE, 2.2)
                } else if matches!(status, button::Status::Hovered) {
                    (Color::from_rgba(1.0, 1.0, 1.0, 0.7), 1.4)
                } else {
                    (Color::from_rgba(1.0, 1.0, 1.0, 0.22), 1.0)
                };
                button::Style {
                    background: Some(Background::Color(fill)),
                    border: Border {
                        color: border_color,
                        width: border_w,
                        radius: 10.0.into(),
                    },
                    ..Default::default()
                }
            })
            .on_press(map_event(AppEvent::SetColor(rgba)));
        swatches = swatches.push(swatch);
    }

    let dot_radius = (state.style.stroke_width * 0.42 + 1.8).clamp(2.4, 7.6);
    let stroke_btn = button(
        column![
            icon(IconKind::Dot(dot_radius), Color::WHITE),
            text(format!("{:.0}", state.style.stroke_width))
                .size(11)
                .color(Color::from_rgba(0.88, 0.90, 0.94, 0.85)),
        ]
        .spacing(2)
        .align_x(Alignment::Center),
    )
    .padding(Padding::from([4, 4]))
    .style(|_theme, status| {
        let bg = if matches!(status, button::Status::Hovered | button::Status::Pressed) {
            BTN_HOVER
        } else {
            Color::TRANSPARENT
        };
        button::Style {
            background: Some(Background::Color(bg)),
            border: Border {
                radius: 8.0.into(),
                ..Default::default()
            },
            ..Default::default()
        }
    })
    .on_press(map_event(AppEvent::CycleStrokeWidth));

    let stroke_tip = tooltip(
        stroke_btn,
        tip_box(format!(
            "{}: {:.0}px (click or scroll)",
            match state.active_tool {
                ToolKind::Blur => "Blur strength",
                ToolKind::Text => "Text size",
                ToolKind::Number => "Number size",
                _ => "Stroke",
            },
            state.style.stroke_width
        )),
        tooltip::Position::Left,
    )
    .gap(8.0);

    let inner = column![swatches, h_divider(), stroke_tip]
        .width(Length::Fill)
        .spacing(9)
        .align_x(Alignment::Center);

    let capsule = container(inner)
        .width(Length::Fixed(STYLE_BAR_WIDTH))
        .padding(Padding::from([10, 0]))
        .center_x(Length::Fixed(STYLE_BAR_WIDTH))
        .style(|_theme| container::Style {
            background: Some(Background::Color(PANEL_BG)),
            border: Border {
                color: PANEL_BORDER,
                width: 1.0,
                radius: (STYLE_BAR_WIDTH * 0.5).into(),
            },
            shadow: panel_shadow(),
            ..Default::default()
        });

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

fn icon_button<'a, Message: Clone + 'a>(
    kind: IconKind,
    tip: String,
    tone: ButtonTone,
    on_press: Option<Message>,
) -> Element<'a, Message> {
    let fg = match tone {
        ButtonTone::Disabled => ICON_DISABLED,
        ButtonTone::PrimaryAction | ButtonTone::ActiveTool => Color::WHITE,
        ButtonTone::Normal => ICON_IDLE,
        ButtonTone::Subtle => ICON_SUBTLE,
    };

    let mut btn = button(icon(kind, fg))
        .padding(6)
        .style(move |_theme, status| {
            let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
            let (bg, border_color, border_w) = match tone {
                ButtonTone::Disabled => (Color::TRANSPARENT, Color::TRANSPARENT, 0.0),
                ButtonTone::ActiveTool => (ACTIVE_TOOL_BG, ACTIVE_TOOL_BORDER, 1.0),
                ButtonTone::PrimaryAction => (
                    if hovered {
                        Color::from_rgb(0.32, 0.78, 0.99)
                    } else {
                        ACCENT
                    },
                    Color::from_rgba(1.0, 1.0, 1.0, 0.20),
                    1.0,
                ),
                ButtonTone::Normal | ButtonTone::Subtle => (
                    if hovered { BTN_HOVER } else { Color::TRANSPARENT },
                    Color::TRANSPARENT,
                    0.0,
                ),
            };
            button::Style {
                background: Some(Background::Color(bg)),
                text_color: fg,
                border: Border {
                    color: border_color,
                    width: border_w,
                    radius: 9.0.into(),
                },
                ..Default::default()
            }
        });

    if let Some(msg) = on_press {
        btn = btn.on_press(msg);
    }

    tooltip(btn, tip_box(tip), tooltip::Position::Top)
        .gap(8.0)
        .into()
}
