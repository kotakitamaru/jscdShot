pub mod canvas;
pub mod icons;
pub mod placement;
mod theme;
pub mod toolbar;

use iced::widget::{canvas as iced_canvas, column, image as iced_image, row, space, stack};
use iced::{ContentFit, Element, Length};

use crate::app::{AppEvent, AppState};
use crate::geometry::{Point, Rect};
use crate::ui::canvas::{ImageCanvas, OverlayCanvas};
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
    let show_size_label = placement::size_label_monitor(state) == Some(monitor_idx);

    let background = iced_image::Image::new(image_handle)
        .width(Length::Fill)
        .height(Length::Fill)
        .content_fit(ContentFit::Fill);

    let images = iced_canvas(ImageCanvas {
        monitor,
        annotations: &state.annotations,
    })
    .width(Length::Fill)
    .height(Length::Fill);

    let overlay = iced_canvas(OverlayCanvas {
        monitor_idx,
        monitor,
        selection: &state.selection,
        hovered_window: state.hovered_window(),
        picking_window: state.is_picking_window(),
        annotations: &state.annotations,
        active_tool: state.active_tool,
        pointer_active: state.is_pointer_active(),
        modifiers: state.modifiers,
        show_size_label,
        map_event,
    })
    .width(Length::Fill)
    .height(Length::Fill);

    let mut layers: Vec<Element<'a, Message>> =
        vec![background.into(), images.into(), overlay.into()];

    let tools_bar = placement::tools_bar(state, TOOLS_BAR_WIDTH, TOOLS_BAR_HEIGHT);
    if let Some((bar_monitor, position)) = tools_bar
        && bar_monitor == monitor_idx
    {
        layers.push(at(position, view_tools_bar(state, map_event)));
    }
    let tools_area = tools_bar.map(|(idx, at)| {
        (
            idx,
            Rect::new(at.x, at.y, TOOLS_BAR_WIDTH, TOOLS_BAR_HEIGHT),
        )
    });

    if let Some(height) = style_bar_height(state.active_tool)
        && let Some((bar_monitor, position)) =
            placement::style_bar(state, STYLE_BAR_WIDTH, height, tools_area)
        && bar_monitor == monitor_idx
    {
        layers.push(at(position, view_style_bar(state, map_event)));
    }

    stack(layers).into()
}

fn at<'a, Message: 'a>(position: Point, content: Element<'a, Message>) -> Element<'a, Message> {
    column![
        space().height(Length::Fixed(position.y)),
        row![space().width(Length::Fixed(position.x)), content],
    ]
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}
