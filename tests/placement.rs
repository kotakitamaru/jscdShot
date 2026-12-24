mod common;

use common::{drag, monitor};
use iced::mouse::Button;
use jscd_shot::annotations::ToolKind;
use jscd_shot::app::motion::StyleParts;
use jscd_shot::app::{AppEvent, AppState};
use jscd_shot::geometry::{Point, Rect};
use jscd_shot::ui::canvas::SIZE_LABEL_HEIGHT;
use jscd_shot::ui::placement;
use jscd_shot::ui::toolbar::{
    STYLE_BAR_WIDTH, TOOLS_BAR_HEIGHT, TOOLS_BAR_WIDTH, style_bar_height,
};

const SCREEN: Rect = Rect::new(0.0, 0.0, 1920.0, 1080.0);

#[test]
fn dual_pills_place_below_and_right_of_centered_selection() {
    let mut state = AppState::new(vec![monitor(SCREEN, 1.0, [0; 4])]);
    drag(
        &mut state,
        Point::new(400.0, 200.0),
        Point::new(1200.0, 700.0),
        Button::Left,
    );

    let (t_mon, t_pos) = placement::tools_bar(&state, 410.0, 46.0).unwrap();
    assert_eq!(t_mon, 0);
    assert!(t_pos.y > 700.0);

    let (s_mon, s_pos) = placement::style_bar(&state, 40.0, 296.0, None).unwrap();
    assert_eq!(s_mon, 0);
    assert!(s_pos.x > 1200.0);
}

#[test]
fn style_bar_flips_left_when_selection_touches_right_edge() {
    let mut state = AppState::new(vec![monitor(SCREEN, 1.0, [0; 4])]);
    drag(
        &mut state,
        Point::new(1400.0, 200.0),
        Point::new(1910.0, 700.0),
        Button::Left,
    );

    let (s_mon, s_pos) = placement::style_bar(&state, 40.0, 296.0, None).unwrap();
    assert_eq!(s_mon, 0);
    assert!(s_pos.x + 40.0 < 1400.0);
}

#[test]
fn tools_bar_flips_above_when_selection_touches_bottom_edge() {
    let mut state = AppState::new(vec![monitor(SCREEN, 1.0, [0; 4])]);
    drag(
        &mut state,
        Point::new(400.0, 600.0),
        Point::new(1200.0, 1070.0),
        Button::Left,
    );

    let (t_mon, t_pos) = placement::tools_bar(&state, 410.0, 46.0).unwrap();
    assert_eq!(t_mon, 0);
    assert!(t_pos.y + 46.0 < 600.0);
}

#[test]
fn drawing_tool_can_start_outside_selection_box() {
    let mut state = AppState::new(vec![monitor(SCREEN, 1.0, [0; 4])]);
    drag(
        &mut state,
        Point::new(400.0, 200.0),
        Point::new(800.0, 600.0),
        Button::Left,
    );

    state.handle_event(AppEvent::SelectTool(ToolKind::Arrow));
    drag(
        &mut state,
        Point::new(100.0, 100.0),
        Point::new(500.0, 300.0),
        Button::Left,
    );

    assert_eq!(state.annotations.committed().len(), 1);
}

#[test]
fn bars_and_size_label_never_overlap_or_leave_the_screen() {
    let (tools_width, tools_height) = (TOOLS_BAR_WIDTH, TOOLS_BAR_HEIGHT);
    let style_height = style_bar_height(StyleParts::of(ToolKind::Rect));

    for screen in [
        SCREEN,
        Rect::new(0.0, 0.0, 1280.0, 720.0),
        Rect::new(0.0, 0.0, 800.0, 480.0),
    ] {
        let is_inside = |bar: Rect| {
            bar.x >= 0.0
                && bar.y >= 0.0
                && bar.right() <= screen.width
                && bar.bottom() <= screen.height
        };
        let mut state = AppState::new(vec![monitor(screen, 1.0, [0; 4])]);
        for size in [10.0, 60.0, 200.0, 400.0, 700.0] {
            for column in 0..=20 {
                for line in 0..=20 {
                    let x = (screen.width - size).max(0.0) * column as f32 / 20.0;
                    let y = (screen.height - size).max(0.0) * line as f32 / 20.0;
                    let area = Rect::new(x, y, size, size).intersect(&screen).unwrap();
                    state.selection.select(area);

                    let tools = placement::tools_bar(&state, tools_width, tools_height);
                    let style = placement::style_bar(&state, STYLE_BAR_WIDTH, style_height, tools);
                    let bars = [tools.unwrap(), style.unwrap()];
                    let (_, label) =
                        placement::size_label(&state, 90.0, SIZE_LABEL_HEIGHT, &bars).unwrap();
                    let [(_, tools), (_, style)] = bars;

                    let context = format!("{area:?} on {screen:?}");
                    assert!(style.intersect(&tools).is_none(), "{context}");
                    assert!(label.intersect(&tools).is_none(), "{context}");
                    assert!(label.intersect(&style).is_none(), "{context}");
                    assert!(
                        [tools, style, label].into_iter().all(is_inside),
                        "{context}"
                    );
                }
            }
        }
    }
}

#[test]
fn size_label_moves_inside_when_the_tools_bar_is_above() {
    let mut state = AppState::new(vec![monitor(SCREEN, 1.0, [0; 4])]);
    let label_y = |state: &AppState| {
        let tools = placement::tools_bar(state, TOOLS_BAR_WIDTH, TOOLS_BAR_HEIGHT).unwrap();
        placement::size_label(state, 90.0, SIZE_LABEL_HEIGHT, &[tools])
            .unwrap()
            .1
            .y
    };

    state
        .selection
        .select(Rect::new(800.0, 400.0, 200.0, 100.0));
    assert!(label_y(&state) < 400.0);
    state
        .selection
        .select(Rect::new(800.0, 970.0, 200.0, 100.0));
    assert!(label_y(&state) > 970.0);
}

#[test]
fn size_label_does_not_cover_a_tiny_selection() {
    let mut state = AppState::new(vec![monitor(SCREEN, 1.0, [0; 4])]);
    let selection = Rect::new(800.0, 1020.0, 30.0, 50.0);
    state.selection.select(selection);

    let tools = placement::tools_bar(&state, TOOLS_BAR_WIDTH, TOOLS_BAR_HEIGHT).unwrap();
    let (_, label) = placement::size_label(&state, 90.0, SIZE_LABEL_HEIGHT, &[tools]).unwrap();
    assert!(label.intersect(&selection).is_none());
}

#[test]
fn text_panel_grows_only_into_free_space() {
    let screen = Rect::new(0.0, 0.0, 1280.0, 800.0);
    for (y, height, expected) in [
        (100.0, 200.0, 320.0),
        (300.0, 300.0, 178.0),
        (500.0, 280.0, 320.0),
        (10.0, 780.0, 160.0),
    ] {
        let selection = Rect::new(300.0, y, 400.0, height);
        let mut state = AppState::new(vec![monitor(screen, 1.0, [0; 4])]);
        state.selection.select(selection);
        let (_, panel) = placement::text_panel(&state, 590.0, 160.0, 320.0).unwrap();
        assert_eq!(panel.height, expected, "selection at {y}");
        assert!(panel.y >= 10.0 && panel.bottom() <= 790.0);
        assert!(expected == 160.0 || panel.intersect(&selection).is_none());
    }
}
