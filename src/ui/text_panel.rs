use iced::widget::{column, container, opaque, row, text, text_editor, text_input};
use iced::{Alignment, Element, Length, Padding};

use crate::app::shortcuts::map_text_panel_key;
use crate::app::{AppEvent, AppState, TextPanel, TextStatus};
use crate::geometry::Rect;
use crate::ocr::Progress;
use crate::ui::placement;
use crate::ui::settings::{
    MUTED, SEMIBOLD, TEXT_SIZE, control, field_style, label, quiet_button, small_label,
};
use crate::ui::theme::PANEL_TEXT;
use crate::ui::toolbar::{TOOLS_BAR_WIDTH, panel_style, window};

pub const TEXT_ID: &str = "read-text";

const WIDTH: f32 = TOOLS_BAR_WIDTH;
const PADDING: f32 = 12.0;
const SPACING: f32 = 10.0;
const BUTTON_HEIGHT: f32 = 28.0;
const FIELD_PADDING: Padding = Padding {
    top: 9.0,
    right: 11.0,
    bottom: 9.0,
    left: 11.0,
};
const LINE_HEIGHT: f32 = 20.0;
const LEAST_LINES: usize = 4;
const MOST_LINES: usize = 12;
/// Roughly how many letters fit in one line of the field.
const LINE_LETTERS: usize = 75;

/// Monitor index and area of the panel, which takes the place of the tools bar.
pub fn place(state: &AppState, panel: &TextPanel) -> Option<(usize, Rect)> {
    let letters = panel
        .content
        .lines()
        .map(|line| line.text.chars().count().max(1));
    let lines: usize = letters.map(|count| count.div_ceil(LINE_LETTERS)).sum();
    // Makes room for all lines at once while they are being read.
    let expected = reading(panel).map_or(0, |progress| progress.height);
    let lines = lines.max(expected);
    let wanted = height(lines.clamp(LEAST_LINES, MOST_LINES));
    placement::text_panel(state, WIDTH, height(LEAST_LINES), wanted)
}

fn reading(panel: &TextPanel) -> Option<&Progress> {
    let is_reading = panel.status == TextStatus::Reading;
    panel.progress.as_ref().filter(|_| is_reading)
}

fn height(lines: usize) -> f32 {
    let field = lines as f32 * LINE_HEIGHT + FIELD_PADDING.top + FIELD_PADDING.bottom;
    field + BUTTON_HEIGHT + SPACING + PADDING * 2.0
}

/// `shown` is smaller than `area` while the panel appears.
pub fn view<'a, Message: Clone + 'a>(
    panel: &'a TextPanel,
    area: Rect,
    shown: Rect,
    from_bottom: bool,
    map_event: fn(AppEvent) -> Message,
) -> Element<'a, Message> {
    let is_ready = panel.status == TextStatus::Ready;
    let field = text_editor(&panel.content)
        .id(TEXT_ID)
        .placeholder(match panel.status {
            TextStatus::Reading => "Reading text…",
            TextStatus::Ready => "",
            TextStatus::Nothing => "No text found. Try a different selection.",
            TextStatus::Failed => "Could not read the text.",
        })
        .height(Length::Fill)
        .size(TEXT_SIZE)
        .line_height(text::LineHeight::Absolute(LINE_HEIGHT.into()))
        .padding(FIELD_PADDING)
        .key_binding(move |press| {
            map_text_panel_key(&press.key, press.physical_key, press.modifiers)
                .map(|event| text_editor::Binding::Custom(map_event(event)))
                .or_else(|| text_editor::Binding::from_key_press(press))
        })
        .style(|_theme, status| {
            let status = match status {
                text_editor::Status::Focused { is_hovered } => {
                    text_input::Status::Focused { is_hovered }
                }
                _ => text_input::Status::Active,
            };
            let style = field_style(status);
            text_editor::Style {
                background: style.background,
                border: style.border,
                placeholder: style.placeholder,
                value: style.value,
                selection: style.selection,
            }
        });
    let field = if is_ready {
        field.on_action(move |action| map_event(AppEvent::EditReadText(action)))
    } else {
        field
    };

    let copy = (is_ready && !panel.content.is_empty())
        .then(|| map_event(AppEvent::CopyReadText { selected: false }));
    let copy = control(label("Copy text").font(SEMIBOLD).into(), copy, true);
    let back = label("Back").color(PANEL_TEXT);
    let progress = reading(panel).map(|progress| {
        let Progress {
            lines_read, lines, ..
        } = progress;
        small_label(format!("Reading, {lines_read} of {lines} lines")).color(MUTED)
    });
    let buttons = row![
        container(column![].push(progress)).width(Length::Fill),
        quiet_button(back, map_event(AppEvent::CloseText)),
        copy.height(BUTTON_HEIGHT),
    ]
    .height(Length::Fixed(BUTTON_HEIGHT))
    .spacing(8)
    .align_y(Alignment::Center);

    let content = container(column![field, buttons].spacing(SPACING))
        .width(Length::Fixed(area.width))
        .height(Length::Fixed(area.height))
        .padding(PADDING);
    let content = window(content);
    let content = if from_bottom {
        content.anchor_bottom()
    } else {
        content
    };
    opaque(
        container(content)
            .width(Length::Fixed(shown.width))
            .height(Length::Fixed(shown.height))
            .style(|_theme| panel_style(13.0)),
    )
}
