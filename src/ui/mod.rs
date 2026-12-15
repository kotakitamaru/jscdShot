pub mod canvas;
pub mod icons;
pub mod toolbar;

use iced::widget::{canvas as iced_canvas, column, image as iced_image, row, space, stack};
use iced::{ContentFit, Element, Length};

use crate::app::{AppEvent, AppState};
use crate::ui::canvas::OverlayCanvas;
use crate::ui::toolbar::{TOOLBAR_EST_HEIGHT, TOOLBAR_EST_WIDTH, view_toolbar};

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

    let overlay = iced_canvas(OverlayCanvas {
        monitor_idx,
        monitor,
        selection: &state.selection,
        annotations: &state.annotations,
        active_tool: state.active_tool,
        pointer_active: state.is_pointer_active(),
        show_badge,
        map_event,
    })
    .width(Length::Fill)
    .height(Length::Fill);

    if let Some((tb_mon, pos)) = state.toolbar_placement(TOOLBAR_EST_WIDTH, TOOLBAR_EST_HEIGHT)
        && tb_mon == monitor_idx
    {
        let bar = view_toolbar(state, map_event);
        let positioned = column![
            space().height(Length::Fixed(pos.y)),
            row![space().width(Length::Fixed(pos.x)), bar],
        ]
        .width(Length::Fill)
        .height(Length::Fill);

        stack![background, overlay, positioned].into()
    } else {
        stack![background, overlay].into()
    }
}
