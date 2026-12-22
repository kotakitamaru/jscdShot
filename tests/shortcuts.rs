use iced::keyboard::key::{Code, Named, NativeCode, Physical};
use iced::keyboard::{Key, Modifiers};
use jscd_shot::annotations::ToolKind;
use jscd_shot::app::AppEvent;
use jscd_shot::app::keymap::Keymap;
use jscd_shot::app::shortcuts::{
    map_key_release, map_key_shortcut, map_text_key, repeats_while_held,
};

#[test]
fn shortcuts_work_on_non_latin_keyboard_layouts() {
    let ukrainian_c = Key::Character("с".into());
    assert!(matches!(
        map_key_shortcut(
            &Keymap::default(),
            &ukrainian_c,
            Physical::Code(Code::KeyC),
            Modifiers::CTRL
        ),
        Some(AppEvent::CopySelection)
    ));

    let ukrainian_z = Key::Character("я".into());
    assert!(matches!(
        map_key_shortcut(
            &Keymap::default(),
            &ukrainian_z,
            Physical::Code(Code::KeyZ),
            Modifiers::CTRL
        ),
        Some(AppEvent::Undo)
    ));
    assert!(matches!(
        map_key_shortcut(
            &Keymap::default(),
            &ukrainian_z,
            Physical::Code(Code::KeyZ),
            Modifiers::CTRL | Modifiers::SHIFT
        ),
        Some(AppEvent::Redo)
    ));

    let ukrainian_p = Key::Character("з".into());
    assert!(matches!(
        map_key_shortcut(
            &Keymap::default(),
            &ukrainian_p,
            Physical::Code(Code::KeyP),
            Modifiers::empty()
        ),
        Some(AppEvent::SelectTool(ToolKind::Freehand))
    ));

    let ukrainian_s = Key::Character("і".into());
    assert!(matches!(
        map_key_shortcut(
            &Keymap::default(),
            &ukrainian_s,
            Physical::Code(Code::KeyS),
            Modifiers::empty()
        ),
        Some(AppEvent::ToggleSketchy)
    ));
}

#[test]
fn ctrl_s_saves_while_plain_s_toggles_style() {
    let key = Key::Character("і".into());
    let physical = Physical::Code(Code::KeyS);
    assert!(matches!(
        map_key_shortcut(&Keymap::default(), &key, physical, Modifiers::CTRL),
        Some(AppEvent::SaveSelection)
    ));
    assert!(matches!(
        map_key_shortcut(&Keymap::default(), &key, physical, Modifiers::empty()),
        Some(AppEvent::ToggleSketchy)
    ));
}

#[test]
fn d_toggles_shadow() {
    let key = Key::Character("в".into());
    assert!(matches!(
        map_key_shortcut(
            &Keymap::default(),
            &key,
            Physical::Code(Code::KeyD),
            Modifiers::empty()
        ),
        Some(AppEvent::ToggleShadow)
    ));
}

#[test]
fn f_toggles_filled_shapes() {
    let key = Key::Character("а".into());
    assert!(matches!(
        map_key_shortcut(
            &Keymap::default(),
            &key,
            Physical::Code(Code::KeyF),
            Modifiers::empty()
        ),
        Some(AppEvent::ToggleFilled)
    ));
}

#[test]
fn arrow_keys_nudge_the_selection_except_while_typing() {
    let key = Key::Named(Named::ArrowLeft);
    let physical = Physical::Code(Code::ArrowLeft);
    let nudge = |modifiers| match map_key_shortcut(&Keymap::default(), &key, physical, modifiers) {
        Some(AppEvent::NudgeSelection { dx, dy }) => Some((dx, dy)),
        _ => None,
    };
    assert_eq!(nudge(Modifiers::empty()), Some((-1.0, 0.0)));
    assert_eq!(nudge(Modifiers::SHIFT), Some((-10.0, 0.0)));
    assert_eq!(nudge(Modifiers::CTRL), None);
    assert!(map_text_key(&Keymap::default(), &key, physical, Modifiers::empty(), None).is_none());
}

#[test]
fn holding_a_key_repeats_movement_and_typing_but_not_toggles() {
    let nudge = AppEvent::NudgeSelection { dx: 1.0, dy: 0.0 };
    for event in [nudge, AppEvent::DeleteText, AppEvent::Undo] {
        assert!(repeats_while_held(&event), "{event:?}");
    }
    for event in [
        AppEvent::ToggleSketchy,
        AppEvent::CopySelection,
        AppEvent::Dismiss,
    ] {
        assert!(!repeats_while_held(&event), "{event:?}");
    }
}

#[test]
fn every_tool_is_selected_by_its_own_shortcut() {
    for tool in ToolKind::ALL {
        let key = Key::Character(tool.default_key().to_string().into());
        let physical = Physical::Unidentified(NativeCode::Unidentified);
        assert!(matches!(
            map_key_shortcut(&Keymap::default(), &key, physical, Modifiers::empty()),
            Some(AppEvent::SelectTool(selected)) if selected == tool
        ));
    }
}

#[test]
fn w_picks_windows_until_released() {
    let key = Key::Character("ц".into());
    let physical = Physical::Code(Code::KeyW);
    assert!(matches!(
        map_key_shortcut(&Keymap::default(), &key, physical, Modifiers::empty()),
        Some(AppEvent::PickWindow(true))
    ));
    assert!(map_key_shortcut(&Keymap::default(), &key, physical, Modifiers::CTRL).is_none());
    assert!(matches!(
        map_key_release(&Keymap::default(), &key, physical),
        Some(AppEvent::PickWindow(false))
    ));
    assert!(map_key_release(&Keymap::default(), &key, Physical::Code(Code::KeyC)).is_none());
}
