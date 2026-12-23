use std::time::Duration;

use jscd_shot::annotations::ToolKind;
use jscd_shot::app::SettingsTab;
use jscd_shot::app::motion::{Motion, StyleParts};
use jscd_shot::ui::toolbar::{FULL_STYLE_BAR_HEIGHT, style_bar_height};

#[test]
fn style_bar_shows_only_what_the_tool_uses() {
    let height = |tool| style_bar_height(StyleParts::of(tool));

    assert!(height(ToolKind::Select) < height(ToolKind::Blur));
    assert!(height(ToolKind::Blur) < height(ToolKind::Arrow));
    assert_eq!(height(ToolKind::Text), height(ToolKind::Arrow));
    for tool in [ToolKind::Rect, ToolKind::Ellipse] {
        assert!(height(tool) > height(ToolKind::Arrow));
        assert_eq!(height(tool), FULL_STYLE_BAR_HEIGHT);
    }
}

#[test]
fn switching_tools_grows_the_style_bar_gradually() {
    let mut motion = Motion::new(ToolKind::Select, true);
    assert!(!motion.is_active());

    motion.show_tool(ToolKind::Rect);
    assert!(motion.is_active());
    assert!(motion.style_parts().colors < 1.0);

    std::thread::sleep(Duration::from_millis(250));
    assert!(!motion.is_active());
    assert_eq!(motion.style_parts(), StyleParts::of(ToolKind::Rect));
    assert!(!motion.are_settings_moving());
}

#[test]
fn everything_changes_at_once_without_animations() {
    let mut motion = Motion::new(ToolKind::Select, false);
    motion.show_tool(ToolKind::Rect);
    motion.show_settings(true);
    motion.show_tab(SettingsTab::Shortcuts);
    motion.show_bars();

    assert!(!motion.is_active());
    assert_eq!(motion.style_parts(), StyleParts::of(ToolKind::Rect));
    assert_eq!(motion.settings(), 1.0);
    assert_eq!(motion.tab(SettingsTab::Shortcuts), 1.0);
    assert_eq!(motion.bars(), 1.0);
}
