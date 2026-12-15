use iced::widget::{button, container, row, text, tooltip};
use iced::{Alignment, Background, Border, Color, Element, Length, Padding};

use crate::annotations::{COLOR_PALETTE, STROKE_PRESETS, ToolKind};
use crate::app::{AppEvent, AppState};
use crate::ui::icons::{IconKind, icon};

pub const TOOLBAR_EST_WIDTH: f32 = 620.0;
pub const TOOLBAR_EST_HEIGHT: f32 = 42.0;

const PANEL_BG: Color = Color::from_rgba(0.08, 0.10, 0.14, 0.94);
const PANEL_BORDER: Color = Color::from_rgba(1.0, 1.0, 1.0, 0.14);
const ACCENT: Color = Color::from_rgb(0.22, 0.74, 0.97);
const ACTIVE_FG: Color = Color::from_rgb(0.05, 0.08, 0.12);
const BTN_IDLE: Color = Color::from_rgba(1.0, 1.0, 1.0, 0.06);
const BTN_HOVER: Color = Color::from_rgba(1.0, 1.0, 1.0, 0.14);
const BTN_DISABLED_FG: Color = Color::from_rgba(1.0, 1.0, 1.0, 0.28);

pub fn view_toolbar<'a, Message: Clone + 'a>(
    state: &'a AppState,
    map_event: fn(AppEvent) -> Message,
) -> Element<'a, Message> {
    let mut tools_row = row![].spacing(4).align_y(Alignment::Center);
    for tool in ToolKind::ALL {
        let active = state.active_tool == tool;
        let tip = format!("{} ({})", tool.label(), tool.shortcut());
        tools_row = tools_row.push(icon_button(
            IconKind::Tool(tool),
            tip,
            active,
            true,
            Some(map_event(AppEvent::SelectTool(tool))),
        ));
    }

    let mut colors_row = row![].spacing(5).align_y(Alignment::Center);
    for rgba in COLOR_PALETTE {
        let selected = state.style.color == rgba;
        let fill = Color::from_rgba8(rgba[0], rgba[1], rgba[2], rgba[3] as f32 / 255.0);
        let swatch = button(container(text("")).width(14).height(14))
            .padding(0)
            .width(Length::Fixed(18.0))
            .height(Length::Fixed(18.0))
            .style(move |_theme, status| {
                let border_color = if selected {
                    Color::WHITE
                } else if matches!(status, button::Status::Hovered) {
                    Color::from_rgba(1.0, 1.0, 1.0, 0.6)
                } else {
                    Color::from_rgba(1.0, 1.0, 1.0, 0.2)
                };
                button::Style {
                    background: Some(Background::Color(fill)),
                    border: Border {
                        color: border_color,
                        width: if selected { 2.0 } else { 1.0 },
                        radius: 9.0.into(),
                    },
                    ..Default::default()
                }
            })
            .on_press(map_event(AppEvent::SetColor(rgba)));
        colors_row = colors_row.push(swatch);
    }

    let mut stroke_row = row![].spacing(3).align_y(Alignment::Center);
    stroke_row = stroke_row.push(icon_button(
        IconKind::Minus,
        "Thinner (-)".to_string(),
        false,
        true,
        Some(map_event(AppEvent::AdjustStrokeWidth(-1.0))),
    ));
    for (i, preset) in STROKE_PRESETS.into_iter().enumerate() {
        let active = (state.style.stroke_width - preset).abs() < 0.5;
        let radius = match i {
            0 => 2.0,
            1 => 3.5,
            _ => 5.5,
        };
        stroke_row = stroke_row.push(icon_button(
            IconKind::Dot(radius),
            format!("Stroke {:.0}px", preset),
            active,
            true,
            Some(map_event(AppEvent::SetStrokeWidth(preset))),
        ));
    }
    stroke_row = stroke_row.push(icon_button(
        IconKind::Plus,
        "Thicker (+)".to_string(),
        false,
        true,
        Some(map_event(AppEvent::AdjustStrokeWidth(1.0))),
    ));
    stroke_row = stroke_row.push(
        text(format!("{:.0}px", state.style.stroke_width))
            .size(12)
            .color(Color::from_rgba(1.0, 1.0, 1.0, 0.78)),
    );

    let can_undo = state.annotations.can_undo();
    let can_redo = state.annotations.can_redo();
    let history_row = row![
        icon_button(
            IconKind::Undo,
            "Undo (Ctrl+Z)".to_string(),
            false,
            can_undo,
            can_undo.then(|| map_event(AppEvent::Undo)),
        ),
        icon_button(
            IconKind::Redo,
            "Redo (Ctrl+Y)".to_string(),
            false,
            can_redo,
            can_redo.then(|| map_event(AppEvent::Redo)),
        ),
    ]
    .spacing(4)
    .align_y(Alignment::Center);

    let actions_row = row![
        icon_button(
            IconKind::Copy,
            "Copy to clipboard (Ctrl+C)".to_string(),
            true,
            true,
            Some(map_event(AppEvent::CopySelection)),
        ),
        icon_button(
            IconKind::Close,
            "Cancel (Esc)".to_string(),
            false,
            true,
            Some(map_event(AppEvent::Cancel)),
        ),
    ]
    .spacing(4)
    .align_y(Alignment::Center);

    let bar = row![
        tools_row,
        divider(),
        colors_row,
        divider(),
        stroke_row,
        divider(),
        history_row,
        divider(),
        actions_row,
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    container(bar)
        .padding(Padding::from([6, 10]))
        .style(|_theme| container::Style {
            background: Some(Background::Color(PANEL_BG)),
            border: Border {
                color: PANEL_BORDER,
                width: 1.0,
                radius: 10.0.into(),
            },
            ..Default::default()
        })
        .into()
}

fn divider<'a, Message: 'a>() -> Element<'a, Message> {
    container(text(""))
        .width(Length::Fixed(1.0))
        .height(Length::Fixed(20.0))
        .style(|_theme| container::Style {
            background: Some(Background::Color(PANEL_BORDER)),
            ..Default::default()
        })
        .into()
}

fn icon_button<'a, Message: Clone + 'a>(
    kind: IconKind,
    tip: String,
    active: bool,
    enabled: bool,
    on_press: Option<Message>,
) -> Element<'a, Message> {
    let fg = if !enabled {
        BTN_DISABLED_FG
    } else if active {
        ACTIVE_FG
    } else {
        Color::WHITE
    };

    let mut btn = button(icon(kind, fg))
        .padding(6)
        .style(move |_theme, status| {
            let bg = if !enabled {
                Color::TRANSPARENT
            } else if active {
                ACCENT
            } else if matches!(status, button::Status::Hovered | button::Status::Pressed) {
                BTN_HOVER
            } else {
                BTN_IDLE
            };
            button::Style {
                background: Some(Background::Color(bg)),
                text_color: fg,
                border: Border {
                    radius: 6.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            }
        });

    if let Some(msg) = on_press {
        btn = btn.on_press(msg);
    }

    tooltip(
        btn,
        container(text(tip).size(11).color(Color::WHITE))
            .padding(Padding::from([4, 7]))
            .style(|_theme| container::Style {
                background: Some(Background::Color(PANEL_BG)),
                border: Border {
                    color: PANEL_BORDER,
                    width: 1.0,
                    radius: 5.0.into(),
                },
                ..Default::default()
            }),
        tooltip::Position::Top,
    )
    .gap(6.0)
    .into()
}
