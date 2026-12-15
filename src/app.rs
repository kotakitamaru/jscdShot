use crate::export;
use crate::geometry::{Point, Rect};
use crate::platform::{self, MonitorCapture};
use crate::selection::Selection;

/// Platform-agnostic UI events produced by the overlay canvas / keyboard.
#[derive(Debug, Clone)]
pub enum AppEvent {
    PointerDown { monitor_idx: usize, local: Point },
    PointerMoved { monitor_idx: usize, local: Point },
    PointerUp { monitor_idx: usize, local: Option<Point> },
    CopySelection,
    Cancel,
}

/// Commands requested by `AppState` for the windowing shell to execute.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppCommand {
    None,
    Exit,
}

/// Core platform-agnostic application state.
pub struct AppState {
    pub monitors: Vec<MonitorCapture>,
    pub desktop_bounds: Rect,
    pub selection: Selection,
}

impl AppState {
    pub fn new(monitors: Vec<MonitorCapture>) -> Self {
        let rects: Vec<Rect> = monitors.iter().map(|m| m.logical_rect).collect();
        let desktop_bounds = Rect::union_all(&rects).unwrap_or_default();
        Self {
            monitors,
            desktop_bounds,
            selection: Selection::default(),
        }
    }

    pub fn handle_event(&mut self, event: AppEvent) -> AppCommand {
        match event {
            AppEvent::PointerDown { monitor_idx, local } => {
                if let Some(mon) = self.monitors.get(monitor_idx) {
                    let global = mon.local_to_global(local);
                    self.selection
                        .begin_drag(global, true, &self.desktop_bounds);
                }
                AppCommand::None
            }
            AppEvent::PointerMoved { monitor_idx, local } => {
                if let Some(mon) = self.monitors.get(monitor_idx) {
                    let global = mon.local_to_global(local);
                    self.selection.update_drag(global, &self.desktop_bounds);
                }
                AppCommand::None
            }
            AppEvent::PointerUp { monitor_idx, local } => {
                let global = local.and_then(|p| {
                    self.monitors
                        .get(monitor_idx)
                        .map(|mon| mon.local_to_global(p))
                });
                self.selection.finish_drag(global, &self.desktop_bounds);
                AppCommand::None
            }
            AppEvent::CopySelection => {
                if let Some(sel) = self.selection.rect() {
                    match export::export_selection_png(&self.monitors, sel)
                        .and_then(|png| platform::copy_png(&png))
                    {
                        Ok(()) => return AppCommand::Exit,
                        Err(err) => eprintln!("jscdShot copy error: {err}"),
                    }
                }
                AppCommand::None
            }
            AppEvent::Cancel => AppCommand::Exit,
        }
    }

    /// Returns the monitor index that should display the selection size badge
    /// (the monitor containing the selection's top-left corner, or the largest overlap).
    pub fn badge_monitor_index(&self) -> Option<usize> {
        let sel = self.selection.rect()?;
        let top_left = Point::new(sel.x, sel.y);
        if let Some(idx) = self
            .monitors
            .iter()
            .position(|m| m.logical_rect.contains(top_left))
        {
            return Some(idx);
        }
        self.monitors
            .iter()
            .enumerate()
            .filter_map(|(i, m)| {
                sel.intersect(&m.logical_rect)
                    .map(|inter| (i, inter.width * inter.height))
            })
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i)
    }
}
