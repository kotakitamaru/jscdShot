use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use iced::keyboard::key::Physical;
use iced::keyboard::{self, Key, Modifiers};
use iced::widget::image as iced_image;
use iced::widget::operation::{focus, is_focused};
use iced::{Color, Element, Event, Subscription, Task, event, window};
use iced_exwlshell::reexport::{
    Anchor, KeyboardInteractivity, Layer, LayerSize, NewLayerShellSettings, OutputOption,
};
use iced_exwlshell::settings::{ExWlSettings, LayerShellSettings, StartMode};
use iced_exwlshell::to_exwlshell_message;

use crate::app::shortcuts::{
    is_escape, is_paste, map_key_release, map_key_shortcut, map_new_shortcut, map_text_key,
    map_text_panel_key, repeats_while_held,
};
use crate::app::{
    AppCommand, AppEvent, AppState, PackStatus, SettingsTab, TextField, UpdateStatus,
};
use crate::capture::{MonitorCapture, composite};
use crate::config::Config;
use crate::geometry::Rect;
use crate::ocr::pack::Pack;
use crate::platform::{self, clipboard_wl, folder_dialog, packs, update as app_update};
use crate::save;
use crate::ui;

const NAMESPACE: &str = "jscdShot";
// KWin animates new overlays unless their namespace names a window type it does not animate.
const KWIN_NAMESPACE: &str = "utility";

const KEY_REPEAT_DELAY: Duration = Duration::from_millis(400);
const DOWNLOAD_POLL_INTERVAL: Duration = Duration::from_millis(100);
const KEY_REPEAT_INTERVAL: Duration = Duration::from_millis(33);
/// Focus moves between monitors with the pointer, so held keys survive a short time without it.
const FOCUS_TIMEOUT: Duration = Duration::from_millis(150);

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
    held_key: Option<HeldKey>,
    focused_window: Option<window::Id>,
    /// Stops reading text when it is dropped.
    reading: Option<iced::task::Handle>,
}

#[derive(Debug, Clone)]
struct KeyPress {
    key: Key,
    physical_key: Physical,
    modifiers: Modifiers,
    text: Option<String>,
}

struct HeldKey {
    press: KeyPress,
    repeats: bool,
    since: Instant,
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
    PollDownloads,
    /// Draws the next frame of an animation.
    Animate,
    App(AppEvent),
    KeyPressed(KeyPress),
    KeyReleased(Key, Physical),
    RepeatHeldKey,
    FocusGained(window::Id),
    FocusLost(window::Id),
    ReleaseKeys,
    WindowClosed(window::Id),
}

pub fn run_overlay(monitors: Vec<MonitorCapture>, windows: Vec<Rect>) -> Result<(), String> {
    iced_exwlshell::disable_clipboard();

    let initial = Mutex::new(Some((monitors, windows)));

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
            let (captures, windows) = initial
                .lock()
                .expect("initial lock poisoned")
                .take()
                .unwrap_or_default();
            boot(captures, windows)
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

fn boot(captures: Vec<MonitorCapture>, windows: Vec<Rect>) -> (ShellState, Task<Message>) {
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
    let mut app = AppState::with_config(captures, config.clone());
    app.windows = windows;
    app.can_install_updates = app_update::can_install();
    if config.check_updates
        && let Some(version) = app_update::known_update()
    {
        app.update_status = UpdateStatus::Available(version);
    }
    for pack in Pack::ALL {
        let status = packs::status(pack);
        app.handle_event(AppEvent::PackChanged(pack, status));
        if is_downloading(&app, pack) {
            let changed = move |status| AppEvent::PackChanged(pack, status);
            open_tasks.push(in_background(move || packs::wait(pack), changed));
        }
    }
    let state = ShellState {
        app,
        saved_config: config,
        surfaces,
        window_to_monitor,
        held_key: None,
        focused_window: None,
        reading: None,
    };

    (state, Task::batch(open_tasks))
}

fn subscription(state: &ShellState) -> Subscription<Message> {
    let events = iced::event::listen_with(|event, status, window_id| match event {
        Event::Window(window::Event::Opened { .. }) => Some(Message::WindowOpened(window_id)),
        // A text field has the keyboard. It cannot paste, because iced's clipboard is off.
        Event::Keyboard(keyboard::Event::KeyPressed {
            key,
            physical_key,
            modifiers,
            ..
        }) if status == event::Status::Captured => {
            if is_paste(&key, physical_key, modifiers) {
                Some(Message::App(AppEvent::Paste))
            } else {
                let clear = AppEvent::Search(String::new());
                is_escape(&key, physical_key).then_some(Message::App(clear))
            }
        }
        Event::Keyboard(keyboard::Event::KeyPressed {
            key,
            physical_key,
            modifiers,
            text,
            ..
        }) => Some(Message::KeyPressed(KeyPress {
            key,
            physical_key,
            modifiers,
            text: text.map(|t| t.to_string()),
        })),
        Event::Keyboard(keyboard::Event::KeyReleased {
            key, physical_key, ..
        }) => Some(Message::KeyReleased(key, physical_key)),
        Event::Window(window::Event::Focused) => Some(Message::FocusGained(window_id)),
        Event::Window(window::Event::Unfocused) => Some(Message::FocusLost(window_id)),
        Event::Keyboard(keyboard::Event::ModifiersChanged(mods)) => {
            Some(Message::App(AppEvent::ModifiersChanged(mods)))
        }
        Event::Window(window::Event::Closed) => Some(Message::WindowClosed(window_id)),
        _ => None,
    });

    let key_repeat = if state.held_key.is_some() {
        iced::time::every(KEY_REPEAT_INTERVAL).map(|_| Message::RepeatHeldKey)
    } else {
        Subscription::none()
    };

    let is_key_held = state.held_key.is_some() || state.app.pick_key_held;
    let key_release = if is_key_held && state.focused_window.is_none() {
        iced::time::every(FOCUS_TIMEOUT).map(|_| Message::ReleaseKeys)
    } else {
        Subscription::none()
    };

    // Work around iced_exwlshell ignoring iced_wgpu's RedrawAll after async >2MB texture upload:
    // briefly poll redraws until every monitor's screenshot texture is resident in VRAM.
    let all_ready = state.surfaces.iter().all(|s| s.allocation.is_some());
    let image_poll = if all_ready {
        Subscription::none()
    } else {
        iced::time::every(Duration::from_millis(8)).map(|_| Message::PollImages)
    };
    let motion = if state.app.motion.is_active() {
        window::frames().map(|_| Message::Animate)
    } else {
        Subscription::none()
    };
    let downloads = if Pack::ALL
        .iter()
        .any(|&pack| is_downloading(&state.app, pack))
    {
        iced::time::every(DOWNLOAD_POLL_INTERVAL).map(|_| Message::PollDownloads)
    } else {
        Subscription::none()
    };
    Subscription::batch([
        events,
        key_repeat,
        key_release,
        image_poll,
        motion,
        downloads,
    ])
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
        Message::PollDownloads => {
            for pack in Pack::ALL {
                let status = packs::status(pack);
                if is_downloading(&state.app, pack) && matches!(status, PackStatus::Downloading(_))
                {
                    state.app.handle_event(AppEvent::PackChanged(pack, status));
                }
            }
            Task::none()
        }
        Message::App(ev) => handle_event(state, ev),
        Message::KeyPressed(press) => {
            // iced_exwlshell repeats keys on some compositors, but not on KWin.
            if held_physical_key(state) == Some(press.physical_key) {
                return Task::none();
            }
            let Some(event) = key_event(state, &press) else {
                return Task::none();
            };
            state.held_key = Some(HeldKey {
                press,
                repeats: repeats_while_held(&event),
                since: Instant::now(),
            });
            handle_event(state, event)
        }
        Message::KeyReleased(key, physical_key) => {
            if held_physical_key(state) == Some(physical_key) {
                state.held_key = None;
            }
            map_key_release(&state.app.keymap, &key, physical_key)
                .map_or_else(Task::none, |event| handle_event(state, event))
        }
        Message::FocusGained(window_id) => {
            state.focused_window = Some(window_id);
            Task::none()
        }
        Message::FocusLost(window_id) => {
            // The next monitor may have reported its focus first.
            if state.focused_window == Some(window_id) {
                state.focused_window = None;
            }
            Task::none()
        }
        Message::ReleaseKeys => {
            state.held_key = None;
            handle_event(state, AppEvent::PickWindow(false))
        }
        Message::RepeatHeldKey => {
            let event = state
                .held_key
                .as_ref()
                .filter(|held| held.repeats && held.since.elapsed() >= KEY_REPEAT_DELAY)
                .and_then(|held| {
                    let modifiers = state.app.modifiers;
                    key_event(
                        state,
                        &KeyPress {
                            modifiers,
                            ..held.press.clone()
                        },
                    )
                })
                .filter(repeats_while_held);
            event.map_or_else(Task::none, |event| handle_event(state, event))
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

fn is_downloading(app: &AppState, pack: Pack) -> bool {
    matches!(app.pack(pack), PackStatus::Downloading(_))
}

fn held_physical_key(state: &ShellState) -> Option<Physical> {
    state.held_key.as_ref().map(|held| held.press.physical_key)
}

fn key_event(state: &ShellState, press: &KeyPress) -> Option<AppEvent> {
    let KeyPress {
        key,
        physical_key,
        modifiers,
        text,
    } = press;
    let keymap = &state.app.keymap;
    if state.app.rebinding.is_some() {
        map_new_shortcut(key, *physical_key, *modifiers)
    } else if state.app.text_panel.is_some() {
        map_text_panel_key(key, *physical_key, *modifiers)
    } else if state.app.annotations.is_editing_text() {
        map_text_key(keymap, key, *physical_key, *modifiers, text.as_deref())
    } else {
        map_key_shortcut(keymap, key, *physical_key, *modifiers)
    }
}

fn handle_event(state: &mut ShellState, event: AppEvent) -> Task<Message> {
    let command = state.app.handle_event(event);
    if state.app.text_panel.is_none() {
        state.reading = None;
    }
    match command {
        AppCommand::None => Task::none(),
        AppCommand::Paste => paste(&state.app),
        AppCommand::ChooseSaveFolder => {
            let current = save::folder(&state.app.save_folder).unwrap_or_default();
            set_overlay_raised(state, false).chain(in_background(
                move || folder_dialog::choose(&current),
                AppEvent::SaveFolderChosen,
            ))
        }
        AppCommand::RaiseOverlay => set_overlay_raised(state, true),
        AppCommand::ReadText(area) => {
            let image = composite(&state.app.monitors, area);
            let is_animated = state.app.motion.is_enabled;
            let (sender, events) = iced::futures::channel::mpsc::unbounded();
            std::thread::spawn(move || {
                // Fails once the task below is aborted.
                let send = |event| sender.unbounded_send(event).is_ok();
                let on_progress = |progress| send(AppEvent::TextProgress { area, progress });
                let text =
                    image.and_then(|(image, _)| packs::read_text(image, is_animated, on_progress));
                send(AppEvent::TextRead { area, text });
            });
            let (task, handle) = Task::run(events, Message::App).abortable();
            state.reading = Some(handle.abort_on_drop());
            task
        }
        AppCommand::FocusReadText => {
            // Focusing alone does not draw the cursor.
            let windows = state.surfaces.iter().map(|surface| surface.window_id);
            let redraws: Vec<_> = windows
                .map(|id| Task::done(Message::RedrawWindow(id)))
                .collect();
            focus(ui::text_panel::TEXT_ID).chain(Task::batch(redraws))
        }
        AppCommand::AddPack(pack) => in_background(
            move || packs::install_in_background(pack),
            move |status| AppEvent::PackChanged(pack, status),
        ),
        AppCommand::CancelPack(pack) => {
            packs::cancel(pack);
            Task::none()
        }
        AppCommand::RemovePack(pack) => {
            handle_event(state, AppEvent::PackChanged(pack, packs::remove(pack)))
        }
        AppCommand::CheckForUpdate => in_background(app_update::check_now, AppEvent::UpdateChecked),
        AppCommand::InstallUpdate(version) => in_background(
            move || app_update::install_in_background(version),
            move |succeeded| AppEvent::UpdateInstalled { version, succeeded },
        ),
        AppCommand::Exit => exit(state),
    }
}

fn paste(app: &AppState) -> Task<Message> {
    if app.text_panel.is_some() {
        return paste_into(TextField::ReadText);
    }
    let tab = app.settings_tab;
    is_focused(ui::settings::SAVE_FOLDER_ID).then(move |is_save_folder| {
        let field = match tab {
            SettingsTab::Shortcuts | SettingsTab::Languages => TextField::Search,
            SettingsTab::General if is_save_folder => TextField::SaveFolder,
            SettingsTab::General => TextField::ColorCode,
        };
        paste_into(field)
    })
}

fn paste_into(field: TextField) -> Task<Message> {
    in_background(clipboard_wl::read_text, move |text| AppEvent::Pasted {
        field,
        text,
    })
}

/// Other windows, such as the folder dialog, only show above the overlay while it is lowered.
fn set_overlay_raised(state: &ShellState, raised: bool) -> Task<Message> {
    let (layer, keyboard_interactivity) = if raised {
        (Layer::Overlay, KeyboardInteractivity::Exclusive)
    } else {
        (Layer::Bottom, KeyboardInteractivity::None)
    };
    Task::batch(state.surfaces.iter().flat_map(|surface| {
        let id = surface.window_id;
        [
            Task::done(Message::LayerChange { id, layer }),
            Task::done(Message::KeyboardInteractivityChange {
                id,
                keyboard_interactivity,
            }),
        ]
    }))
}

fn in_background<T: Send + 'static>(
    work: impl FnOnce() -> T + Send + 'static,
    done: impl FnOnce(T) -> AppEvent + Send + 'static,
) -> Task<Message> {
    let (sender, receiver) = iced::futures::channel::oneshot::channel();
    std::thread::spawn(move || sender.send(done(work())));
    Task::future(receiver).then(|event| match event {
        Ok(event) => Task::done(Message::App(event)),
        Err(_) => Task::none(),
    })
}

fn exit(state: &ShellState) -> Task<Message> {
    let current = state.app.config();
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
