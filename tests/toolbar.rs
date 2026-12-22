use jscd_shot::annotations::ToolKind;
use jscd_shot::ui::toolbar::style_bar_height;

#[test]
fn style_bar_shows_only_what_the_tool_uses() {
    let full = style_bar_height(ToolKind::Arrow).unwrap();

    assert_eq!(style_bar_height(ToolKind::Select), None);
    assert!(style_bar_height(ToolKind::Blur).unwrap() < full);
    assert_eq!(style_bar_height(ToolKind::Text), Some(full));
    for tool in [ToolKind::Rect, ToolKind::Ellipse] {
        assert!(style_bar_height(tool).unwrap() > full);
    }
}
