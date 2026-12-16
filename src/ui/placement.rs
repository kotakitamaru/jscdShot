use crate::app::AppState;
use crate::geometry::{Point, Rect};

const GAP: f32 = 12.0;
const MARGIN: f32 = 10.0;

/// Monitor index and local position of the tools bar: below the selection, else above it, else
/// inside its bottom edge. Hidden while the selection is being dragged.
pub fn tools_bar(state: &AppState, width: f32, height: f32) -> Option<(usize, Point)> {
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
    Some((monitor_idx, Point::new(x, y)))
}

/// Like `tools_bar`, but right of the selection, else left, else inside its right edge.
pub fn style_bar(state: &AppState, width: f32, height: f32) -> Option<(usize, Point)> {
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
    Some((monitor_idx, Point::new(x, y)))
}

/// Index of the monitor that shows the selection size label.
pub fn size_label_monitor(state: &AppState) -> Option<usize> {
    let selection = state.selection.rect()?;
    monitor_at(state, selection, Point::new(selection.x, selection.y))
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
