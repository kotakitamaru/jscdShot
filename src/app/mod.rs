pub mod keymap;
pub mod motion;
pub mod palette;
pub mod selection;
pub mod shortcuts;

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use iced::keyboard::Modifiers;
use iced::mouse;
use iced::widget::text_editor;

use crate::annotations::{
    Annotation, AnnotationStore, MAX_STROKE_WIDTH, MIN_STROKE_WIDTH, STROKE_PRESETS, Style,
    ToolKind,
};
use crate::app::keymap::{Action, Keymap, Shortcut};
use crate::app::motion::Motion;
use crate::app::palette::Palette;
use crate::app::selection::{Selection, SelectionHit};
use crate::app::shortcuts::{PointerAction, map_pointer_shortcut};
use crate::capture::MonitorCapture;
use crate::color::{Hsv, Rgba};
use crate::config::Config;
use crate::geometry::{Point, Rect};
use crate::ocr::Progress;
use crate::ocr::pack::Pack;
use crate::platform;
use crate::platform::update::{self, Version};
use crate::render::blur::{BlurPreview, Mosaic};
use crate::render::export;
use crate::save;

const BLUR_PREVIEW_INTERVAL: Duration = Duration::from_millis(16);

#[derive(Debug, Clone)]
pub enum AppEvent {
    PointerDown {
        monitor_idx: usize,
        local: Point,
        button: mouse::Button,
    },
    PointerMoved {
        monitor_idx: usize,
        local: Point,
    },
    PointerUp {
        monitor_idx: usize,
        local: Option<Point>,
        button: mouse::Button,
    },
    NudgeSelection {
        dx: f32,
        dy: f32,
    },
    SelectTool(ToolKind),
    SelectColor(usize),
    /// Selects the color and opens the settings to change it.
    EditColor(usize),
    PickColor(Hsv),
    EditColorCode(String),
    ResetColor,
    EditSaveFolder(String),
    ChooseSaveFolder,
    /// `None` if the dialog was closed without choosing.
    SaveFolderChosen(Result<Option<PathBuf>, String>),
    /// Into the text field that has the keyboard.
    Paste,
    Pasted {
        field: TextField,
        text: Result<String, String>,
    },
    AdjustStrokeWidth(f32),
    CycleStrokeWidth,
    ToggleSketchy,
    ToggleShadow,
    ToggleFilled,
    /// Whether the key for picking windows is held.
    PickWindow(bool),
    TypeText(String),
    DeleteText,
    FinishText,
    Undo,
    Redo,
    ModifiersChanged(Modifiers),
    CopySelection,
    SaveSelection,
    CopyText,
    /// A part of the text inside `area` of the desktop.
    TextProgress {
        area: Rect,
        progress: Progress,
    },
    /// The whole text inside `area`.
    TextRead {
        area: Rect,
        text: Result<String, String>,
    },
    EditReadText(text_editor::Action),
    CopyReadText {
        /// Only the selected part, if there is one.
        selected: bool,
    },
    CutReadText,
    CloseText,
    ToggleSettings,
    OpenTab(SettingsTab),
    Search(String),
    /// Waits for the new shortcut of this action.
    StartRebinding(Action),
    Rebind(Shortcut),
    ResetShortcut(Action),
    AddPack(Pack),
    CancelPack(Pack),
    RemovePack(Pack),
    PackChanged(Pack, PackStatus),
    CheckForUpdate,
    UpdateChecked(Result<Option<Version>, String>),
    InstallUpdate(Version),
    UpdateInstalled {
        version: Version,
        succeeded: bool,
    },
    SkipUpdate(Version),
    /// Stops waiting for a shortcut, clears the search, closes the text, closes the settings or
    /// closes the app, whichever is first.
    Dismiss,
    Cancel,
}

impl AppEvent {
    /// Whether this can happen without the user choosing something.
    fn is_passive(&self) -> bool {
        matches!(
            self,
            AppEvent::PointerMoved { .. }
                | AppEvent::ModifiersChanged(_)
                | AppEvent::PickWindow(false)
                | AppEvent::PackChanged(..)
                | AppEvent::TextProgress { .. }
                | AppEvent::TextRead { .. }
                | AppEvent::UpdateChecked(_)
                | AppEvent::UpdateInstalled { .. }
                | AppEvent::SaveFolderChosen(_)
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextField {
    ColorCode,
    SaveFolder,
    Search,
    ReadText,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SettingsTab {
    #[default]
    General,
    Shortcuts,
    Languages,
}

impl SettingsTab {
    pub const ALL: [Self; 3] = [Self::General, Self::Shortcuts, Self::Languages];

    pub const fn label(self) -> &'static str {
        match self {
            Self::General => "General",
            Self::Shortcuts => "Shortcuts",
            Self::Languages => "Languages",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AppCommand {
    None,
    Paste,
    /// The overlay has to make room for the dialog, and come back with `RaiseOverlay`.
    ChooseSaveFolder,
    RaiseOverlay,
    /// The text inside this area of the desktop.
    ReadText(Rect),
    /// Gives the keyboard to the text that was read.
    FocusReadText,
    AddPack(Pack),
    CancelPack(Pack),
    RemovePack(Pack),
    CheckForUpdate,
    InstallUpdate(Version),
    Exit,
}

/// Shown in place of the size of the selection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Notice {
    CopyFailed,
    NoLanguages,
}

impl Notice {
    pub const fn text(self) -> &'static str {
        match self {
            Self::CopyFailed => "Could not copy",
            Self::NoLanguages => "Add a language in the settings to read text",
        }
    }

    pub const fn is_problem(self) -> bool {
        matches!(self, Self::CopyFailed)
    }
}

/// The text in the selection, which can be changed before it is copied.
pub struct TextPanel {
    pub status: TextStatus,
    pub content: text_editor::Content,
    /// `None` until the lines are found.
    pub progress: Option<Progress>,
    is_edited: bool,
}

impl TextPanel {
    /// Adds only what is new, at the cursor, because the text field scrolls to it.
    fn show(&mut self, text: &str) {
        let shown = self.content.text();
        let new = text.strip_prefix(&shown).unwrap_or_else(|| {
            self.content = text_editor::Content::new();
            text
        });
        if !new.is_empty() {
            let paste = text_editor::Edit::Paste(Arc::new(new.to_string()));
            self.content.perform(text_editor::Action::Edit(paste));
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextStatus {
    Reading,
    Ready,
    Nothing,
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum PackStatus {
    #[default]
    Missing,
    /// From 0 to 1.
    Downloading(f32),
    Canceling,
    Failed,
    Installed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum UpdateStatus {
    #[default]
    Unknown,
    Checking,
    CheckFailed,
    UpToDate,
    Available(Version),
    Skipped(Version),
    Installing(Version),
    Installed(Version),
    InstallFailed(Version),
}

impl UpdateStatus {
    pub fn can_check(self) -> bool {
        !matches!(
            self,
            Self::Checking | Self::Installing(_) | Self::Installed(_)
        )
    }
}

pub struct AppState {
    pub monitors: Vec<MonitorCapture>,
    /// Front to back. Empty if the desktop does not tell where windows are.
    pub windows: Vec<Rect>,
    pub desktop_bounds: Rect,
    pub selection: Selection,
    pub active_tool: ToolKind,
    pub style: Style,
    pub palette: Palette,
    pub annotations: AnnotationStore,
    pub modifiers: Modifiers,
    drag_button: Option<mouse::Button>,
    blur_preview_at: Option<Instant>,
    pub pick_key_held: bool,
    hovered_window: Option<Rect>,
    pub settings_open: bool,
    pub settings_tab: SettingsTab,
    pub search: String,
    packs: [PackStatus; Pack::ALL.len()],
    pub motion: Motion,
    pub keymap: Keymap,
    pub rebinding: Option<Action>,
    /// The action whose key changed because another one took it.
    pub swapped: Option<Action>,
    pub notice: Option<Notice>,
    pub text_panel: Option<TextPanel>,
    pub save_folder: String,
    /// Shown at the save folder.
    pub save_folder_problem: Option<&'static str>,
    is_choosing_folder: bool,
    /// Can only be changed in the config file.
    pub check_updates: bool,
    pub update_status: UpdateStatus,
    pub can_install_updates: bool,
}

impl AppState {
    pub fn new(monitors: Vec<MonitorCapture>) -> Self {
        Self::with_config(monitors, Config::default())
    }

    pub fn with_config(monitors: Vec<MonitorCapture>, config: Config) -> Self {
        let rects: Vec<Rect> = monitors.iter().map(|m| m.logical_rect).collect();
        let desktop_bounds = Rect::union_all(&rects).unwrap_or_default();
        let mut style = Style::default();
        config.apply_to(&mut style);
        Self {
            monitors,
            windows: Vec::new(),
            desktop_bounds,
            selection: Selection::default(),
            active_tool: ToolKind::Select,
            style,
            palette: Palette::new(config.palette, config.color),
            annotations: AnnotationStore::default(),
            modifiers: Modifiers::default(),
            drag_button: None,
            blur_preview_at: None,
            pick_key_held: false,
            hovered_window: None,
            settings_open: false,
            settings_tab: SettingsTab::default(),
            search: String::new(),
            packs: Default::default(),
            motion: Motion::new(ToolKind::Select, config.animations),
            keymap: config.keymap,
            rebinding: None,
            swapped: None,
            notice: None,
            text_panel: None,
            save_folder: config.save_folder,
            save_folder_problem: None,
            is_choosing_folder: false,
            check_updates: config.check_updates,
            update_status: UpdateStatus::default(),
            can_install_updates: false,
        }
    }

    pub fn config(&self) -> Config {
        Config {
            palette: self.palette.colors(),
            keymap: self.keymap,
            save_folder: self.save_folder.clone(),
            check_updates: self.check_updates,
            animations: self.motion.is_enabled,
            ..Config::from_style(&self.style)
        }
    }

    fn assign_key(&mut self, action: Action, shortcut: Shortcut) {
        self.swapped = self.keymap.assign(action, shortcut);
        if self.swapped.is_some() {
            self.motion.flash_swapped_key();
        }
    }

    fn show_settings(&mut self, open: bool) {
        self.settings_open = open;
        self.motion.show_settings(open);
        if open {
            self.open_tab(SettingsTab::General);
        } else {
            self.search.clear();
        }
    }

    fn open_tab(&mut self, tab: SettingsTab) {
        self.settings_tab = tab;
        self.search.clear();
        self.motion.show_tab(tab);
    }

    pub fn pack(&self, pack: Pack) -> PackStatus {
        self.packs[pack as usize]
    }

    pub fn has_language(&self) -> bool {
        self.packs.contains(&PackStatus::Installed)
    }

    fn show_text_panel(&mut self) {
        self.show_settings(false);
        self.text_panel = Some(TextPanel {
            status: TextStatus::Reading,
            content: text_editor::Content::new(),
            progress: None,
            is_edited: false,
        });
        self.motion.show_bars();
    }

    /// The panel that still waits for the text of `area`.
    fn reading_panel(&mut self, area: Rect) -> Option<&mut TextPanel> {
        let is_current = self.selection.rect() == Some(area);
        self.text_panel
            .as_mut()
            .filter(|panel| is_current && panel.status == TextStatus::Reading)
    }

    fn close_text_panel(&mut self) {
        self.text_panel = None;
        self.motion.show_bars();
    }

    fn change_pack(&mut self, pack: Pack, new: PackStatus) {
        let status = &mut self.packs[pack as usize];
        *status = match (*status, new) {
            (PackStatus::Canceling, PackStatus::Downloading(_)) => return,
            (PackStatus::Canceling, PackStatus::Failed) => PackStatus::Missing,
            _ => new,
        };
    }

    pub fn is_pointer_active(&self) -> bool {
        self.selection.is_dragging() || self.annotations.is_drawing()
    }

    pub fn is_picking_window(&self) -> bool {
        self.pick_key_held && !self.windows.is_empty() && !self.is_pointer_active()
    }

    /// The window that a click would select.
    pub fn hovered_window(&self) -> Option<Rect> {
        self.hovered_window.filter(|_| self.is_picking_window())
    }

    fn hover(&mut self, global: Point) {
        self.hovered_window = self
            .windows
            .iter()
            .find(|window| window.contains(global))
            .and_then(|window| window.intersect(&self.desktop_bounds));
    }

    pub fn handle_event(&mut self, event: AppEvent) -> AppCommand {
        if matches!(
            event,
            AppEvent::SelectTool(_)
                | AppEvent::Undo
                | AppEvent::Redo
                | AppEvent::CopySelection
                | AppEvent::SaveSelection
                | AppEvent::CopyText
        ) {
            self.finish_text();
        }
        if !event.is_passive() {
            self.notice = None;
            if !matches!(event, AppEvent::Rebind(_) | AppEvent::Dismiss) {
                self.rebinding = None;
            }
        }

        match event {
            AppEvent::PointerDown {
                monitor_idx,
                local,
                button,
            } => self.pointer_down(monitor_idx, local, button),
            AppEvent::PointerMoved { monitor_idx, local } => {
                self.pointer_moved(monitor_idx, local);
            }
            AppEvent::PointerUp {
                monitor_idx,
                local,
                button,
            } => self.pointer_up(monitor_idx, local, button),
            AppEvent::NudgeSelection { dx, dy } => {
                self.selection.nudge(dx, dy, &self.desktop_bounds);
            }
            AppEvent::SelectTool(tool) => {
                self.active_tool = tool;
                self.motion.show_tool(tool);
            }
            AppEvent::SelectColor(idx) => {
                let color = self.palette.select(idx);
                self.set_color(color);
            }
            AppEvent::EditColor(idx) => {
                let color = self.palette.select(idx);
                self.set_color(color);
                self.show_settings(true);
            }
            AppEvent::PickColor(hsv) => {
                let color = self.palette.pick(hsv);
                self.set_color(color);
            }
            AppEvent::EditColorCode(typed) => {
                if let Some(color) = self.palette.edit_code(&typed) {
                    self.set_color(color);
                }
            }
            AppEvent::EditSaveFolder(typed) => {
                self.save_folder = typed.chars().filter(|c| !c.is_control()).collect();
                self.save_folder_problem = None;
            }
            AppEvent::ChooseSaveFolder => {
                if !self.is_choosing_folder {
                    self.is_choosing_folder = true;
                    return AppCommand::ChooseSaveFolder;
                }
            }
            AppEvent::SaveFolderChosen(result) => {
                self.is_choosing_folder = false;
                match result {
                    Ok(Some(folder)) => {
                        self.save_folder = save::display_folder(&folder);
                        self.save_folder_problem = None;
                    }
                    Ok(None) => {}
                    Err(err) => {
                        eprintln!("jscdShot: {err}");
                        self.save_folder_problem = Some("No folder dialog, type the path");
                    }
                }
                return AppCommand::RaiseOverlay;
            }
            AppEvent::Paste => return AppCommand::Paste,
            AppEvent::Pasted { field, text } => match (field, text) {
                (TextField::ColorCode, Ok(text)) => {
                    return self.handle_event(AppEvent::EditColorCode(text));
                }
                (TextField::SaveFolder, Ok(text)) => {
                    return self.handle_event(AppEvent::EditSaveFolder(text));
                }
                (TextField::Search, Ok(text)) => {
                    return self.handle_event(AppEvent::Search(text));
                }
                (TextField::ReadText, Ok(text)) => {
                    let paste = text_editor::Edit::Paste(Arc::new(text));
                    let paste = text_editor::Action::Edit(paste);
                    return self.handle_event(AppEvent::EditReadText(paste));
                }
                (_, Err(err)) => eprintln!("jscdShot: {err}"),
            },
            AppEvent::ResetColor => {
                if let Some(color) = self.palette.reset() {
                    self.set_color(color);
                }
            }
            AppEvent::AdjustStrokeWidth(delta) => {
                self.set_stroke_width(self.style.stroke_width + delta);
            }
            AppEvent::CycleStrokeWidth => self.set_stroke_width(self.next_stroke_preset()),
            AppEvent::ToggleSketchy => {
                let sketchy = !self.style.sketchy;
                self.restyle(|style| style.sketchy = sketchy);
            }
            AppEvent::ToggleShadow => {
                let shadow = !self.style.shadow;
                self.restyle(|style| style.shadow = shadow);
            }
            AppEvent::ToggleFilled => {
                let filled = !self.style.filled;
                self.restyle(|style| style.filled = filled);
            }
            AppEvent::PickWindow(held) => {
                self.pick_key_held = held;
                if !held {
                    self.hovered_window = None;
                }
            }
            AppEvent::TypeText(typed) => {
                if let Some(content) = self.annotations.active_text_mut() {
                    content.push_str(&typed);
                }
            }
            AppEvent::DeleteText => {
                if let Some(content) = self.annotations.active_text_mut() {
                    content.pop();
                }
            }
            AppEvent::FinishText => {
                self.finish_text();
            }
            AppEvent::Undo => self.annotations.undo(),
            AppEvent::Redo => self.annotations.redo(),
            AppEvent::ModifiersChanged(modifiers) => self.modifiers = modifiers,
            AppEvent::CopySelection => {
                let command = self.export_with(|png| platform::clipboard_wl::copy_png(&png));
                if command == AppCommand::None && self.selection.rect().is_some() {
                    self.notice = Some(Notice::CopyFailed);
                }
                return command;
            }
            AppEvent::CopyText => {
                let Some(area) = self.selection.rect() else {
                    return AppCommand::None;
                };
                if !self.has_language() {
                    self.notice = Some(Notice::NoLanguages);
                } else if self.text_panel.is_none() {
                    self.show_text_panel();
                    return AppCommand::ReadText(area);
                }
            }
            AppEvent::TextProgress { area, progress } => {
                if let Some(panel) = self.reading_panel(area) {
                    panel.show(&progress.text);
                    panel.progress = Some(progress);
                }
            }
            AppEvent::TextRead { area, text } => {
                if let Some(panel) = self.reading_panel(area) {
                    panel.status = match text {
                        Ok(text) if text.is_empty() => TextStatus::Nothing,
                        Ok(text) => {
                            panel.show(&text);
                            TextStatus::Ready
                        }
                        Err(err) => {
                            eprintln!("jscdShot: {err}");
                            TextStatus::Failed
                        }
                    };
                    return AppCommand::FocusReadText;
                }
            }
            AppEvent::EditReadText(action) => {
                if let Some(panel) = &mut self.text_panel
                    && panel.status == TextStatus::Ready
                {
                    panel.is_edited |= action.is_edit();
                    panel.content.perform(action);
                }
            }
            AppEvent::CopyReadText { selected } => {
                if let Some(panel) = &self.text_panel
                    && panel.status == TextStatus::Ready
                    && !panel.content.is_empty()
                {
                    let part = panel.content.selection().filter(|_| selected);
                    if self.copy_text(&part.unwrap_or_else(|| panel.content.text())) {
                        return AppCommand::Exit;
                    }
                }
            }
            AppEvent::CutReadText => {
                if let Some(part) = self.text_panel.as_ref().and_then(|p| p.content.selection())
                    && self.copy_text(&part)
                {
                    let delete = text_editor::Edit::Delete;
                    return self
                        .handle_event(AppEvent::EditReadText(text_editor::Action::Edit(delete)));
                }
            }
            AppEvent::CloseText => self.close_text_panel(),
            AppEvent::SaveSelection => {
                let command = self.export_with(|png| {
                    let path = save::save_png(&save::folder(&self.save_folder)?, &png)?;
                    println!("{}", path.display());
                    platform::notify::notify_saved(&path);
                    Ok(())
                });
                if command == AppCommand::None && self.selection.rect().is_some() {
                    self.show_settings(true);
                    self.save_folder_problem = Some("Cannot save to this folder");
                }
                return command;
            }
            AppEvent::ToggleSettings => {
                self.show_settings(!self.settings_open && self.selection.rect().is_some());
            }
            AppEvent::OpenTab(tab) => self.open_tab(tab),
            AppEvent::Search(typed) => {
                self.search = typed.chars().filter(|c| !c.is_control()).collect();
            }
            AppEvent::StartRebinding(action) => self.rebinding = Some(action),
            AppEvent::Rebind(shortcut) => {
                if let Some(action) = self.rebinding.take() {
                    self.assign_key(action, shortcut);
                }
            }
            AppEvent::ResetShortcut(action) => {
                self.assign_key(action, action.default_shortcut());
            }
            AppEvent::AddPack(pack) => {
                self.change_pack(pack, PackStatus::Downloading(0.0));
                return AppCommand::AddPack(pack);
            }
            AppEvent::CancelPack(pack) => {
                self.change_pack(pack, PackStatus::Canceling);
                return AppCommand::CancelPack(pack);
            }
            AppEvent::RemovePack(pack) => return AppCommand::RemovePack(pack),
            AppEvent::PackChanged(pack, status) => self.change_pack(pack, status),
            AppEvent::CheckForUpdate => {
                if self.update_status.can_check() {
                    self.update_status = UpdateStatus::Checking;
                    return AppCommand::CheckForUpdate;
                }
            }
            AppEvent::UpdateChecked(result) => {
                self.update_status = match result {
                    Ok(Some(version)) => UpdateStatus::Available(version),
                    Ok(None) => UpdateStatus::UpToDate,
                    Err(err) => {
                        eprintln!("jscdShot update error: {err}");
                        UpdateStatus::CheckFailed
                    }
                };
            }
            AppEvent::InstallUpdate(version) => {
                self.update_status = UpdateStatus::Installing(version);
                return AppCommand::InstallUpdate(version);
            }
            AppEvent::UpdateInstalled { version, succeeded } => {
                self.update_status = if succeeded {
                    UpdateStatus::Installed(version)
                } else {
                    UpdateStatus::InstallFailed(version)
                };
            }
            AppEvent::SkipUpdate(version) => {
                self.update_status = UpdateStatus::Skipped(version);
                if let Err(err) = update::skip(version) {
                    eprintln!("jscdShot update error: {err}");
                }
            }
            AppEvent::Dismiss if self.rebinding.is_some() => self.rebinding = None,
            AppEvent::Dismiss if !self.search.is_empty() => self.search.clear(),
            AppEvent::Dismiss if self.text_panel.is_some() => self.close_text_panel(),
            AppEvent::Dismiss if self.settings_open => self.show_settings(false),
            AppEvent::Dismiss | AppEvent::Cancel => return AppCommand::Exit,
        }
        AppCommand::None
    }

    fn pointer_down(&mut self, monitor_idx: usize, local: Point, button: mouse::Button) {
        if let Some(panel) = &self.text_panel {
            // A stray click should not lose what was typed.
            if !panel.is_edited {
                self.close_text_panel();
            }
            return;
        }
        if self.settings_open {
            self.show_settings(false);
            return;
        }
        let Some(action) = map_pointer_shortcut(button, self.modifiers) else {
            return;
        };
        if self.is_pointer_active() {
            return;
        }
        let Some(global) = self.to_global(monitor_idx, local) else {
            return;
        };
        if action == PointerAction::UseTool && self.finish_text() {
            return;
        }
        if button == mouse::Button::Left && self.is_picking_window() {
            self.hover(global);
            if let Some(window) = self.hovered_window.take() {
                self.selection.select(window);
                self.motion.show_bars();
            }
            return;
        }
        self.drag_button = Some(button);

        let has_selection = self.selection.rect().is_some();
        let on_handle = matches!(self.selection.hit_test(global), SelectionHit::Handle(_));
        let can_draw = has_selection && !on_handle && self.active_tool.is_drawing();
        match action {
            PointerAction::ResizeSelection => {
                self.selection.begin_resize(global, &self.desktop_bounds);
            }
            PointerAction::MoveSelection if has_selection => {
                self.selection.begin_move(global, &self.desktop_bounds);
            }
            PointerAction::UseTool if can_draw => {
                self.annotations
                    .begin_draw(self.active_tool, global, self.style);
            }
            _ => self.selection.begin_drag(global, &self.desktop_bounds),
        }
    }

    fn pointer_moved(&mut self, monitor_idx: usize, local: Point) {
        let Some(global) = self.to_global(monitor_idx, local) else {
            return;
        };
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
        } else if self.is_picking_window() {
            self.hover(global);
        }
    }

    fn pointer_up(&mut self, monitor_idx: usize, local: Option<Point>, button: mouse::Button) {
        if self.drag_button != Some(button) {
            return;
        }
        self.drag_button = None;
        let global = local.and_then(|local| self.to_global(monitor_idx, local));

        if self.selection.is_dragging() {
            self.selection.finish_drag(global, &self.desktop_bounds);
            self.motion.show_bars();
        } else if self.annotations.is_drawing() {
            if let Some(end) = global {
                self.annotations.update_draw(end, self.modifiers.shift());
            }
            self.refresh_blur_preview();
            self.annotations.finish_draw();
        }
    }

    fn to_global(&self, monitor_idx: usize, local: Point) -> Option<Point> {
        let monitor = self.monitors.get(monitor_idx)?;
        Some(
            self.desktop_bounds
                .clamp_point(monitor.local_to_global(local)),
        )
    }

    /// Changes the style of new annotations and of the one being drawn.
    fn restyle(&mut self, change: impl Fn(&mut Style)) {
        change(&mut self.style);
        if let Some(annotation) = self.annotations.active_mut() {
            change(annotation.style_mut());
        }
    }

    fn set_color(&mut self, color: Rgba) {
        self.restyle(|style| style.color = color);
    }

    fn set_stroke_width(&mut self, width: f32) {
        let width = width.clamp(MIN_STROKE_WIDTH, MAX_STROKE_WIDTH);
        self.restyle(|style| style.stroke_width = width);
        self.refresh_blur_preview();
    }

    fn next_stroke_preset(&self) -> f32 {
        STROKE_PRESETS
            .into_iter()
            .find(|&preset| preset > self.style.stroke_width + 0.5)
            .unwrap_or(STROKE_PRESETS[0])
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
        self.annotations.finish_draw();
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

    fn copy_text(&mut self, text: &str) -> bool {
        let result = platform::clipboard_wl::copy_text(text);
        if let Err(err) = &result {
            eprintln!("jscdShot: {err}");
            self.notice = Some(Notice::CopyFailed);
        }
        result.is_ok()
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
}
