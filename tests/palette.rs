use iced::keyboard::key::{Code, Physical};
use iced::keyboard::{Key, Modifiers};
use jscd_shot::annotations::COLOR_PALETTE;
use jscd_shot::app::shortcuts::is_paste;
use jscd_shot::app::{AppCommand, AppEvent, AppState};
use jscd_shot::color::Hsv;
use jscd_shot::config::Config;

#[test]
fn colors_survive_conversion_to_hsv_and_back() {
    for r in (0..=255).step_by(15) {
        for g in (0..=255).step_by(15) {
            for b in (0..=255).step_by(15) {
                let color = [r as u8, g as u8, b as u8, 0xFF];
                assert_eq!(Hsv::from_rgba(color).to_rgba(), color);
            }
        }
    }
}

#[test]
fn picking_changes_only_the_selected_color_until_reset() {
    let mut state = AppState::new(vec![]);
    state.handle_event(AppEvent::SelectColor(3));
    assert_eq!(state.style.color, COLOR_PALETTE[3]);
    assert_eq!(state.palette.original(), None);

    let purple = Hsv {
        hue: 270.0,
        saturation: 0.5,
        value: 0.8,
    };
    state.handle_event(AppEvent::PickColor(purple));
    assert_eq!(state.style.color, purple.to_rgba());
    for (idx, color) in state.palette.colors().into_iter().enumerate() {
        let expected = if idx == 3 {
            purple.to_rgba()
        } else {
            COLOR_PALETTE[idx]
        };
        assert_eq!(color, expected);
    }

    state.handle_event(AppEvent::ResetColor);
    assert_eq!(state.palette.colors(), COLOR_PALETTE);
    assert_eq!(state.style.color, COLOR_PALETTE[3]);
}

#[test]
fn hue_is_kept_while_the_color_is_gray() {
    let mut state = AppState::new(vec![]);
    let gray = Hsv {
        hue: 200.0,
        saturation: 0.0,
        value: 0.5,
    };
    state.handle_event(AppEvent::PickColor(gray));
    assert_eq!(state.palette.hsv().hue, 200.0);
}

#[test]
fn color_code_applies_once_complete() {
    let mut state = AppState::new(vec![]);
    state.handle_event(AppEvent::EditColorCode("#12ab".to_string()));
    assert_eq!(state.palette.code(), "#12AB");
    assert_eq!(state.style.color, COLOR_PALETTE[0]);

    state.handle_event(AppEvent::EditColorCode(" 12ab9f\n".to_string()));
    assert_eq!(state.palette.code(), "12AB9F");
    assert_eq!(state.style.color, [0x12, 0xAB, 0x9F, 0xFF]);

    state.handle_event(AppEvent::EditColorCode("#1".to_string()));
    state.handle_event(AppEvent::SelectColor(1));
    assert_eq!(state.palette.code(), "#FF9500");
}

#[test]
fn ctrl_v_pastes_a_color_code_on_every_layout() {
    let ukrainian_v = Key::Character("м".into());
    let physical = Physical::Code(Code::KeyV);
    assert!(is_paste(&ukrainian_v, physical, Modifiers::CTRL));
    assert!(!is_paste(&ukrainian_v, physical, Modifiers::empty()));

    let mut state = AppState::new(vec![]);
    let command = state.handle_event(AppEvent::PasteColorCode);
    assert_eq!(command, AppCommand::PasteColorCode);
}

#[test]
fn changed_colors_are_saved_in_the_config() {
    let mut state = AppState::new(vec![]);
    state.handle_event(AppEvent::SelectColor(2));
    state.handle_event(AppEvent::EditColorCode("#9B51E0".to_string()));

    let config = Config::parse(&state.config().to_toml()).unwrap();
    assert_eq!(config, state.config());
    let reopened = AppState::with_config(vec![], config);
    assert_eq!(reopened.palette.selected(), Some(2));
    assert_eq!(reopened.palette.colors()[2], [0x9B, 0x51, 0xE0, 0xFF]);
}

#[test]
fn broken_palette_entries_fall_back_to_the_originals() {
    let config = Config::parse("palette = [\"#010203\", \"oops\"] # mine\n").unwrap();
    assert_eq!(config.palette[0], [1, 2, 3, 0xFF]);
    assert_eq!(config.palette[1..], COLOR_PALETTE[1..]);
}
