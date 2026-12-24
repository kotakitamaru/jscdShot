use iced::Size;

use crate::app::AppState;
use crate::geometry::{Point, Rect};

const GAP: f32 = 12.0;
const MARGIN: f32 = 10.0;
const LABEL_GAP: f32 = 8.0;

/// Monitor index and local area of the tools bar: below the selection, else above it, else
/// inside its bottom edge. Hidden while the selection is being dragged.
pub fn tools_bar(state: &AppState, width: f32, height: f32) -> Option<(usize, Rect)> {
    let selection = settled_selection(state)?;
    let bottom_center = Point::new(selection.center_x(), selection.bottom() - 1.0);
    let (monitor_idx, monitor, visible) = anchor(state, selection, bottom_center)?;

    let below = visible.bottom() + GAP;
    let above = visible.y - height - GAP;
    let y = if below + height + MARGIN <= monitor.height {
        below
    } else if above >= MARGIN {
        above
    } else {
        clamp_to(monitor.height, height, visible.bottom() - height - MARGIN)
    };
    let x = clamp_to(monitor.width, width, visible.center_x() - width * 0.5);
    Some((monitor_idx, Rect::new(x, y, width, height)))
}

/// Like `tools_bar`, but only as tall as fits beside the selection.
pub fn text_panel(
    state: &AppState,
    width: f32,
    least_height: f32,
    height: f32,
) -> Option<(usize, Rect)> {
    let (_, place) = tools_bar(state, width, least_height)?;
    let selection = settled_selection(state)?;
    let bottom_center = Point::new(selection.center_x(), selection.bottom() - 1.0);
    let (_, monitor, visible) = anchor(state, selection, bottom_center)?;
    let room = if place.y > visible.bottom() {
        monitor.height - place.y - MARGIN
    } else if place.bottom() < visible.y {
        place.bottom() - MARGIN
    } else {
        least_height
    };
    tools_bar(state, width, height.min(room).max(least_height))
}

/// Like `tools_bar`, but right of the selection, else left, else inside its right edge. Moves away
/// from the tools bar.
pub fn style_bar(
    state: &AppState,
    width: f32,
    height: f32,
    tools: Option<(usize, Rect)>,
) -> Option<(usize, Rect)> {
    let selection = settled_selection(state)?;
    let right_center = Point::new(selection.right() - 1.0, selection.center_y());
    let (monitor_idx, monitor, visible) = anchor(state, selection, right_center)?;

    let right = visible.right() + GAP;
    let left = visible.x - width - GAP;
    let x = if right + width + MARGIN <= monitor.width {
        right
    } else if left >= MARGIN {
        left
    } else {
        clamp_to(monitor.width, width, visible.right() - width - MARGIN)
    };
    let y = clamp_to(monitor.height, height, visible.center_y() - height * 0.5);
    let bar = Rect::new(x, y, width, height);
    let bar = match tools {
        Some((tools_idx, tools)) if tools_idx == monitor_idx => move_clear(bar, tools, monitor),
        _ => bar,
    };
    Some((monitor_idx, bar))
}

/// Monitor index and area of the style bar grown into the settings pane, and whether it grew to the
/// left. It grows away from the selection, or over it if there is no room.
pub fn settings_pane(
    state: &AppState,
    bar: Size,
    pane: Size,
    tools: Option<(usize, Rect)>,
) -> Option<(usize, Rect, bool)> {
    let (monitor_idx, bar) = style_bar(state, bar.width, bar.height, tools)?;
    let monitor = state.monitors[monitor_idx].logical_rect;
    let selection = settled_selection(state)?.to_local(&monitor);

    let left = bar.right() - pane.width;
    let fits_right = bar.x + pane.width + MARGIN <= monitor.width;
    let fits_left = left >= MARGIN;
    let grows_left = if bar.center_x() < selection.center_x() {
        fits_left || !fits_right
    } else {
        fits_left && !fits_right
    };
    let x = if grows_left { left } else { bar.x };
    let area = Rect::new(
        clamp_to(monitor.width, pane.width, x),
        clamp_to(monitor.height, pane.height, bar.y),
        pane.width,
        pane.height,
    );
    let area = match tools {
        Some((tools_idx, tools)) if tools_idx == monitor_idx => move_clear(area, tools, monitor),
        _ => area,
    };
    Some((monitor_idx, area, grows_left))
}

/// Moves `bar` up or down until it is clear of `tools`, whichever is closer. Without room for
/// either, puts it beside `tools`.
fn move_clear(bar: Rect, tools: Rect, monitor: Rect) -> Rect {
    let left = tools.x - GAP - bar.width;
    let right = tools.right() + GAP;
    let above = tools.y - GAP - bar.height;
    let below = tools.bottom() + GAP;
    let is_clear = bar.x <= left || bar.x >= right || bar.y <= above || bar.y >= below;
    if is_clear {
        return bar;
    }

    let distance = |y: &f32| (y - bar.y).abs();
    let vertical = [above, below]
        .into_iter()
        .filter(|y| *y >= MARGIN && y + bar.height + MARGIN <= monitor.height)
        .min_by(|a, b| distance(a).total_cmp(&distance(b)));
    let (x, y) = match vertical {
        Some(y) => (bar.x, y),
        None if right + bar.width + MARGIN <= monitor.width => (right, bar.y),
        None => (left.max(MARGIN), bar.y),
    };
    Rect::new(x, y, bar.width, bar.height)
}

/// Monitor index and local area of the selection size label: the first place clear of the bars out
/// of above the selection, inside it if it fits, around it and around the bars.
pub fn size_label(
    state: &AppState,
    width: f32,
    height: f32,
    bars: &[(usize, Rect)],
) -> Option<(usize, Rect)> {
    let selection = state.selection.rect()?;
    let monitor_idx = monitor_at(state, selection, Point::new(selection.x, selection.y))?;
    let monitor = state.monitors[monitor_idx].logical_rect;
    let local = selection.to_local(&monitor);
    let bars: Vec<Rect> = bars
        .iter()
        .filter(|(idx, _)| *idx == monitor_idx)
        .map(|(_, bar)| *bar)
        .collect();

    let at = |x: f32, y: f32| {
        let x = x.clamp(
            LABEL_GAP,
            (monitor.width - width - LABEL_GAP).max(LABEL_GAP),
        );
        Rect::new(x, y, width, height)
    };
    let above = |area: &Rect| at(area.x, area.y - height - LABEL_GAP);
    let around = |area: &Rect| {
        [
            above(area),
            at(area.x - width - LABEL_GAP, area.y),
            at(area.right() + LABEL_GAP, area.y),
            at(area.x, area.bottom() + LABEL_GAP),
        ]
    };
    let inside_y = clamp_to(monitor.height, height, local.y + LABEL_GAP);
    let inside = at(local.x, inside_y);
    let fits_inside = inside.right() <= local.right() && inside.bottom() <= local.bottom();
    let place = std::iter::once(above(&local))
        .chain(fits_inside.then_some(inside))
        .chain(around(&local))
        .chain(bars.iter().flat_map(around))
        .find(|place| {
            place.y >= LABEL_GAP
                && place.bottom() + LABEL_GAP <= monitor.height
                && bars.iter().all(|bar| place.intersect(bar).is_none())
        });
    Some((monitor_idx, place.unwrap_or(inside)))
}

fn settled_selection(state: &AppState) -> Option<Rect> {
    state
        .selection
        .rect()
        .filter(|_| !state.selection.is_dragging())
}

/// The monitor at `point` and the part of the selection visible on it, in local coordinates.
fn anchor(state: &AppState, selection: Rect, point: Point) -> Option<(usize, Rect, Rect)> {
    let monitor_idx = monitor_at(state, selection, point)?;
    let monitor = state.monitors[monitor_idx].logical_rect;
    let visible = selection.intersect(&monitor)?.to_local(&monitor);
    Some((monitor_idx, monitor, visible))
}

/// Monitors can leave gaps in the desktop, so this falls back to the one showing most of the
/// selection.
fn monitor_at(state: &AppState, selection: Rect, point: Point) -> Option<usize> {
    let monitors = || state.monitors.iter().map(|m| m.logical_rect).enumerate();
    let overlap = |monitor: Rect| {
        selection
            .intersect(&monitor)
            .map(|shared| shared.width * shared.height)
    };
    monitors()
        .find(|(_, monitor)| monitor.contains(point))
        .or_else(|| {
            monitors()
                .filter(|(_, monitor)| overlap(*monitor).is_some())
                .max_by(|(_, a), (_, b)| overlap(*a).partial_cmp(&overlap(*b)).unwrap())
        })
        .map(|(idx, _)| idx)
}

fn clamp_to(available: f32, size: f32, position: f32) -> f32 {
    position.clamp(MARGIN, (available - size - MARGIN).max(MARGIN))
}
