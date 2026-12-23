use std::sync::LazyLock;

use iced::widget::{button, column, container, opaque, row, space, text, text_input, toggler};
use iced::{Alignment, Background, Border, Color, Element, Font, Length, Padding, Size, border};

use crate::app::keymap::Action;
use crate::app::motion::StyleParts;
use crate::app::{AppEvent, AppState, UpdateStatus};
use crate::geometry::Rect;
use crate::save;
use crate::ui::icons::{IconKind, icon, sized_icon};
use crate::ui::theme::{ACCENT, PANEL_BORDER, PANEL_TEXT, PROBLEM, mix};
use crate::ui::toolbar::{
    ACCENT_HOVER, BUTTON_SIZE, DIVIDER, FULL_STYLE_BAR_HEIGHT, ON_ACCENT, STROKE_BUTTON_HEIGHT,
    STYLE_BAR_PADDING, STYLE_BAR_SPACING, STYLE_BAR_WIDTH, SWATCHES_HEIGHT, TOGGLE_SPACING,
    TOOL_GROUPS, button_style, hover_background, panel_style, style_buttons, window, with_tip,
};
use crate::ui::{picker, placement};

pub const SAVE_FOLDER_ID: &str = "save-folder";
static DEFAULT_FOLDER: LazyLock<String> = LazyLock::new(|| {
    save::default_folder().map_or_else(|_| String::new(), |folder| save::display_folder(&folder))
});

const NAMES_WIDTH: f32 = 226.0;
const KEYS_WIDTH: f32 = 240.0;
const WIDTH: f32 = STYLE_BAR_WIDTH + NAMES_WIDTH + 1.0 + KEYS_WIDTH;
const KEY_ROW_HEIGHT: f32 = 28.0;
pub(super) const FIELD_HEIGHT: f32 = 30.0;
const SAVE_FOLDER_HEIGHT: f32 = 1.0 + 9.0 + 16.0 + 5.0 + FIELD_HEIGHT + 12.0;
const STATUS_BAR_HEIGHT: f32 = 44.0;
const HEIGHT: f32 = FULL_STYLE_BAR_HEIGHT + SAVE_FOLDER_HEIGHT + STATUS_BAR_HEIGHT;
const CONTROL_RADIUS: f32 = 7.0;

pub(super) const TEXT_SIZE: f32 = 13.0;
const SMALL_TEXT_SIZE: f32 = 12.0;
pub(super) const MUTED: Color = Color::from_rgb(0.64, 0.686, 0.741);
const CONTROL_BG: Color = Color::from_rgb(0.204, 0.235, 0.278);
const CONTROL_HOVER: Color = Color::from_rgb(0.26, 0.295, 0.345);
const FIELD_BG: Color = Color::from_rgb(0.09, 0.106, 0.129);
const STATUS_BAR_BG: Color = Color::from_rgb(0.102, 0.118, 0.145);
const UPDATE_BG: Color = Color::from_rgb(0.114, 0.251, 0.345);

const ACTIONS: [(IconKind, Action); 5] = [
    (IconKind::Window, Action::PickWindow),
    (IconKind::Copy, Action::Copy),
    (IconKind::Save, Action::Save),
    (IconKind::Undo, Action::Undo),
    (IconKind::Redo, Action::Redo),
];

/// Monitor index and area of the fully open settings, and whether the style bar is on their right side.
pub fn place(state: &AppState, tools_bar: Option<(usize, Rect)>) -> Option<(usize, Rect, bool)> {
    if !state.settings_open && !state.motion.are_settings_moving() {
        return None;
    }
    let bar = Size::new(STYLE_BAR_WIDTH, FULL_STYLE_BAR_HEIGHT);
    placement::settings_pane(state, bar, Size::new(WIDTH, HEIGHT), tools_bar)
}

/// `area` is smaller than the content while the settings open or close, and shows only a part.
pub fn view<'a, Message: Clone + 'a>(
    state: &'a AppState,
    area: Rect,
    grows_left: bool,
    map_event: fn(AppEvent) -> Message,
) -> Element<'a, Message> {
    let buttons = style_buttons(state, StyleParts::ALL, map_event);
    let names = names(state, grows_left, map_event);
    let keys = keys(state, map_event);
    let top = if grows_left {
        row![keys, v_rule(), names, buttons]
    } else {
        row![buttons, names, v_rule(), keys]
    };
    let content = column![
        top.height(Length::Fixed(FULL_STYLE_BAR_HEIGHT)),
        save_folder(state, map_event),
        status_bar(state, map_event),
    ]
    .width(Length::Fixed(WIDTH))
    .height(Length::Fixed(HEIGHT));

    let window = window(content);
    let window = if grows_left {
        window.anchor_right()
    } else {
        window
    };
    opaque(
        container(window)
            .width(Length::Fixed(area.width))
            .height(Length::Fixed(area.height))
            .style(|_theme| panel_style(STYLE_BAR_WIDTH * 0.5)),
    )
}

/// The color picker and labels for the style bar, each beside its button.
fn names<'a, Message: Clone + 'a>(
    state: &'a AppState,
    grows_left: bool,
    map_event: fn(AppEvent) -> Message,
) -> Element<'a, Message> {
    let named = |action: Action| {
        let key = shortcut_button(state, action, map_event);
        line(label(action.label()), key, BUTTON_SIZE)
    };
    let step = |sign, delta| {
        text_button(sign, Some(map_event(AppEvent::AdjustStrokeWidth(delta)))).width(26)
    };
    let size = row![step("−", -1.0), step("+", 1.0)].spacing(8);
    let toggles = column![
        named(Action::HandDrawn),
        named(Action::Shadow),
        named(Action::Filled),
    ]
    .spacing(TOGGLE_SPACING);

    let padding = Padding::from([STYLE_BAR_PADDING, 6.0]);
    let padding = if grows_left {
        padding.left(14.0)
    } else {
        padding.right(14.0)
    };
    column![
        container(picker::view(state, map_event)).center_y(Length::Fixed(SWATCHES_HEIGHT)),
        h_rule(),
        line(label("Size"), size.into(), STROKE_BUTTON_HEIGHT),
        toggles,
        h_rule(),
        named(Action::Settings),
    ]
    .width(Length::Fixed(NAMES_WIDTH))
    .padding(padding)
    .spacing(STYLE_BAR_SPACING)
    .into()
}

fn keys<'a, Message: Clone + 'a>(
    state: &'a AppState,
    map_event: fn(AppEvent) -> Message,
) -> Element<'a, Message> {
    let key_row = |kind, action: Action| {
        let name = row![icon(kind, PANEL_TEXT), label(action.label())]
            .spacing(10)
            .align_y(Alignment::Center);
        let key = shortcut_button(state, action, map_event);
        line(name, key, KEY_ROW_HEIGHT)
    };
    let tools = TOOL_GROUPS
        .into_iter()
        .flatten()
        .map(|&tool| key_row(IconKind::Tool(tool), Action::Tool(tool)));
    let actions = ACTIONS.map(|(kind, action)| key_row(kind, action));
    column![column(tools), h_rule(), column(actions)]
        .width(Length::Fixed(KEYS_WIDTH))
        .padding(Padding::from([STYLE_BAR_PADDING, 16.0]))
        .spacing(13)
        .into()
}

fn shortcut_button<'a, Message: Clone + 'a>(
    state: &'a AppState,
    action: Action,
    map_event: fn(AppEvent) -> Message,
) -> Element<'a, Message> {
    let is_waiting = state.rebinding == Some(action);
    let key = if is_waiting {
        text("Press a key…")
    } else {
        text(state.keymap.shortcut(action).to_string()).font(Font::MONOSPACE)
    };
    let start = map_event(AppEvent::StartRebinding(action));
    let flash = if state.swapped == Some(action) {
        state.motion.swapped_key()
    } else {
        0.0
    };
    let button =
        control(key.size(12).into(), Some(start), is_waiting).style(move |_theme, status| {
            let mut style = control_style(status, is_waiting);
            style.background = style.background.map(|background| match background {
                Background::Color(color) => mix(color, ACCENT, flash).into(),
                gradient => gradient,
            });
            style.text_color = mix(style.text_color, ON_ACCENT, flash);
            style
        });

    let is_changed = state.keymap.is_changed(action) && !is_waiting;
    let reset = is_changed.then(|| {
        let icon = sized_icon(IconKind::Undo, MUTED, 14.0);
        let reset = iced::widget::Button::new(icon)
            .padding(5)
            .style(|_theme, status| button_style(hover_background(status)))
            .on_press(map_event(AppEvent::ResetShortcut(action)));
        with_tip(reset, "Back to the default key")
    });
    row![]
        .push(reset)
        .push(button)
        .spacing(4)
        .align_y(Alignment::Center)
        .into()
}

fn save_folder<'a, Message: Clone + 'a>(
    state: &'a AppState,
    map_event: fn(AppEvent) -> Message,
) -> Element<'a, Message> {
    let problem = state.save_folder_problem;
    let title = small_label(problem.unwrap_or("Save folder"))
        .color(if problem.is_some() { PROBLEM } else { MUTED })
        .line_height(text::LineHeight::Absolute(16.0.into()));
    let path = field(&DEFAULT_FOLDER, &state.save_folder, move |typed| {
        map_event(AppEvent::EditSaveFolder(typed))
    })
    .id(SAVE_FOLDER_ID)
    .style(move |_theme, status| {
        let mut style = field_style(status);
        style.border.radius = border::left(CONTROL_RADIUS);
        if problem.is_some() {
            style.border.color = PROBLEM;
        }
        style
    });
    let choose = control(
        sized_icon(IconKind::Folder, PANEL_TEXT, 16.0),
        Some(map_event(AppEvent::ChooseSaveFolder)),
        false,
    )
    .height(FIELD_HEIGHT)
    .style(|_theme, status| {
        let mut style = control_style(status, false);
        style.border.radius = border::right(CONTROL_RADIUS);
        style
    });
    column![
        h_rule(),
        space().height(9),
        title,
        space().height(5),
        row![path, with_tip(choose, "Choose a folder")],
    ]
    .height(Length::Fixed(SAVE_FOLDER_HEIGHT))
    .padding(Padding::from([0, 16]).left(14))
    .into()
}

/// The version and updates, or only the update when there is one.
fn status_bar<'a, Message: Clone + 'a>(
    state: &'a AppState,
    map_event: fn(AppEvent) -> Message,
) -> Element<'a, Message> {
    let (content, background) = match update_text(state.update_status) {
        Some(message) => (update_offer(state, message, map_event), UPDATE_BG),
        None => (status(state, map_event), STATUS_BAR_BG),
    };
    let bar = container(content)
        .center_y(Length::Fill)
        .width(Length::Fill)
        .padding(Padding::from([0, 15]).left(13))
        .style(move |_theme| container::Style {
            background: Some(Background::Color(background)),
            border: Border {
                radius: border::bottom(STYLE_BAR_WIDTH * 0.5 - 1.0),
                ..Default::default()
            },
            ..Default::default()
        });
    // Leaves the border of the pane visible.
    container(bar)
        .height(Length::Fixed(STATUS_BAR_HEIGHT))
        .padding(Padding::from([0, 1]).bottom(1))
        .into()
}

fn status<'a, Message: Clone + 'a>(
    state: &'a AppState,
    map_event: fn(AppEvent) -> Message,
) -> Element<'a, Message> {
    let can_check = state.update_status.can_check();
    let color = if can_check { PANEL_TEXT } else { DIVIDER };
    let check = button(sized_icon(IconKind::Refresh, color, 16.0))
        .padding(5)
        .style(|_theme, status| button_style(hover_background(status)))
        .on_press_maybe(can_check.then(|| map_event(AppEvent::CheckForUpdate)));
    let reset = if state.confirming_reset {
        text_button(
            "Reset everything?",
            Some(map_event(AppEvent::ResetSettings)),
        )
    } else {
        quiet_button(
            small_label("Reset to defaults").color(MUTED),
            map_event(AppEvent::ResetSettings),
        )
    };
    row![
        small_label(status_text(state.update_status)).color(MUTED),
        with_tip(check, "Check for updates now"),
        space().width(Length::Fill),
        small_label("Check daily").color(MUTED),
        daily_switch(state, map_event),
        reset,
    ]
    .spacing(6)
    .align_y(Alignment::Center)
    .into()
}

fn daily_switch<'a, Message: Clone + 'a>(
    state: &'a AppState,
    map_event: fn(AppEvent) -> Message,
) -> Element<'a, Message> {
    toggler(state.check_updates)
        .size(18)
        .on_toggle(move |_| map_event(AppEvent::ToggleUpdateChecks))
        .style(|_theme, status| {
            let (toggler::Status::Active { is_toggled }
            | toggler::Status::Hovered { is_toggled }
            | toggler::Status::Disabled { is_toggled }) = status;
            let (background, foreground) = if is_toggled {
                (ACCENT, ON_ACCENT)
            } else {
                (CONTROL_BG, MUTED)
            };
            toggler::Style {
                background: background.into(),
                background_border_width: 0.0,
                background_border_color: Color::TRANSPARENT,
                foreground: foreground.into(),
                foreground_border_width: 0.0,
                foreground_border_color: Color::TRANSPARENT,
                text_color: None,
                border_radius: None,
                padding_ratio: 0.12,
            }
        })
        .into()
}

fn update_offer<'a, Message: Clone + 'a>(
    state: &'a AppState,
    message: String,
    map_event: fn(AppEvent) -> Message,
) -> Element<'a, Message> {
    let (skipped, installed) = match state.update_status {
        UpdateStatus::Available(version) => (Some(version), Some(("Update", version))),
        UpdateStatus::InstallFailed(version) => (Some(version), Some(("Try again", version))),
        _ => (None, None),
    };
    let skip = skipped.map(|version| {
        let skip = map_event(AppEvent::SkipUpdate(version));
        quiet_button(label("Skip").color(PANEL_TEXT), skip)
    });
    let install = installed
        .filter(|_| state.can_install_updates)
        .map(|(name, version)| {
            let install = map_event(AppEvent::InstallUpdate(version));
            control(label(name).into(), Some(install), true)
        });
    row![label(message).width(Length::Fill)]
        .push(skip)
        .push(install)
        .spacing(8)
        .align_y(Alignment::Center)
        .into()
}

fn status_text(status: UpdateStatus) -> String {
    let current = concat!("jscdShot ", env!("CARGO_PKG_VERSION"));
    match status {
        UpdateStatus::Checking => format!("{current}, checking…"),
        UpdateStatus::CheckFailed => format!("{current}, check failed"),
        UpdateStatus::UpToDate => format!("{current}, up to date"),
        UpdateStatus::Skipped(version) => format!("{current}, {version} skipped"),
        _ => current.to_string(),
    }
}

fn update_text(status: UpdateStatus) -> Option<String> {
    match status {
        UpdateStatus::Available(version) => Some(format!("jscdShot {version} is available")),
        UpdateStatus::Installing(version) => Some(format!("Updating to {version}…")),
        UpdateStatus::Installed(version) => {
            Some(format!("{version} is ready for your next screenshot"))
        }
        UpdateStatus::InstallFailed(version) => Some(format!("{version} could not be installed")),
        _ => None,
    }
}

fn line<'a, Message: 'a>(
    start: impl Into<Element<'a, Message>>,
    end: Element<'a, Message>,
    height: f32,
) -> Element<'a, Message> {
    row![start.into(), space().width(Length::Fill), end]
        .height(Length::Fixed(height))
        .align_y(Alignment::Center)
        .into()
}

fn label<'a>(content: impl text::IntoFragment<'a>) -> text::Text<'a> {
    text(content).size(TEXT_SIZE)
}

fn small_label<'a>(content: impl text::IntoFragment<'a>) -> text::Text<'a> {
    text(content).size(SMALL_TEXT_SIZE)
}

pub(super) fn field<'a, Message: Clone + 'a>(
    placeholder: &str,
    value: &str,
    on_input: impl Fn(String) -> Message + 'a,
) -> text_input::TextInput<'a, Message> {
    text_input(placeholder, value)
        .on_input(on_input)
        .size(TEXT_SIZE)
        .padding(Padding::from([6, 10]))
        .style(|_theme, status| field_style(status))
}

fn field_style(status: text_input::Status) -> text_input::Style {
    text_input::Style {
        background: Background::Color(FIELD_BG),
        border: Border {
            color: if matches!(status, text_input::Status::Focused { .. }) {
                ACCENT
            } else {
                PANEL_BORDER
            },
            ..control_border()
        },
        icon: MUTED,
        placeholder: MUTED,
        value: PANEL_TEXT,
        selection: ACCENT.scale_alpha(0.4),
    }
}

fn text_button<'a, Message: Clone + 'a>(
    name: &'a str,
    on_press: Option<Message>,
) -> button::Button<'a, Message> {
    control(label(name).center().into(), on_press, false)
}

fn quiet_button<'a, Message: Clone + 'a>(
    name: text::Text<'a>,
    on_press: Message,
) -> button::Button<'a, Message> {
    button(name)
        .padding(Padding::from([5, 8]))
        .style(|_theme, status| button_style(hover_background(status)))
        .on_press(on_press)
}

pub(super) fn control<'a, Message: Clone + 'a>(
    content: Element<'a, Message>,
    on_press: Option<Message>,
    primary: bool,
) -> button::Button<'a, Message> {
    button(container(content).center_y(Length::Fill))
        .height(26)
        .padding(Padding::from([0, 9]))
        .style(move |_theme, status| control_style(status, primary))
        .on_press_maybe(on_press)
}

fn control_style(status: button::Status, primary: bool) -> button::Style {
    let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
    let (background, text_color) = match (primary, status) {
        (true, _) if hovered => (ACCENT_HOVER, ON_ACCENT),
        (true, _) => (ACCENT, ON_ACCENT),
        (false, button::Status::Disabled) => (CONTROL_BG, MUTED),
        (false, _) if hovered => (CONTROL_HOVER, PANEL_TEXT),
        (false, _) => (CONTROL_BG, PANEL_TEXT),
    };
    button::Style {
        background: Some(Background::Color(background)),
        text_color,
        border: control_border(),
        ..Default::default()
    }
}

fn control_border() -> Border {
    Border {
        color: PANEL_BORDER,
        width: 1.0,
        radius: CONTROL_RADIUS.into(),
    }
}

fn h_rule<'a, Message: 'a>() -> Element<'a, Message> {
    rule(Length::Fill, Length::Fixed(1.0))
}

fn v_rule<'a, Message: 'a>() -> Element<'a, Message> {
    container(rule(Length::Fixed(1.0), Length::Fill))
        .padding(Padding::from([14, 0]))
        .into()
}

fn rule<'a, Message: 'a>(width: Length, height: Length) -> Element<'a, Message> {
    container(space())
        .width(width)
        .height(height)
        .style(|_theme| container::Style {
            background: Some(Background::Color(DIVIDER)),
            ..Default::default()
        })
        .into()
}
