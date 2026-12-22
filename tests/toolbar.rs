use jscd_shot::annotations::ToolKind;
use jscd_shot::ui::toolbar::{FULL_STYLE_BAR_HEIGHT, style_bar_height};

#[test]
fn style_bar_shows_only_what_the_tool_uses() {
    let height = style_bar_height;

    assert!(height(ToolKind::Select) < height(ToolKind::Blur));
    assert!(height(ToolKind::Blur) < height(ToolKind::Arrow));
    assert_eq!(height(ToolKind::Text), height(ToolKind::Arrow));
    for tool in [ToolKind::Rect, ToolKind::Ellipse] {
        assert!(height(tool) > height(ToolKind::Arrow));
        assert_eq!(height(tool), FULL_STYLE_BAR_HEIGHT);
    }
}
