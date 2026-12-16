pub mod canvas;
pub mod icons;
pub mod toolbar;

use iced::widget::{canvas as iced_canvas, column, image as iced_image, row, space, stack};
use iced::{ContentFit, Element, Length};

use crate::app::{AppEvent, AppState};
use crate::ui::canvas::{BlurCanvas, OverlayCanvas};
use crate::ui::toolbar::{
    STYLE_BAR_WIDTH, TOOLS_BAR_HEIGHT, TOOLS_BAR_WIDTH, style_bar_height, view_style_bar,
    view_tools_bar,
};

pub fn view_monitor<'a, Message: Clone + 'a>(
    state: &'a AppState,
    monitor_idx: usize,
    image_handle: iced_image::Handle,
    map_event: fn(AppEvent) -> Message,
) -> Element<'a, Message> {
    let monitor = &state.monitors[monitor_idx];
    let show_badge = state.badge_monitor_index() == Some(monitor_idx);

    let background = iced_image::Image::new(image_handle)
        .width(Length::Fill)
        .height(Length::Fill)
        .content_fit(ContentFit::Fill);

    let blur = iced_canvas(BlurCanvas {
        monitor,
        annotations: &state.annotations,
    })
    .width(Length::Fill)
    .height(Length::Fill);

    let overlay = iced_canvas(OverlayCanvas {
        monitor_idx,
        monitor,
        selection: &state.selection,
        annotations: &state.annotations,
        active_tool: state.active_tool,
        pointer_active: state.is_pointer_active(),
        modifiers: state.modifiers,
        show_badge,
        map_event,
    })
    .width(Length::Fill)
    .height(Length::Fill);

    let mut layers: Vec<Element<'a, Message>> = vec![background.into(), blur.into(), overlay.into()];

    if let Some((tb_mon, pos)) = state.tools_bar_placement(TOOLS_BAR_WIDTH, TOOLS_BAR_HEIGHT)
        && tb_mon == monitor_idx
    {
        let bar = view_tools_bar(state, map_event);
        let positioned = column![
            space().height(Length::Fixed(pos.y)),
            row![space().width(Length::Fixed(pos.x)), bar],
        ]
        .width(Length::Fill)
        .height(Length::Fill);
        layers.push(positioned.into());
    }

    if let Some(bar_h) = style_bar_height(state.active_tool)
        && let Some((sb_mon, pos)) = state.style_bar_placement(STYLE_BAR_WIDTH, bar_h)
        && sb_mon == monitor_idx
    {
        let bar = view_style_bar(state, map_event);
        let positioned = column![
            space().height(Length::Fixed(pos.y)),
            row![space().width(Length::Fixed(pos.x)), bar],
        ]
        .width(Length::Fill)
        .height(Length::Fill);
        layers.push(positioned.into());
    }

    stack(layers).into()
}
