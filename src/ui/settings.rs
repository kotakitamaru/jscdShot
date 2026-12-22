use std::sync::LazyLock;

use iced::widget::{
    button, column, container, opaque, row, scrollable, space, text, text_input, toggler,
};
use iced::{Alignment, Background, Border, Color, Element, Length, Padding, Size};

use crate::app::keymap::Action;
use crate::app::{AppEvent, AppState, UpdateStatus};
use crate::geometry::Rect;
use crate::save;
use crate::ui::icons::{IconKind, icon, sized_icon};
use crate::ui::theme::{ACCENT, PANEL_BORDER, PANEL_TEXT};
use crate::ui::toolbar::{
    ACCENT_HOVER, BUTTON_SIZE, DIVIDER, FULL_STYLE_BAR_HEIGHT, ON_ACCENT, STROKE_BUTTON_HEIGHT,
    STYLE_BAR_PADDING, STYLE_BAR_SPACING, STYLE_BAR_WIDTH, SWATCHES_HEIGHT, TOGGLE_SPACING,
    TOOL_GROUPS, button_style, hover_background, panel_style, style_buttons, with_tip,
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
const UPDATE_ROW_HEIGHT: f32 = 34.0;
const UPDATES_HEIGHT: f32 = 1.0 + 10.0 + UPDATE_ROW_HEIGHT * 2.0 + 12.0;
pub(super) const FIELD_HEIGHT: f32 = 30.0;
const BANNER_HEIGHT: f32 = 44.0;
const BANNER_GAP: f32 = 10.0;
const VERSION_HEIGHT: f32 = 36.0;

pub(super) const TEXT_SIZE: f32 = 13.0;
pub(super) const MUTED: Color = Color::from_rgb(0.64, 0.686, 0.741);
const CONTROL_BG: Color = Color::from_rgb(0.204, 0.235, 0.278);
const CONTROL_HOVER: Color = Color::from_rgb(0.26, 0.295, 0.345);
const FIELD_BG: Color = Color::from_rgb(0.09, 0.106, 0.129);
const BANNER_BG: Color = Color::from_rgb(0.114, 0.251, 0.345);

const ACTIONS: [(IconKind, Action); 5] = [
    (IconKind::Window, Action::PickWindow),
    (IconKind::Copy, Action::Copy),
    (IconKind::Save, Action::Save),
    (IconKind::Undo, Action::Undo),
    (IconKind::Redo, Action::Redo),
];

/// Monitor index and area of the fully open settings, and whether the style bar is on their right side.
pub fn place(state: &AppState, tools_bar: Option<(usize, Rect)>) -> Option<(usize, Rect, bool)> {
    if !state.settings_open && !state.are_settings_moving() {
        return None;
    }
    let bar = Size::new(STYLE_BAR_WIDTH, FULL_STYLE_BAR_HEIGHT);
    placement::settings_pane(state, bar, Size::new(WIDTH, height(state)), tools_bar)
}

fn height(state: &AppState) -> f32 {
    let banner = if banner_text(state.update_status).is_some() {
        BANNER_HEIGHT + BANNER_GAP
    } else {
        0.0
    };
    FULL_STYLE_BAR_HEIGHT + UPDATES_HEIGHT + banner + VERSION_HEIGHT
}

/// `area` is smaller than the content while the settings open or close, and shows only a part.
pub fn view<'a, Message: Clone + 'a>(
    state: &'a AppState,
    area: Rect,
    grows_left: bool,
    map_event: fn(AppEvent) -> Message,
) -> Element<'a, Message> {
    let buttons = style_buttons(state, true, map_event);
    let names = names(state, grows_left, map_event);
    let keys = keys(state, map_event);
    let top = if grows_left {
        row![keys, v_rule(), names, buttons]
    } else {
        row![buttons, names, v_rule(), keys]
    };
    let version = label(concat!("jscdShot ", env!("CARGO_PKG_VERSION"))).color(MUTED);
    let reset = if state.confirming_reset {
        "Reset everything?"
    } else {
        "Reset to defaults"
    };
    let reset = text_button(reset, Some(map_event(AppEvent::ResetSettings)));
    let bottom = container(line(version, reset.into(), VERSION_HEIGHT - 8.0))
        .height(Length::Fixed(VERSION_HEIGHT))
        .padding(Padding::from([0, 14]));

    let content = column![
        top.height(Length::Fixed(FULL_STYLE_BAR_HEIGHT)),
        updates(state, map_event),
    ]
    .push(banner(state, map_event))
    .push(bottom)
    .width(Length::Fixed(WIDTH))
    .height(Length::Fixed(height(state)));

    // Unlike a container, this does not squeeze content that is larger than itself.
    let hidden = scrollable::Scrollbar::hidden();
    let window = scrollable(content).direction(scrollable::Direction::Both {
        vertical: hidden,
        horizontal: hidden,
    });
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
        "Press a key…".to_string()
    } else {
        state.keymap.shortcut(action).to_string()
    };
    let start = map_event(AppEvent::StartRebinding(action));
    let button = control(text(key).size(12).into(), Some(start), is_waiting);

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

fn updates<'a, Message: Clone + 'a>(
    state: &'a AppState,
    map_event: fn(AppEvent) -> Message,
) -> Element<'a, Message> {
    let switch = toggler(state.check_updates)
        .size(20)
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
        });

    let can_check = state.update_status.can_check();
    let color = if can_check { PANEL_TEXT } else { MUTED };
    let check_now = row![
        sized_icon(IconKind::Refresh, color, 14.0),
        label("Check now")
    ]
    .spacing(6)
    .align_y(Alignment::Center);
    let check_now = control(
        check_now.into(),
        can_check.then(|| map_event(AppEvent::CheckForUpdate)),
        false,
    );

    let status = label(status_text(state.update_status)).color(MUTED);
    let updates = column![
        line(label("Check for updates"), switch.into(), UPDATE_ROW_HEIGHT),
        line(status, check_now.into(), UPDATE_ROW_HEIGHT),
    ]
    .width(Length::Fixed(NAMES_WIDTH));
    column![
        container(h_rule()).padding(Padding::from([0, 14])),
        row![save_folder(state, map_event), updates]
            .spacing(24)
            .padding(Padding::from([10, 16]).bottom(12).left(14)),
    ]
    .into()
}

fn save_folder<'a, Message: Clone + 'a>(
    state: &'a AppState,
    map_event: fn(AppEvent) -> Message,
) -> Element<'a, Message> {
    let title = state.save_folder_problem.unwrap_or("Save folder");
    let path = field(&DEFAULT_FOLDER, &state.save_folder, move |typed| {
        map_event(AppEvent::EditSaveFolder(typed))
    })
    .id(SAVE_FOLDER_ID);
    let choose = control(
        sized_icon(IconKind::Folder, PANEL_TEXT, 16.0),
        Some(map_event(AppEvent::ChooseSaveFolder)),
        false,
    )
    .height(FIELD_HEIGHT);
    column![
        container(label(title)).center_y(Length::Fixed(UPDATE_ROW_HEIGHT)),
        row![path, with_tip(choose, "Choose a folder")]
            .spacing(6)
            .height(Length::Fixed(UPDATE_ROW_HEIGHT))
            .align_y(Alignment::Center),
    ]
    .into()
}

fn banner<'a, Message: Clone + 'a>(
    state: &'a AppState,
    map_event: fn(AppEvent) -> Message,
) -> Option<Element<'a, Message>> {
    let message = label(banner_text(state.update_status)?).width(Length::Fill);
    let mut content = row![message].spacing(8).align_y(Alignment::Center);
    if let UpdateStatus::Available(version) = state.update_status {
        content = content.push(text_button(
            "Skip",
            Some(map_event(AppEvent::SkipUpdate(version))),
        ));
        if state.can_install_updates {
            let install = map_event(AppEvent::InstallUpdate(version));
            content = content.push(control(label("Update").into(), Some(install), true));
        }
    }
    let banner = container(content)
        .width(Length::Fill)
        .height(Length::Fixed(BANNER_HEIGHT))
        .align_y(Alignment::Center)
        .padding(Padding::from([0, 8]).left(14))
        .style(|_theme| container::Style {
            background: Some(Background::Color(BANNER_BG)),
            border: Border {
                radius: 11.0.into(),
                ..Default::default()
            },
            ..Default::default()
        });
    Some(
        container(banner)
            .padding(Padding::from([0.0, 12.0]).bottom(BANNER_GAP))
            .into(),
    )
}

fn status_text(status: UpdateStatus) -> String {
    match status {
        UpdateStatus::Checking => "Checking…".to_string(),
        UpdateStatus::CheckFailed => "Check failed".to_string(),
        UpdateStatus::UpToDate => "Up to date".to_string(),
        UpdateStatus::Available(version) => format!("{version} found"),
        UpdateStatus::Skipped(version) => format!("{version} skipped"),
        UpdateStatus::Unknown
        | UpdateStatus::Installing(_)
        | UpdateStatus::Installed(_)
        | UpdateStatus::InstallFailed(_) => String::new(),
    }
}

fn banner_text(status: UpdateStatus) -> Option<String> {
    match status {
        UpdateStatus::Available(version) => Some(format!("Version {version} is available")),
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

pub(super) fn field<'a, Message: Clone + 'a>(
    placeholder: &str,
    value: &str,
    on_input: impl Fn(String) -> Message + 'a,
) -> text_input::TextInput<'a, Message> {
    text_input(placeholder, value)
        .on_input(on_input)
        .size(TEXT_SIZE)
        .padding(Padding::from([6, 10]))
        .style(|_theme, status| text_input::Style {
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
        })
}

fn text_button<'a, Message: Clone + 'a>(
    name: &'a str,
    on_press: Option<Message>,
) -> button::Button<'a, Message> {
    control(label(name).center().into(), on_press, false)
}

pub(super) fn control<'a, Message: Clone + 'a>(
    content: Element<'a, Message>,
    on_press: Option<Message>,
    primary: bool,
) -> button::Button<'a, Message> {
    button(container(content).center_y(Length::Fill))
        .height(26)
        .padding(Padding::from([0, 9]))
        .style(move |_theme, status| {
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
        })
        .on_press_maybe(on_press)
}

fn control_border() -> Border {
    Border {
        color: PANEL_BORDER,
        width: 1.0,
        radius: 7.0.into(),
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
