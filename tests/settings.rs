mod common;

use common::monitor;
use iced::keyboard::key::{Code, Named, Physical};
use iced::keyboard::{Key, Modifiers};
use iced::mouse::Button;
use jscd_shot::annotations::ToolKind;
use jscd_shot::app::keymap::{Action, Keymap};
use jscd_shot::app::shortcuts::map_key_shortcut;
use jscd_shot::app::{
    AppCommand, AppEvent, AppState, Notice, PackStatus, SettingsTab, UpdateStatus,
};
use jscd_shot::config::Config;
use jscd_shot::geometry::{Point, Rect};
use jscd_shot::ocr::pack::Pack;
use jscd_shot::platform::update::Version;
use jscd_shot::ui::{placement, settings, toolbar};

fn state_with_selection(screen: Rect, selection: Rect) -> AppState {
    let mut state = AppState::new(vec![monitor(screen, 1.0, [0; 4])]);
    state.selection.select(selection);
    state
}

fn new_version() -> Version {
    Version::parse("99.0.0").unwrap()
}

#[test]
fn ctrl_comma_opens_settings_and_escape_closes_them_before_the_app() {
    let mut state = state_with_selection(
        Rect::new(0.0, 0.0, 400.0, 300.0),
        Rect::new(10.0, 10.0, 50.0, 50.0),
    );
    let comma = Key::Character("б".into());
    let open = map_key_shortcut(
        &Keymap::default(),
        &comma,
        Physical::Code(Code::Comma),
        Modifiers::CTRL,
    )
    .unwrap();
    let escape = || {
        let key = Key::Named(Named::Escape);
        map_key_shortcut(
            &Keymap::default(),
            &key,
            Physical::Code(Code::Escape),
            Modifiers::empty(),
        )
        .unwrap()
    };

    state.handle_event(open);
    assert!(state.settings_open);
    assert_eq!(state.handle_event(escape()), AppCommand::None);
    assert!(!state.settings_open);
    assert_eq!(state.handle_event(escape()), AppCommand::Exit);
}

#[test]
fn settings_need_a_selection() {
    let mut state = AppState::new(vec![]);
    state.handle_event(AppEvent::ToggleSettings);
    assert!(!state.settings_open);
}

#[test]
fn options_only_in_the_config_file_survive_other_changes() {
    let config = Config::parse("check_updates = false\nanimations = false").unwrap();
    let mut state = AppState::with_config(vec![], config);
    state.handle_event(AppEvent::ToggleShadow);
    let saved = Config::parse(&state.config().to_toml()).unwrap();
    assert!(!saved.check_updates);
    assert!(!saved.animations);
    assert!(saved.shadow);
}

#[test]
fn escape_clears_the_search_before_it_closes_the_settings() {
    let mut state = state_with_selection(
        Rect::new(0.0, 0.0, 400.0, 300.0),
        Rect::new(10.0, 10.0, 50.0, 50.0),
    );
    state.handle_event(AppEvent::ToggleSettings);
    state.handle_event(AppEvent::OpenTab(SettingsTab::Shortcuts));
    state.handle_event(AppEvent::Search("co".to_string()));

    state.handle_event(AppEvent::Dismiss);
    assert!(state.settings_open);
    assert_eq!(state.search, "");
    assert_eq!(state.settings_tab, SettingsTab::Shortcuts);
    state.handle_event(AppEvent::Dismiss);
    assert!(!state.settings_open);
}

#[test]
fn settings_open_on_the_general_tab_without_a_search() {
    let mut state = state_with_selection(
        Rect::new(0.0, 0.0, 400.0, 300.0),
        Rect::new(10.0, 10.0, 50.0, 50.0),
    );
    state.handle_event(AppEvent::ToggleSettings);
    state.handle_event(AppEvent::OpenTab(SettingsTab::Shortcuts));
    state.handle_event(AppEvent::Search("co".to_string()));
    state.handle_event(AppEvent::EditColor(2));
    assert_eq!(state.settings_tab, SettingsTab::General);
    assert_eq!(state.search, "");
}

#[test]
fn update_goes_from_check_to_install() {
    let mut state = AppState::new(vec![]);
    let version = new_version();

    let check = state.handle_event(AppEvent::CheckForUpdate);
    assert_eq!(check, AppCommand::CheckForUpdate);
    let second_check = state.handle_event(AppEvent::CheckForUpdate);
    assert_eq!(second_check, AppCommand::None);

    state.handle_event(AppEvent::UpdateChecked(Ok(Some(version))));
    assert_eq!(state.update_status, UpdateStatus::Available(version));
    let install = state.handle_event(AppEvent::InstallUpdate(version));
    assert_eq!(install, AppCommand::InstallUpdate(version));
    state.handle_event(AppEvent::UpdateInstalled {
        version,
        succeeded: true,
    });
    assert_eq!(state.update_status, UpdateStatus::Installed(version));
}

#[test]
fn style_bar_stays_in_place_when_settings_open_on_either_side() {
    let screen = Rect::new(0.0, 0.0, 1920.0, 1080.0);
    for (x, expected_left) in [(300.0, false), (1100.0, true)] {
        let mut state = state_with_selection(screen, Rect::new(x, 200.0, 700.0, 700.0));
        let tools =
            placement::tools_bar(&state, toolbar::TOOLS_BAR_WIDTH, toolbar::TOOLS_BAR_HEIGHT);
        let height = toolbar::FULL_STYLE_BAR_HEIGHT;
        let (_, bar) =
            placement::style_bar(&state, toolbar::STYLE_BAR_WIDTH, height, tools).unwrap();

        state.handle_event(AppEvent::ToggleSettings);
        let (_, pane, grows_left) = settings::place(&state, tools).unwrap();
        assert_eq!(grows_left, expected_left);
        assert_eq!(pane.y, bar.y);
        if grows_left {
            assert_eq!(pane.right(), bar.right());
        } else {
            assert_eq!(pane.x, bar.x);
        }
    }
}

#[test]
fn settings_never_leave_the_screen() {
    for (width, height) in [(1920.0, 1080.0), (1366.0, 768.0), (1280.0, 720.0)] {
        let screen = Rect::new(0.0, 0.0, width, height);
        let mut state = state_with_selection(screen, screen);
        state.update_status = UpdateStatus::Available(new_version());
        state.handle_event(AppEvent::ToggleSettings);
        for size in [10.0, 200.0, 700.0] {
            for step in 0..=100 {
                let x = (width - size) * (step % 10) as f32 / 10.0;
                let y = (height - size) * (step / 10) as f32 / 10.0;
                state.selection.select(Rect::new(x, y, size, size));
                let tools = placement::tools_bar(
                    &state,
                    toolbar::TOOLS_BAR_WIDTH,
                    toolbar::TOOLS_BAR_HEIGHT,
                );
                let (_, pane, _) = settings::place(&state, tools).unwrap();
                assert!(
                    pane.x >= 0.0
                        && pane.y >= 0.0
                        && pane.right() <= width
                        && pane.bottom() <= height,
                    "{pane:?} for {size} at {x}, {y} on {screen:?}"
                );
            }
        }
    }
}

#[test]
fn editing_a_color_selects_it_and_opens_the_settings() {
    let mut state = state_with_selection(
        Rect::new(0.0, 0.0, 400.0, 300.0),
        Rect::new(10.0, 10.0, 50.0, 50.0),
    );
    state.handle_event(AppEvent::EditColor(3));
    assert!(state.settings_open);
    assert_eq!(state.palette.selected(), Some(3));
    assert_eq!(state.style.color, state.palette.colors()[3]);

    state.handle_event(AppEvent::EditColor(4));
    assert!(state.settings_open);
}

#[test]
fn failed_copy_is_shown_until_the_next_action() {
    let mut state = state_with_selection(
        Rect::new(0.0, 0.0, 400.0, 300.0),
        Rect::new(10.0, 10.0, 50.0, 50.0),
    );
    // The clipboard helper is this test program, which does not know how to copy.
    assert_eq!(
        state.handle_event(AppEvent::CopySelection),
        AppCommand::None
    );
    assert_eq!(state.notice, Some(Notice::CopyFailed));

    state.handle_event(AppEvent::ModifiersChanged(Modifiers::empty()));
    assert_eq!(state.notice, Some(Notice::CopyFailed));
    state.handle_event(AppEvent::ToggleShadow);
    assert_eq!(state.notice, None);
}

#[test]
fn clicking_the_screenshot_only_closes_the_settings() {
    let selection = Rect::new(10.0, 10.0, 200.0, 200.0);
    let mut state = state_with_selection(Rect::new(0.0, 0.0, 400.0, 300.0), selection);
    state.handle_event(AppEvent::SelectTool(ToolKind::Number));
    state.handle_event(AppEvent::ToggleSettings);
    state.handle_event(AppEvent::StartRebinding(Action::Copy));

    let mut click = |local| {
        let (monitor_idx, button) = (0, Button::Left);
        state.handle_event(AppEvent::PointerDown {
            monitor_idx,
            local,
            button,
        });
        state.handle_event(AppEvent::PointerUp {
            monitor_idx,
            local: Some(local),
            button,
        });
        (state.settings_open, state.annotations.committed().len())
    };
    assert_eq!(click(Point::new(50.0, 50.0)), (false, 0));
    assert_eq!(click(Point::new(50.0, 50.0)), (false, 1));
    assert_eq!(state.rebinding, None);
    assert_eq!(state.selection.rect(), Some(selection));
}

#[test]
fn a_language_downloads_until_it_is_installed() {
    let mut state = AppState::new(vec![]);
    let latin = Pack::Latin;
    let add = state.handle_event(AppEvent::AddPack(latin));
    assert_eq!(add, AppCommand::AddPack(latin));
    state.handle_event(AppEvent::PackChanged(latin, PackStatus::Downloading(0.6)));
    assert_eq!(state.pack(latin), PackStatus::Downloading(0.6));
    assert_eq!(state.pack(Pack::Cyrillic), PackStatus::Missing);
    state.handle_event(AppEvent::PackChanged(latin, PackStatus::Installed));
    assert_eq!(state.pack(latin), PackStatus::Installed);
}

#[test]
fn a_canceled_download_is_not_a_failed_one() {
    let mut state = AppState::new(vec![]);
    let latin = Pack::Latin;
    state.handle_event(AppEvent::AddPack(latin));
    let cancel = state.handle_event(AppEvent::CancelPack(latin));
    assert_eq!(cancel, AppCommand::CancelPack(latin));
    state.handle_event(AppEvent::PackChanged(latin, PackStatus::Downloading(0.7)));
    assert_eq!(state.pack(latin), PackStatus::Canceling);
    state.handle_event(AppEvent::PackChanged(latin, PackStatus::Failed));
    assert_eq!(state.pack(latin), PackStatus::Missing);
}
