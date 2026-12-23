use jscd_shot::annotations::{COLOR_PALETTE, MAX_STROKE_WIDTH, MIN_STROKE_WIDTH};
use jscd_shot::app::AppState;
use jscd_shot::app::keymap::{Action, Keymap, Shortcut};
use jscd_shot::config::Config;

#[test]
fn saves_and_loads_config_roundtrip() {
    let root = std::env::temp_dir().join(format!("jscdshot-config-test-{}", std::process::id()));
    let path = root.join("jscdShot").join("config.toml");

    let mut keymap = Keymap::default();
    keymap.assign(Action::Copy, Shortcut::plain('\\'));
    keymap.assign(Action::Save, Shortcut::ctrl('C'));
    let saved = Config {
        color: COLOR_PALETTE[5],
        palette: [[1, 2, 3, 0xFF]; 8],
        sketchy: false,
        shadow: true,
        filled: true,
        stroke_width: 24.0,
        check_updates: false,
        animations: false,
        save_folder: "~/My shots".to_string(),
        keymap,
    };
    saved.save_to(&path).unwrap();

    assert_eq!(Config::load_from(&path), saved);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn missing_config_falls_back_to_defaults() {
    let path = std::env::temp_dir().join("jscdshot-nonexistent-config.toml");
    assert_eq!(Config::load_from(&path), Config::default());
}

#[test]
fn parser_clamps_values_and_ignores_comments_or_invalid_values() {
    let content = "\
        # comment\n\
        color = \"#34c759\" # green\n\
        sketchy = false # inline comment\n\
        shadow = \"yes\"\n\
        stroke_width = 999\n\
        unknown = 123\n\
    ";
    let parsed = Config::parse(content).unwrap();
    assert_eq!(parsed.color, [0x34, 0xC7, 0x59, 0xFF]);
    assert!(!parsed.sketchy);
    assert_eq!(parsed.shadow, Config::default().shadow);
    assert_eq!(parsed.stroke_width, MAX_STROKE_WIDTH);

    let invalid_color = Config::parse("color = \"#zzzzzz\"\n").unwrap();
    assert_eq!(invalid_color.color, Config::default().color);

    let low = Config::parse("stroke_width = -5\n").unwrap();
    assert_eq!(low.stroke_width, MIN_STROKE_WIDTH);

    let nan = Config::parse("stroke_width = nan\n").unwrap();
    assert_eq!(nan.stroke_width, Config::default().stroke_width);
}

#[test]
fn app_state_applies_loaded_config() {
    let config = Config {
        color: COLOR_PALETTE[3],
        palette: COLOR_PALETTE,
        sketchy: false,
        shadow: true,
        filled: true,
        stroke_width: 18.0,
        check_updates: true,
        animations: true,
        save_folder: String::new(),
        keymap: Keymap::default(),
    };
    let state = AppState::with_config(vec![], config);
    assert_eq!(state.style.color, COLOR_PALETTE[3]);
    assert!(!state.style.sketchy);
    assert!(state.style.shadow);
    assert!(state.style.filled);
    assert_eq!(state.style.stroke_width, 18.0);
}

#[test]
fn a_file_with_a_typo_is_kept_as_a_backup() {
    let dir = std::env::temp_dir().join(format!("jscdshot-backup-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("config.toml");
    std::fs::write(&path, "shadow = tru\n").unwrap();

    assert_eq!(Config::load_from(&path), Config::default());
    Config::default().save_to(&path).unwrap();
    let backup = std::fs::read_to_string(dir.join("config.toml.bak")).unwrap();
    assert_eq!(backup, "shadow = tru\n");
    std::fs::remove_dir_all(dir).unwrap();
}
