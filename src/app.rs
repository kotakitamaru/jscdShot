use std::time::{Duration, Instant};

use iced::keyboard::Modifiers;
use iced::mouse;

use crate::annotations::{
    Annotation, AnnotationStore, MAX_STROKE_WIDTH, MIN_STROKE_WIDTH, Style, ToolKind,
};
use crate::blur::{BlurPreview, Mosaic};
use crate::capture::MonitorCapture;
use crate::export;
use crate::geometry::{Point, Rect};
use crate::platform;
use crate::save;
use crate::selection::{Selection, SelectionHit};
use crate::shortcuts::{PointerAction, map_pointer_shortcut};

const BLUR_PREVIEW_INTERVAL: Duration = Duration::from_millis(16);

#[derive(Debug, Clone)]
pub enum AppEvent {
    PointerDown {
        monitor_idx: usize,
        local: Point,
        button: mouse::Button,
    },
    PointerMoved { monitor_idx: usize, local: Point },
    PointerUp {
        monitor_idx: usize,
        local: Option<Point>,
        button: mouse::Button,
    },
    SelectTool(ToolKind),
    SetColor([u8; 4]),
    SetStrokeWidth(f32),
    AdjustStrokeWidth(f32),
    CycleStrokeWidth,
    ToggleSketchy,
    TypeText(String),
    DeleteText,
    FinishText,
    Undo,
    Redo,
    ModifiersChanged(Modifiers),
    CopySelection,
    SaveSelection,
    Cancel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppCommand {
    None,
    Exit,
}

pub struct AppState {
    pub monitors: Vec<MonitorCapture>,
    pub desktop_bounds: Rect,
    pub selection: Selection,
    pub active_tool: ToolKind,
    pub style: Style,
    pub annotations: AnnotationStore,
    pub modifiers: Modifiers,
    drag_button: Option<mouse::Button>,
    blur_preview_at: Option<Instant>,
}

impl AppState {
    pub fn new(monitors: Vec<MonitorCapture>) -> Self {
        let rects: Vec<Rect> = monitors.iter().map(|m| m.logical_rect).collect();
        let desktop_bounds = Rect::union_all(&rects).unwrap_or_default();
        Self {
            monitors,
            desktop_bounds,
            selection: Selection::default(),
            active_tool: ToolKind::Select,
            style: Style::default(),
            annotations: AnnotationStore::default(),
            modifiers: Modifiers::default(),
            drag_button: None,
            blur_preview_at: None,
        }
    }

    pub fn is_pointer_active(&self) -> bool {
        self.selection.is_dragging() || self.annotations.is_drawing()
    }

    pub fn handle_event(&mut self, event: AppEvent) -> AppCommand {
        if matches!(
            event,
            AppEvent::SelectTool(_)
                | AppEvent::Undo
                | AppEvent::Redo
                | AppEvent::CopySelection
                | AppEvent::SaveSelection
        ) {
            self.finish_text();
        }

        match event {
            AppEvent::PointerDown {
                monitor_idx,
                local,
                button,
            } => {
                let Some(action) = map_pointer_shortcut(button, self.modifiers) else {
                    return AppCommand::None;
                };
                if self.is_pointer_active() {
                    return AppCommand::None;
                }
                let Some(mon) = self.monitors.get(monitor_idx) else {
                    return AppCommand::None;
                };
                let global = self
                    .desktop_bounds
                    .clamp_point(mon.local_to_global(local));

                if action == PointerAction::UseTool && self.finish_text() {
                    return AppCommand::None;
                }
                self.drag_button = Some(button);

                if action == PointerAction::ResizeSelection {
                    self.selection.begin_resize(global, &self.desktop_bounds);
                    return AppCommand::None;
                }
                if self.selection.rect().is_none() {
                    self.selection
                        .begin_drag(global, true, &self.desktop_bounds);
                    return AppCommand::None;
                }
                if action == PointerAction::MoveSelection {
                    self.selection.begin_move(global, &self.desktop_bounds);
                    return AppCommand::None;
                }

                match self.selection.hit_test(global) {
                    SelectionHit::Handle(_) => {
                        self.selection
                            .begin_drag(global, false, &self.desktop_bounds);
                    }
                    SelectionHit::Inside | SelectionHit::Outside
                        if self.active_tool.is_drawing() =>
                    {
                        self.annotations
                            .begin_draw(self.active_tool, global, self.style);
                    }
                    SelectionHit::Inside => {
                        self.selection
                            .begin_drag(global, true, &self.desktop_bounds);
                    }
                    SelectionHit::Outside => {}
                }
                AppCommand::None
            }
            AppEvent::PointerMoved { monitor_idx, local } => {
                let Some(mon) = self.monitors.get(monitor_idx) else {
                    return AppCommand::None;
                };
                let global = self
                    .desktop_bounds
                    .clamp_point(mon.local_to_global(local));

                if self.selection.is_dragging() {
                    self.selection.update_drag(global, &self.desktop_bounds);
                } else if self.annotations.is_drawing() {
                    self.annotations.update_draw(global, self.modifiers.shift());
                    if self
                        .blur_preview_at
                        .is_none_or(|at| at.elapsed() >= BLUR_PREVIEW_INTERVAL)
                    {
                        self.refresh_blur_preview();
                    }
                }
                AppCommand::None
            }
            AppEvent::PointerUp {
                monitor_idx,
                local,
                button,
            } => {
                if self.drag_button != Some(button) {
                    return AppCommand::None;
                }
                self.drag_button = None;
                let global = local.and_then(|p| {
                    self.monitors.get(monitor_idx).map(|mon| {
                        self.desktop_bounds
                            .clamp_point(mon.local_to_global(p))
                    })
                });

                if self.selection.is_dragging() {
                    self.selection.finish_drag(global, &self.desktop_bounds);
                } else if self.annotations.is_drawing() {
                    if let Some(end) = global {
                        self.annotations.update_draw(end, self.modifiers.shift());
                    }
                    self.refresh_blur_preview();
                    self.annotations.finish_draw(None, self.modifiers.shift());
                }
                AppCommand::None
            }
            AppEvent::SelectTool(tool) => {
                self.active_tool = tool;
                AppCommand::None
            }
            AppEvent::SetColor(color) => {
                self.style.color = color;
                self.annotations.set_active_color(color);
                AppCommand::None
            }
            AppEvent::SetStrokeWidth(width) => {
                self.style.stroke_width = width.clamp(MIN_STROKE_WIDTH, MAX_STROKE_WIDTH);
                self.annotations
                    .set_active_stroke_width(self.style.stroke_width);
                self.refresh_blur_preview();
                AppCommand::None
            }
            AppEvent::AdjustStrokeWidth(delta) => {
                self.style.stroke_width =
                    (self.style.stroke_width + delta).clamp(MIN_STROKE_WIDTH, MAX_STROKE_WIDTH);
                self.annotations
                    .set_active_stroke_width(self.style.stroke_width);
                self.refresh_blur_preview();
                AppCommand::None
            }
            AppEvent::CycleStrokeWidth => {
                self.cycle_stroke_preset();
                AppCommand::None
            }
            AppEvent::ToggleSketchy => {
                self.style.sketchy = !self.style.sketchy;
                self.annotations.set_active_sketchy(self.style.sketchy);
                AppCommand::None
            }
            AppEvent::TypeText(typed) => {
                if let Some(content) = self.annotations.active_text_mut() {
                    content.push_str(&typed);
                }
                AppCommand::None
            }
            AppEvent::DeleteText => {
                if let Some(content) = self.annotations.active_text_mut() {
                    content.pop();
                }
                AppCommand::None
            }
            AppEvent::FinishText => {
                self.finish_text();
                AppCommand::None
            }
            AppEvent::Undo => {
                self.annotations.undo();
                AppCommand::None
            }
            AppEvent::Redo => {
                self.annotations.redo();
                AppCommand::None
            }
            AppEvent::ModifiersChanged(modifiers) => {
                self.modifiers = modifiers;
                AppCommand::None
            }
            AppEvent::CopySelection => {
                self.export_with(|png| platform::clipboard_wl::copy_png(&png))
            }
            AppEvent::SaveSelection => self.export_with(|png| {
                let path = save::save_png(&save::screenshots_dir()?, &png)?;
                println!("{}", path.display());
                platform::notify::notify_saved(&path);
                Ok(())
            }),
            AppEvent::Cancel => AppCommand::Exit,
        }
    }

    /// Returns whether there was any text to keep.
    fn finish_text(&mut self) -> bool {
        if !self.annotations.is_editing_text() {
            return false;
        }
        let has_content = self
            .annotations
            .active()
            .is_some_and(Annotation::is_meaningful);
        self.annotations.finish_draw(None, false);
        has_content
    }

    fn refresh_blur_preview(&mut self) {
        if let Some(Annotation::Blur {
            rect,
            style,
            preview,
        }) = self.annotations.active_mut()
        {
            *preview =
                Mosaic::new(&self.monitors, *rect, style.stroke_width).map(BlurPreview::from);
            self.blur_preview_at = Some(Instant::now());
        }
    }

    fn export_with(&self, output: impl FnOnce(Vec<u8>) -> Result<(), String>) -> AppCommand {
        let Some(sel) = self.selection.rect() else {
            return AppCommand::None;
        };
        match export::export_selection_png(&self.monitors, sel, self.annotations.committed())
            .and_then(output)
        {
            Ok(()) => AppCommand::Exit,
            Err(err) => {
                eprintln!("jscdShot export error: {err}");
                AppCommand::None
            }
        }
    }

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
        self.largest_overlap_monitor(sel)
    }

    pub fn cycle_stroke_preset(&mut self) {
        let presets = crate::annotations::STROKE_PRESETS;
        let next = presets
            .iter()
            .copied()
            .find(|&p| p > self.style.stroke_width + 0.5)
            .unwrap_or(presets[0]);
        self.style.stroke_width = next;
        self.annotations
            .set_active_stroke_width(self.style.stroke_width);
    }

    pub fn tools_bar_placement(&self, bar_w: f32, bar_h: f32) -> Option<(usize, Point)> {
        if self.selection.is_dragging() {
            return None;
        }
        let sel = self.selection.rect()?;

        let bottom_center = Point::new(sel.center_x(), sel.bottom() - 1.0);
        let mon_idx = self
            .monitors
            .iter()
            .position(|m| m.logical_rect.contains(bottom_center))
            .or_else(|| self.largest_overlap_monitor(sel))?;

        let mon_rect = self.monitors[mon_idx].logical_rect;
        let visible = sel.intersect(&mon_rect)?.to_local(&mon_rect);

        let gap = 12.0;
        let margin = 10.0;

        let desired_x = visible.center_x() - bar_w * 0.5;
        let max_x = (mon_rect.width - bar_w - margin).max(margin);
        let x = desired_x.clamp(margin, max_x);

        let below_y = visible.bottom() + gap;
        let above_y = visible.y - bar_h - gap;
        let y = if below_y + bar_h + margin <= mon_rect.height {
            below_y
        } else if above_y >= margin {
            above_y
        } else {
            (visible.bottom() - bar_h - margin)
                .clamp(margin, (mon_rect.height - bar_h - margin).max(margin))
        };

        Some((mon_idx, Point::new(x, y)))
    }

    pub fn style_bar_placement(&self, bar_w: f32, bar_h: f32) -> Option<(usize, Point)> {
        if self.selection.is_dragging() {
            return None;
        }
        let sel = self.selection.rect()?;

        let right_mid = Point::new(sel.right() - 1.0, sel.center_y());
        let mon_idx = self
            .monitors
            .iter()
            .position(|m| m.logical_rect.contains(right_mid))
            .or_else(|| self.largest_overlap_monitor(sel))?;

        let mon_rect = self.monitors[mon_idx].logical_rect;
        let visible = sel.intersect(&mon_rect)?.to_local(&mon_rect);

        let gap = 12.0;
        let margin = 10.0;

        let right_x = visible.right() + gap;
        let left_x = visible.x - bar_w - gap;
        let x = if right_x + bar_w + margin <= mon_rect.width {
            right_x
        } else if left_x >= margin {
            left_x
        } else {
            (visible.right() - bar_w - margin)
                .clamp(margin, (mon_rect.width - bar_w - margin).max(margin))
        };

        let desired_y = visible.center_y() - bar_h * 0.5;
        let max_y = (mon_rect.height - bar_h - margin).max(margin);
        let y = desired_y.clamp(margin, max_y);

        Some((mon_idx, Point::new(x, y)))
    }

    fn largest_overlap_monitor(&self, sel: Rect) -> Option<usize> {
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
