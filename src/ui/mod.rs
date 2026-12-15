pub mod canvas;

use iced::widget::{canvas as iced_canvas, image as iced_image, stack};
use iced::{ContentFit, Element, Length};

use crate::app::{AppEvent, AppState};
use crate::ui::canvas::OverlayCanvas;

/// Builds the full-screen view for a single monitor overlay.
pub fn view_monitor<'a, Message: 'a>(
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
        show_badge,
        map_event,
    })
    .width(Length::Fill)
    .height(Length::Fill);

    stack![background, overlay].into()
}
