use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Duration;

use iced::keyboard::key::Physical;
use iced::keyboard::{self, Key, Modifiers};
use iced::widget::image as iced_image;
use iced::{Color, Element, Event, Subscription, Task, window};
use iced_exwlshell::reexport::{
    Anchor, KeyboardInteractivity, Layer, LayerSize, NewLayerShellSettings, OutputOption,
};
use iced_exwlshell::settings::{ExWlSettings, LayerShellSettings, StartMode};
use iced_exwlshell::to_exwlshell_message;

use crate::app::{AppCommand, AppEvent, AppState};
use crate::capture::MonitorCapture;
use crate::config::Config;
use crate::platform;
use crate::shortcuts::{map_key_shortcut, map_text_key};
use crate::ui;

const NAMESPACE: &str = "jscdShot";
// KWin animates new overlays unless their namespace names a window type it does not animate.
const KWIN_NAMESPACE: &str = "utility";

struct SurfaceSlot {
    window_id: window::Id,
    image_handle: iced_image::Handle,
    allocation: Option<iced_image::Allocation>,
    allocate_started: bool,
}

struct ShellState {
    app: AppState,
    saved_config: Config,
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
        text: Option<String>,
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

    let namespace = if platform::is_kde() {
        KWIN_NAMESPACE
    } else {
        NAMESPACE
    };

    for (idx, capture) in captures.iter().enumerate() {
        let (w, h) = capture.rgba.dimensions();
        let handle = iced_image::Handle::from_rgba(w, h, capture.rgba.as_raw().clone());

        let (id, task) = Message::layershell_open(NewLayerShellSettings {
            size: LayerSize::FILL,
            layer: Layer::Overlay,
            anchor: Anchor::all(),
            exclusive_zone: Some(-1),
            keyboard_interactivity: KeyboardInteractivity::Exclusive,
            output_option: OutputOption::OutputName(capture.name.clone()),
            namespace: Some(namespace.to_string()),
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

    let config = Config::load();
    let state = ShellState {
        app: AppState::with_config(captures, config),
        saved_config: config,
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
            text,
            ..
        }) => Some(Message::KeyPressed {
            key,
            physical_key,
            modifiers,
            text: text.map(|t| t.to_string()),
        }),
        Event::Keyboard(keyboard::Event::ModifiersChanged(mods)) => {
            Some(Message::App(AppEvent::ModifiersChanged(mods)))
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
            AppCommand::Exit => exit(state),
        },
        Message::KeyPressed {
            key,
            physical_key,
            modifiers,
            text,
        } => {
            let app_event = if state.app.annotations.is_editing_text() {
                map_text_key(&key, physical_key, modifiers, text.as_deref())
            } else {
                map_key_shortcut(&key, physical_key, modifiers)
            };
            if let Some(ev) = app_event
                && state.app.handle_event(ev) == AppCommand::Exit
            {
                return exit(state);
            }
            Task::none()
        }
        Message::WindowClosed(id) => {
            state.window_to_monitor.remove(&id);
            if state.window_to_monitor.is_empty() {
                exit(state)
            } else {
                Task::none()
            }
        }
        _ => Task::none(),
    }
}

fn exit(state: &ShellState) -> Task<Message> {
    let current = Config {
        check_updates: state.saved_config.check_updates,
        ..Config::from_style(&state.app.style)
    };
    if current != state.saved_config
        && let Err(err) = current.save()
    {
        eprintln!("jscdShot config error: {err}");
    }
    iced::exit()
}

fn view<'a>(state: &'a ShellState, window_id: window::Id) -> Element<'a, Message> {
    let Some(&monitor_idx) = state.window_to_monitor.get(&window_id) else {
        return iced::widget::space().into();
    };
    let handle = state.surfaces[monitor_idx].image_handle.clone();
    ui::view_monitor(&state.app, monitor_idx, handle, Message::App)
}
