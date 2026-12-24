pub mod canvas;
pub mod icons;
mod picker;
pub mod placement;
pub mod settings;
pub mod text_panel;
mod theme;
pub mod toolbar;

use iced::widget::{canvas as iced_canvas, column, image as iced_image, row, space, stack};
use iced::{ContentFit, Element, Length};

use crate::app::{AppEvent, AppState};
use crate::geometry::Rect;
use crate::ui::canvas::{ImageCanvas, OverlayCanvas, SIZE_LABEL_HEIGHT, size_label_width};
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

    let tools_bar = placement::tools_bar(state, TOOLS_BAR_WIDTH, TOOLS_BAR_HEIGHT);
    let panel = state.text_panel.as_ref();
    let settings = settings::place(state, tools_bar).filter(|_| panel.is_none());
    // On small screens the settings can leave no room for the tools bar.
    let tools_bar = tools_bar.filter(|(tools_idx, tools)| {
        settings.is_none_or(|(idx, pane, _)| idx != *tools_idx || pane.intersect(tools).is_none())
    });
    let tools_bar = match panel {
        Some(panel) => text_panel::place(state, panel),
        None => tools_bar,
    };
    let parts = state.motion.style_parts();
    let height = style_bar_height(parts);
    let closed_bar = placement::style_bar(state, STYLE_BAR_WIDTH, height, tools_bar);
    let style_bar = match (closed_bar, settings) {
        _ if panel.is_some() => None,
        (Some((_, bar)), Some((idx, pane, _))) => {
            Some((idx, bar.towards(&pane, state.motion.settings())))
        }
        _ => closed_bar,
    };
    let bars: Vec<(usize, Rect)> = tools_bar.into_iter().chain(style_bar).collect();
    let size_label = state.selection.rect().and_then(|selection| {
        let width = size_label_width(selection, state.notice);
        placement::size_label(state, width, SIZE_LABEL_HEIGHT, &bars)
    });
    let on_this_monitor = |placed: Option<(usize, Rect)>| {
        placed
            .filter(|(idx, _)| *idx == monitor_idx)
            .map(|(_, area)| area)
    };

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
        size_label: on_this_monitor(size_label),
        notice: state.notice,
        panel_open: state.settings_open || panel.is_some(),
        map_event,
    })
    .width(Length::Fill)
    .height(Length::Fill);

    let mut layers: Vec<Element<'a, Message>> =
        vec![background.into(), images.into(), overlay.into()];

    let selection = state.selection.rect().unwrap_or_default();
    let selection = selection.to_local(&monitor.logical_rect);
    let shown = state.motion.bars();
    if let Some(area) = on_this_monitor(tools_bar) {
        let above = area.center_y() < selection.center_y();
        let shown = area.unrolled_down(shown, above);
        let content = match panel {
            Some(panel) => text_panel::view(panel, area, shown, above, map_event),
            None => view_tools_bar(state, shown, above, map_event),
        };
        layers.push(at(shown, content));
    }
    if let Some(area) = on_this_monitor(style_bar) {
        let on_left = area.center_x() < selection.center_x();
        let area = area.unrolled_right(shown, on_left);
        let content = match settings {
            Some((_, _, grows_left)) => settings::view(state, area, grows_left, map_event),
            None => view_style_bar(state, parts, area, on_left, map_event),
        };
        layers.push(at(area, content));
    }

    stack(layers).into()
}

fn at<'a, Message: 'a>(area: Rect, content: Element<'a, Message>) -> Element<'a, Message> {
    column![
        space().height(Length::Fixed(area.y)),
        row![space().width(Length::Fixed(area.x)), content],
    ]
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}
