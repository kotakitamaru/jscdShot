mod common;

use std::path::PathBuf;

use common::monitor;
use jscd_shot::app::{AppCommand, AppEvent, AppState};
use jscd_shot::config::Config;
use jscd_shot::geometry::Rect;
use jscd_shot::save::{default_folder, display_folder, folder, save_png};

#[test]
fn saves_into_new_directory_without_overwriting() {
    let root = std::env::temp_dir().join(format!("jscdshot-save-test-{}", std::process::id()));
    let dir = root.join("nested");

    let first = save_png(&dir, b"first").unwrap();
    let second = save_png(&dir, b"second").unwrap();

    assert_ne!(first, second);
    assert_eq!(std::fs::read(&first).unwrap(), b"first");
    assert_eq!(std::fs::read(&second).unwrap(), b"second");
    assert_eq!(first.extension().unwrap(), "png");

    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn entered_folders_are_relative_to_home() {
    let home = dirs::home_dir().unwrap();
    assert_eq!(folder("  ").unwrap(), default_folder().unwrap());
    assert_eq!(folder("/tmp/shots").unwrap(), PathBuf::from("/tmp/shots"));
    for entered in ["~/My shots", "My shots"] {
        assert_eq!(folder(entered).unwrap(), home.join("My shots"));
    }
    assert_eq!(display_folder(&home.join("My shots")), "~/My shots");
    assert_eq!(display_folder("/tmp/shots".as_ref()), "/tmp/shots");
}

#[test]
fn chosen_folder_is_remembered_and_closing_the_dialog_keeps_it() {
    let mut state = AppState::new(vec![]);
    let choose = state.handle_event(AppEvent::ChooseSaveFolder);
    assert_eq!(choose, AppCommand::ChooseSaveFolder);
    let second_click = state.handle_event(AppEvent::ChooseSaveFolder);
    assert_eq!(second_click, AppCommand::None);

    let chosen = PathBuf::from("/tmp/\"quoted\" # shots");
    let done = state.handle_event(AppEvent::SaveFolderChosen(Ok(Some(chosen))));
    assert_eq!(done, AppCommand::RaiseOverlay);
    state.handle_event(AppEvent::SaveFolderChosen(Ok(None)));
    assert_eq!(state.save_folder, "/tmp/\"quoted\" # shots");
    let config = Config::parse(&state.config().to_toml()).unwrap();
    assert_eq!(config, state.config());
}

#[test]
fn a_folder_that_cannot_be_used_opens_the_settings() {
    let screen = Rect::new(0.0, 0.0, 40.0, 40.0);
    let mut state = AppState::new(vec![monitor(screen, 1.0, [0, 0, 0, 255])]);
    state.selection.select(screen);
    state.handle_event(AppEvent::EditSaveFolder("/dev/null/shots".to_string()));

    let command = state.handle_event(AppEvent::SaveSelection);
    assert_eq!(command, AppCommand::None);
    assert!(state.settings_open);
    assert!(state.save_folder_problem.is_some());
}
