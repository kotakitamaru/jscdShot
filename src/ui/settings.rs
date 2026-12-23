use std::sync::LazyLock;

use iced::widget::scrollable::{Direction, Scrollbar};
use iced::widget::{
    button, column, container, opaque, row, scrollable, space, stack, text, text_input,
};
use iced::{
    Alignment, Background, Border, Color, Element, Font, Length, Padding, Size, border, font,
};

use crate::annotations::ToolKind;
use crate::app::keymap::Action;
use crate::app::motion::StyleParts;
use crate::app::{AppEvent, AppState, SettingsTab, UpdateStatus};
use crate::geometry::Rect;
use crate::save;
use crate::ui::icons::{IconKind, sized_icon};
use crate::ui::theme::{ACCENT, PANEL_BORDER, PANEL_TEXT, PROBLEM, mix};
use crate::ui::toolbar::{
    ACCENT_HOVER, ACTIVE_BG, DIVIDER, FULL_STYLE_BAR_HEIGHT, ON_ACCENT, STYLE_BAR_PADDING,
    STYLE_BAR_WIDTH, TOOL_GROUPS, button_style, hover_background, panel_style, style_buttons,
    window, with_tip,
};
use crate::ui::{picker, placement};

pub const SAVE_FOLDER_ID: &str = "save-folder";
static DEFAULT_FOLDER: LazyLock<String> = LazyLock::new(|| {
    save::default_folder().map_or_else(|_| String::new(), |folder| save::display_folder(&folder))
});

const PANE_WIDTH: f32 = 256.0;
const WIDTH: f32 = STYLE_BAR_WIDTH + PANE_WIDTH;
const HEIGHT: f32 = FULL_STYLE_BAR_HEIGHT;
/// Between the content and the style bar, and on the other side.
const NEAR_PADDING: f32 = 12.0;
const FAR_PADDING: f32 = 16.0;
const CONTENT_WIDTH: f32 = PANE_WIDTH - NEAR_PADDING - FAR_PADDING;

const TABS_HEIGHT: f32 = 28.0;
const CLOSED_TAB_WIDTH: f32 = 44.0;
const OPEN_TAB_WIDTH: f32 =
    CONTENT_WIDTH - 2.0 - CLOSED_TAB_WIDTH * (SettingsTab::ALL.len() - 1) as f32;
const TAB_NAME_WIDTH: f32 = 100.0;
const TAB_GAP: f32 = 8.0;
const FOOTER_HEIGHT: f32 = 48.0;

pub(super) const FIELD_HEIGHT: f32 = 30.0;
const KEY_ROW_HEIGHT: f32 = 26.0;
const GROUP_SPACING: f32 = 6.0;
/// Ends on a whole row until it is scrolled: two groups and the line between them.
const KEYS_HEIGHT: f32 = KEY_ROW_HEIGHT * 11.0 + GROUP_SPACING * 2.0 + 1.0;
const CONTROL_RADIUS: f32 = 7.0;

pub(super) const TEXT_SIZE: f32 = 13.0;
const SMALL_TEXT_SIZE: f32 = 12.0;
pub(super) const MUTED: Color = Color::from_rgb(0.64, 0.686, 0.741);
const CONTROL_BG: Color = Color::from_rgb(0.204, 0.235, 0.278);
const CONTROL_HOVER: Color = Color::from_rgb(0.26, 0.295, 0.345);
const FIELD_BG: Color = Color::from_rgb(0.09, 0.106, 0.129);
const UPDATE_BG: Color = Color::from_rgb(0.114, 0.251, 0.345);

const ACTIONS: [(IconKind, Action); 9] = [
    (IconKind::Window, Action::PickWindow),
    (IconKind::Copy, Action::Copy),
    (IconKind::Save, Action::Save),
    (IconKind::Undo, Action::Undo),
    (IconKind::Redo, Action::Redo),
    (IconKind::Sketch, Action::HandDrawn),
    (IconKind::Shadow, Action::Shadow),
    (IconKind::Filled, Action::Filled),
    (IconKind::Gear { badge: false }, Action::Settings),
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
    let pane = pane(state, grows_left, map_event);
    let content = if grows_left {
        row![pane, buttons]
    } else {
        row![buttons, pane]
    }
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

fn pane<'a, Message: Clone + 'a>(
    state: &'a AppState,
    grows_left: bool,
    map_event: fn(AppEvent) -> Message,
) -> Element<'a, Message> {
    let beside_bar = |near: f32, far: f32| {
        if grows_left {
            Padding::ZERO.left(far).right(near)
        } else {
            Padding::ZERO.left(near).right(far)
        }
    };
    let sides = beside_bar(NEAR_PADDING, FAR_PADDING);
    column![
        container(tabs(state, map_event)).padding(sides),
        space().height(TAB_GAP),
        tab_content(state, sides, map_event),
        container(h_rule()).padding(sides),
        container(footer(state, map_event)).padding(beside_bar(4.0, 8.0).top(4).bottom(6)),
    ]
    .width(Length::Fixed(PANE_WIDTH))
    .padding(Padding::ZERO.top(STYLE_BAR_PADDING))
    .into()
}

/// The open tab has a name and fills the row, the others are only icons.
fn tabs<'a, Message: Clone + 'a>(
    state: &'a AppState,
    map_event: fn(AppEvent) -> Message,
) -> Element<'a, Message> {
    let tab = |tab: SettingsTab| {
        let kind = match tab {
            SettingsTab::General => IconKind::Sliders,
            SettingsTab::Shortcuts => IconKind::Keyboard,
        };
        let share = state.motion.tab(tab);
        let name = container(label(tab.label()).wrapping(text::Wrapping::None))
            .padding(Padding::ZERO.left(7.0 * share))
            .max_width(TAB_NAME_WIDTH * share)
            .clip(true);
        let content = row![sized_icon(kind, PANEL_TEXT, 17.0)]
            .push((share > 0.0).then_some(name))
            .align_y(Alignment::Center);
        let width = CLOSED_TAB_WIDTH + (OPEN_TAB_WIDTH - CLOSED_TAB_WIDTH) * share;
        let button = button(container(content).center(Length::Fill))
            .width(Length::Fixed(width))
            .height(Length::Fill)
            .padding(0)
            .style(move |_theme, status| {
                let background = if share > 0.0 {
                    ACTIVE_BG.scale_alpha(share)
                } else {
                    hover_background(status)
                };
                let mut style = button_style(background);
                style.text_color = PANEL_TEXT;
                style.border.radius = CONTROL_RADIUS.into();
                style
            })
            .on_press(map_event(AppEvent::OpenTab(tab)));
        if state.settings_tab == tab {
            button.into()
        } else {
            with_tip(button, tab.label())
        }
    };
    container(row(SettingsTab::ALL.map(tab)))
        .width(Length::Fill)
        .height(Length::Fixed(TABS_HEIGHT))
        .padding(1)
        .style(|_theme| container::Style {
            background: Some(Background::Color(FIELD_BG)),
            border: border::rounded(CONTROL_RADIUS + 1.0),
            ..Default::default()
        })
        .into()
}

/// While switching, the content of both tabs slides sideways like one strip.
fn tab_content<'a, Message: Clone + 'a>(
    state: &'a AppState,
    sides: Padding,
    map_event: fn(AppEvent) -> Message,
) -> Element<'a, Message> {
    let is_shown = |tab: &SettingsTab| state.motion.tab(*tab) > 0.0;
    let last_shown = SettingsTab::ALL.into_iter().rfind(is_shown);
    // A row drops content without any width, which would make a scrolled list jump to its start
    // when it slides away.
    const CLOSED_WIDTH: f32 = 0.01;
    let parts = SettingsTab::ALL.map(|tab| {
        let content = match tab {
            SettingsTab::General => container(general(state, map_event)).padding(sides).into(),
            SettingsTab::Shortcuts => shortcuts(state, sides, map_event),
        };
        let part = window(container(content).width(Length::Fixed(PANE_WIDTH)))
            .width(Length::Fixed(
                (PANE_WIDTH * state.motion.tab(tab)).max(CLOSED_WIDTH),
            ))
            .height(Length::Fill);
        if Some(tab) == last_shown {
            part.into()
        } else {
            part.anchor_right().into()
        }
    });
    row(parts).height(Length::Fill).into()
}

fn general<'a, Message: Clone + 'a>(
    state: &'a AppState,
    map_event: fn(AppEvent) -> Message,
) -> Element<'a, Message> {
    column![
        picker::view(state, map_event),
        save_folder(state, map_event)
    ]
    .spacing(24)
    .into()
}

fn shortcuts<'a, Message: Clone + 'a>(
    state: &'a AppState,
    sides: Padding,
    map_event: fn(AppEvent) -> Message,
) -> Element<'a, Message> {
    let search = search_field("Search shortcuts", &state.shortcut_search, move |typed| {
        map_event(AppEvent::SearchShortcuts(typed))
    });

    let query = state.shortcut_search.trim().to_ascii_lowercase();
    let tool = |&tool: &ToolKind| (IconKind::Tool(tool), Action::Tool(tool));
    let tools: Vec<_> = TOOL_GROUPS.into_iter().flatten().map(tool).collect();
    let (actions, style) = ACTIONS.split_at(5);
    let mut list = column![].spacing(GROUP_SPACING);
    let mut is_empty = true;
    for group in [tools.as_slice(), actions, style] {
        let rows: Vec<_> = group
            .iter()
            .filter_map(|&(kind, action)| {
                let name = found_name(action.label(), &query)?;
                let name = row![sized_icon(kind, PANEL_TEXT, 17.0), name]
                    .spacing(9)
                    .align_y(Alignment::Center);
                Some(line(name, shortcut_button(state, action, map_event)))
            })
            .collect();
        if rows.is_empty() {
            continue;
        }
        if !is_empty {
            list = list.push(h_rule());
        }
        is_empty = false;
        list = list.push(column(rows));
    }
    let list = if is_empty {
        container(label("Nothing found").color(MUTED))
            .center_x(Length::Fill)
            .padding(Padding::from([24, 0]))
    } else {
        container(list).padding(sides)
    };
    let scrollbar = Scrollbar::new().width(4).scroller_width(4).margin(4);
    let list = scrollable(list)
        .direction(Direction::Vertical(scrollbar))
        .height(Length::Fixed(KEYS_HEIGHT))
        .style(|theme, status| {
            let mut style = scrollable::default(theme, status);
            style.vertical_rail.background = None;
            style.vertical_rail.scroller.background = CONTROL_HOVER.into();
            style
        });
    column![container(search).padding(sides), list]
        .spacing(7)
        .into()
}

/// The name with the part that matches `query` highlighted, if there is one.
fn found_name<'a, Message: 'a>(name: &'static str, query: &str) -> Option<Element<'a, Message>> {
    let start = name.to_ascii_lowercase().find(query)?;
    let (before, rest) = name.split_at(start);
    let (found, after) = rest.split_at(query.len());
    let part = |part| label(part).wrapping(text::Wrapping::None);
    Some(row![part(before), part(found).color(ACCENT), part(after)].into())
}

fn search_field<'a, Message: Clone + 'a>(
    placeholder: &str,
    value: &str,
    on_input: impl Fn(String) -> Message + 'a,
) -> Element<'a, Message> {
    let clear = (!value.is_empty()).then(|| {
        button(sized_icon(IconKind::Close, MUTED, 14.0))
            .padding(5)
            .style(|_theme, status| button_style(hover_background(status)))
            .on_press(on_input(String::new()))
    });
    let input = field(placeholder, value, on_input).padding(Padding::from([6, 32]));
    let around = row![
        sized_icon(IconKind::Search, MUTED, 16.0),
        space().width(Length::Fill),
    ]
    .push(clear)
    .height(Length::Fixed(FIELD_HEIGHT))
    .padding(Padding::ZERO.left(10).right(4))
    .align_y(Alignment::Center);
    stack![input, around].into()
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
    let button = control(key.size(12).into(), Some(start), is_waiting)
        .height(KEY_ROW_HEIGHT - 2.0)
        .style(move |_theme, status| {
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
    let path = row![path, with_tip(choose, "Choose a folder")];
    column![title, path].spacing(5).into()
}

/// The version, or the update when there is one.
fn footer<'a, Message: Clone + 'a>(
    state: &'a AppState,
    map_event: fn(AppEvent) -> Message,
) -> Element<'a, Message> {
    let (content, background, end) = match update_text(state.update_status) {
        Some(message) => (update_offer(state, message, map_event), UPDATE_BG, 6.0),
        None => (version(state, map_event), Color::TRANSPARENT, 8.0),
    };
    container(content)
        .center_y(Length::Fixed(FOOTER_HEIGHT - 10.0))
        .width(Length::Fill)
        .padding(Padding::ZERO.left(8).right(end))
        .style(move |_theme| container::Style {
            background: Some(Background::Color(background)),
            border: border::rounded(12),
            ..Default::default()
        })
        .into()
}

fn version<'a, Message: Clone + 'a>(
    state: &'a AppState,
    map_event: fn(AppEvent) -> Message,
) -> Element<'a, Message> {
    let check = state.check_updates.then(|| {
        let can_check = state.update_status.can_check();
        let color = if can_check { PANEL_TEXT } else { DIVIDER };
        let check = button(sized_icon(IconKind::Refresh, color, 16.0))
            .padding(5)
            .style(|_theme, status| button_style(hover_background(status)))
            .on_press_maybe(can_check.then(|| map_event(AppEvent::CheckForUpdate)));
        with_tip(check, "Check for updates now")
    });
    let version = small_label(status_text(state.update_status)).color(MUTED);
    row![version.width(Length::Fill)]
        .push(check)
        .align_y(Alignment::Center)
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
    let bold = Font {
        weight: font::Weight::Semibold,
        ..Font::DEFAULT
    };
    row![small_label(message).font(bold).width(Length::Fill)]
        .push(skip)
        .push(install)
        .spacing(4)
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
        UpdateStatus::Available(version) => Some(format!("{version} is available")),
        UpdateStatus::Installing(version) => Some(format!("Updating to {version}…")),
        UpdateStatus::Installed(version) => Some(format!("{version} is ready for next time")),
        UpdateStatus::InstallFailed(_) => Some("Update failed".to_string()),
        _ => None,
    }
}

fn line<'a, Message: 'a>(
    start: impl Into<Element<'a, Message>>,
    end: Element<'a, Message>,
) -> Element<'a, Message> {
    row![start.into(), space().width(Length::Fill), end]
        .height(Length::Fixed(KEY_ROW_HEIGHT))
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
    container(space())
        .width(Length::Fill)
        .height(Length::Fixed(1.0))
        .style(|_theme| container::Style {
            background: Some(Background::Color(DIVIDER)),
            ..Default::default()
        })
        .into()
}
