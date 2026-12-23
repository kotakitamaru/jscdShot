use iced::keyboard::key::{Code, Named, Physical};
use iced::keyboard::{Key, Modifiers};
use jscd_shot::annotations::ToolKind;
use jscd_shot::app::keymap::{Action, Keymap, Shortcut};
use jscd_shot::app::shortcuts::{map_key_release, map_key_shortcut, map_new_shortcut};
use jscd_shot::app::{AppCommand, AppEvent, AppState};
use jscd_shot::config::Config;

const PEN: Action = Action::Tool(ToolKind::Freehand);

fn assert_all_different(keymap: &Keymap) {
    for action in Action::ALL {
        assert_eq!(keymap.action(keymap.shortcut(action)), Some(action));
    }
}

#[test]
fn default_shortcuts_are_all_different() {
    assert_all_different(&Keymap::default());
}

#[test]
fn a_shortcut_in_use_is_swapped_and_can_be_reset() {
    let mut keymap = Keymap::default();
    keymap.assign(PEN, Shortcut::plain('S'));
    assert_eq!(keymap.shortcut(PEN), Shortcut::plain('S'));
    assert_eq!(keymap.shortcut(Action::HandDrawn), Shortcut::plain('P'));
    assert_all_different(&keymap);

    keymap.assign(PEN, PEN.default_shortcut());
    assert_eq!(keymap, Keymap::default());
}

#[test]
fn shortcuts_read_back_from_their_labels() {
    for action in Action::ALL {
        let shortcut = action.default_shortcut();
        assert_eq!(Shortcut::parse(&shortcut.to_string()), Some(shortcut));
    }
    assert_eq!(Shortcut::parse(" ctrl+x "), Some(Shortcut::ctrl('X')));
    for text in ["", "Ctrl+", "Alt+X", "XY", "F5"] {
        assert_eq!(Shortcut::parse(text), None, "{text}");
    }
}

#[test]
fn pressing_a_key_rebinds_the_waiting_action() {
    let mut state = AppState::new(vec![]);
    state.handle_event(AppEvent::StartRebinding(Action::Copy));

    let control = Key::Named(Named::Control);
    let pressed = Physical::Code(Code::ControlLeft);
    assert!(map_new_shortcut(&control, pressed, Modifiers::CTRL).is_none());

    let key = Key::Character("ч".into());
    let physical = Physical::Code(Code::KeyX);
    state.handle_event(map_new_shortcut(&key, physical, Modifiers::CTRL).unwrap());
    assert_eq!(state.rebinding, None);
    assert!(matches!(
        map_key_shortcut(&state.keymap, &key, physical, Modifiers::CTRL),
        Some(AppEvent::CopySelection)
    ));
    let c = Physical::Code(Code::KeyC);
    assert!(map_key_shortcut(&state.keymap, &key, c, Modifiers::CTRL).is_none());
}

#[test]
fn escape_or_another_choice_stops_waiting_for_a_key() {
    let mut state = AppState::new(vec![]);
    state.handle_event(AppEvent::StartRebinding(PEN));
    let escape = Key::Named(Named::Escape);
    let event = map_new_shortcut(&escape, Physical::Code(Code::Escape), Modifiers::empty());
    assert_eq!(state.handle_event(event.unwrap()), AppCommand::None);
    assert_eq!(state.rebinding, None);

    state.handle_event(AppEvent::StartRebinding(PEN));
    state.handle_event(AppEvent::ModifiersChanged(Modifiers::CTRL));
    assert_eq!(state.rebinding, Some(PEN));
    state.handle_event(AppEvent::ToggleShadow);
    assert_eq!(state.rebinding, None);
}

#[test]
fn the_window_key_can_be_changed() {
    let mut keymap = Keymap::default();
    keymap.assign(Action::PickWindow, Shortcut::plain('1'));
    let key = Key::Character("1".into());
    let physical = Physical::Code(Code::Digit1);
    assert!(matches!(
        map_key_shortcut(&keymap, &key, physical, Modifiers::empty()),
        Some(AppEvent::PickWindow(true))
    ));
    assert!(matches!(
        map_key_release(&keymap, &key, physical),
        Some(AppEvent::PickWindow(false))
    ));
}

#[test]
fn reset_needs_confirmation_and_restores_everything() {
    let mut state = AppState::new(vec![]);
    state.handle_event(AppEvent::StartRebinding(PEN));
    state.handle_event(AppEvent::Rebind(Shortcut::ctrl('K')));
    state.handle_event(AppEvent::EditColorCode("#123456".to_string()));
    state.handle_event(AppEvent::ToggleUpdateChecks);
    state.handle_event(AppEvent::ToggleShadow);

    state.handle_event(AppEvent::ResetSettings);
    state.handle_event(AppEvent::AdjustStrokeWidth(3.0));
    state.handle_event(AppEvent::ResetSettings);
    assert_ne!(state.config(), Config::default());
    state.handle_event(AppEvent::ResetSettings);
    assert_eq!(state.config(), Config::default());
}

#[test]
fn taking_a_key_tells_which_action_lost_it() {
    let mut keymap = Keymap::default();
    assert_eq!(
        keymap.assign(PEN, Shortcut::plain('S')),
        Some(Action::HandDrawn)
    );
    assert_eq!(keymap.assign(PEN, Shortcut::plain('S')), None);
    assert_eq!(keymap.assign(PEN, Shortcut::plain('1')), None);
}
