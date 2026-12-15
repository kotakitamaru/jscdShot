use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Duration;

use iced::keyboard::key::{Code, Named, Physical};
use iced::keyboard::{self, Key, Modifiers};
use iced::widget::image as iced_image;
use iced::{Color, Element, Event, Subscription, Task, window};
use iced_exwlshell::reexport::{
    Anchor, KeyboardInteractivity, Layer, LayerSize, NewLayerShellSettings, OutputOption,
};
use iced_exwlshell::settings::{ExWlSettings, LayerShellSettings, StartMode};
use iced_exwlshell::to_exwlshell_message;

use crate::annotations::ToolKind;
use crate::app::{AppCommand, AppEvent, AppState};
use crate::platform::MonitorCapture;
use crate::ui;

const NAMESPACE: &str = "jscdShot";

struct SurfaceSlot {
    window_id: window::Id,
    image_handle: iced_image::Handle,
    allocation: Option<iced_image::Allocation>,
    allocate_started: bool,
}

struct ShellState {
    app: AppState,
    surfaces: Vec<SurfaceSlot>,
    window_to_monitor: HashMap<window::Id, usize>,
}

#[to_exwlshell_message]
#[derive(Debug, Clone)]
enum Message {
    WindowOpened(window::Id),
    ImageAllocated {
        monitor_idx: usize,
        result: Result<iced_image::Allocation, iced_image::Error>,
    },
    PollImages,
    App(AppEvent),
    KeyPressed {
        key: Key,
        physical_key: Physical,
        modifiers: Modifiers,
    },
    WindowClosed(window::Id),
}

pub fn run_overlay(monitors: Vec<MonitorCapture>) -> Result<(), String> {
    iced_exwlshell::disable_clipboard();

    let initial_monitors = Mutex::new(Some(monitors));

    let wl_settings = ExWlSettings {
        layer_settings: LayerShellSettings {
            start_mode: StartMode::Background,
            layer: Layer::Overlay,
            anchor: Anchor::all(),
            size: LayerSize::FILL,
            exclusive_zone: -1,
            keyboard_interactivity: KeyboardInteractivity::Exclusive,
            ..Default::default()
        },
        keep_compositor_alive: false,
        ..Default::default()
    };

    iced_exwlshell::daemon(
        move || {
            let captures = initial_monitors
                .lock()
                .expect("initial_monitors lock poisoned")
                .take()
                .unwrap_or_default();
            boot(captures)
        },
        NAMESPACE,
        update,
        view,
    )
    .wl_settings(wl_settings)
    .antialiasing(true)
    .subscription(subscription)
    .style(|_state, _theme| iced::theme::Style {
        background_color: Color::TRANSPARENT,
        text_color: Color::WHITE,
    })
    .run()
    .map_err(|e| format!("Failed to run Wayland overlay: {e}"))
}

fn boot(captures: Vec<MonitorCapture>) -> (ShellState, Task<Message>) {
    let mut surfaces = Vec::with_capacity(captures.len());
    let mut window_to_monitor = HashMap::with_capacity(captures.len());
    let mut open_tasks = Vec::with_capacity(captures.len());

    for (idx, capture) in captures.iter().enumerate() {
        let (w, h) = capture.physical_size;
        let handle = iced_image::Handle::from_rgba(w, h, capture.rgba.as_raw().clone());

        let (id, task) = Message::layershell_open(NewLayerShellSettings {
            size: LayerSize::FILL,
            layer: Layer::Overlay,
            anchor: Anchor::all(),
            exclusive_zone: Some(-1),
            keyboard_interactivity: KeyboardInteractivity::Exclusive,
            output_option: OutputOption::OutputName(capture.name.clone()),
            namespace: Some(NAMESPACE.to_string()),
            ..Default::default()
        });

        window_to_monitor.insert(id, idx);
        open_tasks.push(task);
        surfaces.push(SurfaceSlot {
            window_id: id,
            image_handle: handle,
            allocation: None,
            allocate_started: false,
        });
    }

    let state = ShellState {
        app: AppState::new(captures),
        surfaces,
        window_to_monitor,
    };

    (state, Task::batch(open_tasks))
}

fn subscription(state: &ShellState) -> Subscription<Message> {
    let events = iced::event::listen_with(|event, _status, window_id| match event {
        Event::Window(window::Event::Opened { .. }) => Some(Message::WindowOpened(window_id)),
        Event::Keyboard(keyboard::Event::KeyPressed {
            key,
            physical_key,
            modifiers,
            ..
        }) => Some(Message::KeyPressed {
            key,
            physical_key,
            modifiers,
        }),
        Event::Keyboard(keyboard::Event::ModifiersChanged(mods)) => {
            Some(Message::App(AppEvent::ModifiersChanged {
                shift: mods.shift(),
            }))
        }
        Event::Window(window::Event::Closed) => Some(Message::WindowClosed(window_id)),
        _ => None,
    });

    // Work around iced_exwlshell ignoring iced_wgpu's RedrawAll after async >2MB texture upload:
    // briefly poll redraws until every monitor's screenshot texture is resident in VRAM.
    let all_ready = state.surfaces.iter().all(|s| s.allocation.is_some());
    if all_ready {
        events
    } else {
        Subscription::batch([
            events,
            iced::time::every(Duration::from_millis(8)).map(|_| Message::PollImages),
        ])
    }
}

fn update(state: &mut ShellState, message: Message) -> Task<Message> {
    match message {
        Message::WindowOpened(window_id) => {
            if let Some(&monitor_idx) = state.window_to_monitor.get(&window_id)
                && let Some(slot) = state.surfaces.get_mut(monitor_idx)
                && !slot.allocate_started
            {
                slot.allocate_started = true;
                let handle = slot.image_handle.clone();
                return iced_image::allocate(handle).map(move |result| Message::ImageAllocated {
                    monitor_idx,
                    result,
                });
            }
            Task::none()
        }
        Message::ImageAllocated {
            monitor_idx,
            result,
        } => {
            if let Some(slot) = state.surfaces.get_mut(monitor_idx) {
                match result {
                    Ok(alloc) => {
                        slot.allocation = Some(alloc);
                        return Task::done(Message::RedrawWindow(slot.window_id));
                    }
                    Err(err) => {
                        eprintln!(
                            "Failed to upload screenshot texture for monitor #{monitor_idx}: {err:?}"
                        );
                    }
                }
            }
            Task::none()
        }
        Message::PollImages => {
            let tasks: Vec<_> = state
                .surfaces
                .iter()
                .filter(|s| s.allocation.is_none())
                .map(|s| Task::done(Message::RedrawWindow(s.window_id)))
                .collect();
            Task::batch(tasks)
        }
        Message::App(ev) => match state.app.handle_event(ev) {
            AppCommand::None => Task::none(),
            AppCommand::Exit => iced::exit(),
        },
        Message::KeyPressed {
            key,
            physical_key,
            modifiers,
        } => {
            let app_event = map_key_shortcut(&key, physical_key, modifiers);
            if let Some(ev) = app_event
                && state.app.handle_event(ev) == AppCommand::Exit
            {
                return iced::exit();
            }
            Task::none()
        }
        Message::WindowClosed(id) => {
            state.window_to_monitor.remove(&id);
            if state.window_to_monitor.is_empty() {
                iced::exit()
            } else {
                Task::none()
            }
        }
        _ => Task::none(),
    }
}

pub fn map_key_shortcut(
    key: &Key,
    physical_key: Physical,
    modifiers: Modifiers,
) -> Option<AppEvent> {
    if matches!(key.as_ref(), Key::Named(Named::Escape))
        || matches!(physical_key, Physical::Code(Code::Escape))
    {
        return Some(AppEvent::Cancel);
    }

    if let Physical::Code(code) = physical_key {
        if modifiers.control() {
            return match code {
                Code::KeyC => Some(AppEvent::CopySelection),
                Code::KeyZ if modifiers.shift() => Some(AppEvent::Redo),
                Code::KeyZ => Some(AppEvent::Undo),
                Code::KeyY => Some(AppEvent::Redo),
                _ => None,
            };
        }
        if !modifiers.alt() {
            return match code {
                Code::KeyV => Some(AppEvent::SelectTool(ToolKind::Select)),
                Code::KeyP => Some(AppEvent::SelectTool(ToolKind::Freehand)),
                Code::KeyA => Some(AppEvent::SelectTool(ToolKind::Arrow)),
                Code::KeyL => Some(AppEvent::SelectTool(ToolKind::Line)),
                Code::KeyR => Some(AppEvent::SelectTool(ToolKind::Rect)),
                Code::KeyO => Some(AppEvent::SelectTool(ToolKind::Ellipse)),
                Code::KeyS => Some(AppEvent::ToggleSketchy),
                _ => None,
            };
        }
        return None;
    }

    match key.as_ref() {
        Key::Character(c) if modifiers.control() => {
            if c.eq_ignore_ascii_case("c") {
                Some(AppEvent::CopySelection)
            } else if c.eq_ignore_ascii_case("z") {
                if modifiers.shift() {
                    Some(AppEvent::Redo)
                } else {
                    Some(AppEvent::Undo)
                }
            } else if c.eq_ignore_ascii_case("y") {
                Some(AppEvent::Redo)
            } else {
                None
            }
        }
        Key::Character(c) if !modifiers.control() && !modifiers.alt() => {
            match c.to_ascii_lowercase().as_str() {
                "v" => Some(AppEvent::SelectTool(ToolKind::Select)),
                "p" => Some(AppEvent::SelectTool(ToolKind::Freehand)),
                "a" => Some(AppEvent::SelectTool(ToolKind::Arrow)),
                "l" => Some(AppEvent::SelectTool(ToolKind::Line)),
                "r" => Some(AppEvent::SelectTool(ToolKind::Rect)),
                "o" => Some(AppEvent::SelectTool(ToolKind::Ellipse)),
                "s" => Some(AppEvent::ToggleSketchy),
                _ => None,
            }
        }
        _ => None,
    }
}

fn view<'a>(state: &'a ShellState, window_id: window::Id) -> Element<'a, Message> {
    let Some(&monitor_idx) = state.window_to_monitor.get(&window_id) else {
        return iced::widget::space().into();
    };
    let handle = state.surfaces[monitor_idx].image_handle.clone();
    ui::view_monitor(&state.app, monitor_idx, handle, Message::App)
}
