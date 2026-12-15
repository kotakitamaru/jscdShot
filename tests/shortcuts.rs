use iced::keyboard::key::{Code, Physical};
use iced::keyboard::{Key, Modifiers};
use jscd_shot::annotations::ToolKind;
use jscd_shot::app::AppEvent;
use jscd_shot::platform::shell_wl::map_key_shortcut;

#[test]
fn shortcuts_work_on_non_latin_keyboard_layouts() {
    let ukrainian_c = Key::Character("с".into());
    assert!(matches!(
        map_key_shortcut(&ukrainian_c, Physical::Code(Code::KeyC), Modifiers::CTRL),
        Some(AppEvent::CopySelection)
    ));

    let ukrainian_z = Key::Character("я".into());
    assert!(matches!(
        map_key_shortcut(&ukrainian_z, Physical::Code(Code::KeyZ), Modifiers::CTRL),
        Some(AppEvent::Undo)
    ));
    assert!(matches!(
        map_key_shortcut(
            &ukrainian_z,
            Physical::Code(Code::KeyZ),
            Modifiers::CTRL | Modifiers::SHIFT
        ),
        Some(AppEvent::Redo)
    ));

    let ukrainian_p = Key::Character("з".into());
    assert!(matches!(
        map_key_shortcut(&ukrainian_p, Physical::Code(Code::KeyP), Modifiers::empty()),
        Some(AppEvent::SelectTool(ToolKind::Freehand))
    ));

    let ukrainian_s = Key::Character("і".into());
    assert!(matches!(
        map_key_shortcut(&ukrainian_s, Physical::Code(Code::KeyS), Modifiers::empty()),
        Some(AppEvent::ToggleSketchy)
    ));
}
