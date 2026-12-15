use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Duration;

use iced::keyboard::{self, Key, Modifiers};
use iced::widget::{canvas, image as iced_image, stack};
use iced::{Color, ContentFit, Element, Event, Length, Rectangle, Renderer, Subscription, Task, Theme, mouse, window};
use iced_exwlshell::reexport::{
    Anchor, KeyboardInteractivity, Layer, LayerSize, NewLayerShellSettings, OutputOption,
};
use iced_exwlshell::settings::{ExWlSettings, LayerShellSettings, StartMode};
use iced_exwlshell::to_exwlshell_message;

use crate::geometry::{Point, Rect};
use crate::platform::MonitorCapture;

const NAMESPACE: &str = "jscdShot";

struct MonitorView {
    window_id: window::Id,
    capture: MonitorCapture,
    image_handle: iced_image::Handle,
    allocation: Option<iced_image::Allocation>,
    allocate_started: bool,
}

struct SpikeState {
    monitors: Vec<MonitorView>,
    window_to_monitor: HashMap<window::Id, usize>,
    desktop_bounds: Rect,
    drag_anchor: Option<Point>,
    drag_current: Option<Point>,
    selection: Option<Rect>,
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
    PointerDown { monitor_idx: usize, local: Point },
    PointerMoved { monitor_idx: usize, local: Point },
    PointerUp { monitor_idx: usize, local: Option<Point> },
    KeyPressed { key: Key, modifiers: Modifiers },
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
    .subscription(subscription)
    .style(|_state, _theme| iced::theme::Style {
        background_color: Color::TRANSPARENT,
        text_color: Color::WHITE,
    })
    .run()
    .map_err(|e| format!("Failed to run Wayland overlay: {e}"))
}

fn boot(captures: Vec<MonitorCapture>) -> (SpikeState, Task<Message>) {
    let rects: Vec<Rect> = captures.iter().map(|m| m.logical_rect).collect();
    let desktop_bounds = Rect::union_all(&rects).unwrap_or_default();

    let mut monitors = Vec::with_capacity(captures.len());
    let mut window_to_monitor = HashMap::with_capacity(captures.len());
    let mut open_tasks = Vec::with_capacity(captures.len());

    for (idx, capture) in captures.into_iter().enumerate() {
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
        monitors.push(MonitorView {
            window_id: id,
            capture,
            image_handle: handle,
            allocation: None,
            allocate_started: false,
        });
    }

    let state = SpikeState {
        monitors,
        window_to_monitor,
        desktop_bounds,
        drag_anchor: None,
        drag_current: None,
        selection: None,
    };

    (state, Task::batch(open_tasks))
}

fn subscription(state: &SpikeState) -> Subscription<Message> {
    let events = iced::event::listen_with(|event, _status, window_id| match event {
        Event::Window(window::Event::Opened { .. }) => Some(Message::WindowOpened(window_id)),
        Event::Keyboard(keyboard::Event::KeyPressed { key, modifiers, .. }) => {
            Some(Message::KeyPressed { key, modifiers })
        }
        Event::Window(window::Event::Closed) => Some(Message::WindowClosed(window_id)),
        _ => None,
    });

    // Work around iced_exwlshell ignoring iced_wgpu's RedrawAll after async >2MB texture upload:
    // briefly poll redraws until every monitor's screenshot texture is resident in VRAM.
    let all_ready = state.monitors.iter().all(|m| m.allocation.is_some());
    if all_ready {
        events
    } else {
        Subscription::batch([
            events,
            iced::time::every(Duration::from_millis(8)).map(|_| Message::PollImages),
        ])
    }
}

fn update(state: &mut SpikeState, message: Message) -> Task<Message> {
    match message {
        Message::WindowOpened(window_id) => {
            if let Some(&monitor_idx) = state.window_to_monitor.get(&window_id)
                && let Some(mon) = state.monitors.get_mut(monitor_idx)
                && !mon.allocate_started
            {
                mon.allocate_started = true;
                let handle = mon.image_handle.clone();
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
            if let Some(mon) = state.monitors.get_mut(monitor_idx) {
                match result {
                    Ok(alloc) => {
                        mon.allocation = Some(alloc);
                        return Task::done(Message::RedrawWindow(mon.window_id));
                    }
                    Err(err) => {
                        eprintln!(
                            "Failed to upload screenshot texture for {}: {err:?}",
                            mon.capture.name
                        );
                    }
                }
            }
            Task::none()
        }
        Message::PollImages => {
            let tasks: Vec<_> = state
                .monitors
                .iter()
                .filter(|m| m.allocation.is_none())
                .map(|m| Task::done(Message::RedrawWindow(m.window_id)))
                .collect();
            Task::batch(tasks)
        }
        Message::PointerDown { monitor_idx, local } => {
            if let Some(mon) = state.monitors.get(monitor_idx) {
                let global = state
                    .desktop_bounds
                    .clamp_point(mon.capture.local_to_global(local));
                state.drag_anchor = Some(global);
                state.drag_current = Some(global);
                state.selection = Some(Rect::from_points(global, global));
                eprintln!(
                    "[down] mon={} local=({:.1}, {:.1}) global=({:.1}, {:.1})",
                    mon.capture.name, local.x, local.y, global.x, global.y
                );
            }
            Task::none()
        }
        Message::PointerMoved { monitor_idx, local } => {
            if let Some(mon) = state.monitors.get(monitor_idx) {
                let global = state
                    .desktop_bounds
                    .clamp_point(mon.capture.local_to_global(local));
                if let Some(anchor) = state.drag_anchor {
                    state.drag_current = Some(global);
                    state.selection = Some(Rect::from_points(anchor, global));
                }
            }
            Task::none()
        }
        Message::PointerUp { monitor_idx, local } => {
            if let Some(anchor) = state.drag_anchor.take() {
                let end = local
                    .and_then(|p| {
                        state.monitors.get(monitor_idx).map(|mon| {
                            state.desktop_bounds.clamp_point(mon.capture.local_to_global(p))
                        })
                    })
                    .or(state.drag_current)
                    .unwrap_or(anchor);
                state.drag_current = None;

                let rect = Rect::from_points(anchor, end);
                if rect.width >= 4.0 && rect.height >= 4.0 {
                    state.selection = Some(rect);
                    eprintln!(
                        "[up] selection global=({:.1}, {:.1}) {:.1}x{:.1}",
                        rect.x, rect.y, rect.width, rect.height
                    );
                } else {
                    state.selection = None;
                }
            }
            Task::none()
        }
        Message::KeyPressed { key, modifiers } => match key.as_ref() {
            Key::Named(keyboard::key::Named::Escape) => iced::exit(),
            Key::Character("c") if modifiers.control() => {
                eprintln!("[ctrl+c] selection={:?}", state.selection);
                iced::exit()
            }
            _ => Task::none(),
        },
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

fn view<'a>(state: &'a SpikeState, window_id: window::Id) -> Element<'a, Message> {
    let Some(&monitor_idx) = state.window_to_monitor.get(&window_id) else {
        return iced::widget::space().into();
    };
    let mon = &state.monitors[monitor_idx];

    let background = iced_image::Image::new(mon.image_handle.clone())
        .width(Length::Fill)
        .height(Length::Fill)
        .content_fit(ContentFit::Fill);

    let overlay = canvas(OverlayCanvas {
        monitor_idx,
        monitor: &mon.capture,
        selection: state.selection,
        is_dragging: state.drag_anchor.is_some(),
    })
    .width(Length::Fill)
    .height(Length::Fill);

    stack![background, overlay].into()
}

struct OverlayCanvas<'a> {
    monitor_idx: usize,
    monitor: &'a MonitorCapture,
    selection: Option<Rect>,
    is_dragging: bool,
}

impl canvas::Program<Message> for OverlayCanvas<'_> {
    type State = ();

    fn update(
        &self,
        _state: &mut Self::State,
        event: &Event,
        _bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<canvas::Action<Message>> {
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                let pos = cursor.position()?;
                Some(
                    canvas::Action::publish(Message::PointerDown {
                        monitor_idx: self.monitor_idx,
                        local: Point::new(pos.x, pos.y),
                    })
                    .and_capture(),
                )
            }
            Event::Mouse(mouse::Event::CursorMoved { position }) if self.is_dragging => {
                Some(canvas::Action::publish(Message::PointerMoved {
                    monitor_idx: self.monitor_idx,
                    local: Point::new(position.x, position.y),
                }))
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) if self.is_dragging => {
                let local = cursor.position().map(|pos| Point::new(pos.x, pos.y));
                Some(
                    canvas::Action::publish(Message::PointerUp {
                        monitor_idx: self.monitor_idx,
                        local,
                    })
                    .and_capture(),
                )
            }
            _ => None,
        }
    }

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let scrim = Color::from_rgba(0.0, 0.0, 0.0, 0.45);
        let w = bounds.width;
        let h = bounds.height;

        // Draw dark scrim outside the selection intersection on this monitor.
        match self
            .selection
            .and_then(|sel| sel.intersect(&self.monitor.logical_rect))
            .map(|inter| inter.to_local(&self.monitor.logical_rect))
        {
            Some(local) => {
                let x0 = local.x.clamp(0.0, w);
                let y0 = local.y.clamp(0.0, h);
                let x1 = local.right().clamp(0.0, w);
                let y1 = local.bottom().clamp(0.0, h);

                // Top band
                if y0 > 0.0 {
                    frame.fill_rectangle(iced::Point::new(0.0, 0.0), iced::Size::new(w, y0), scrim);
                }
                // Bottom band
                if y1 < h {
                    frame.fill_rectangle(
                        iced::Point::new(0.0, y1),
                        iced::Size::new(w, h - y1),
                        scrim,
                    );
                }
                // Left band
                if x0 > 0.0 && y1 > y0 {
                    frame.fill_rectangle(
                        iced::Point::new(0.0, y0),
                        iced::Size::new(x0, y1 - y0),
                        scrim,
                    );
                }
                // Right band
                if x1 < w && y1 > y0 {
                    frame.fill_rectangle(
                        iced::Point::new(x1, y0),
                        iced::Size::new(w - x1, y1 - y0),
                        scrim,
                    );
                }
            }
            None => {
                frame.fill_rectangle(iced::Point::ORIGIN, bounds.size(), scrim);
            }
        }

        // Draw global selection border offset into this monitor's local coordinates.
        if let Some(sel) = self.selection {
            let local = sel.to_local(&self.monitor.logical_rect);
            let path = canvas::Path::rectangle(
                iced::Point::new(local.x, local.y),
                iced::Size::new(local.width, local.height),
            );
            frame.stroke(
                &path,
                canvas::Stroke::default()
                    .with_color(Color::from_rgb8(0x38, 0xBD, 0xF8))
                    .with_width(2.0),
            );
        }

        // Small Milestone 0 diagnostic badge on each monitor.
        let sel_str = match self.selection {
            Some(s) => format!("sel=({:.0},{:.0} {:.0}x{:.0})", s.x, s.y, s.width, s.height),
            None => "sel=none".to_string(),
        };
        let label = format!(
            "{} | logical=({:.0},{:.0} {:.0}x{:.0}) phys={}x{} scale={:.2} | {} | Esc: exit",
            self.monitor.name,
            self.monitor.logical_rect.x,
            self.monitor.logical_rect.y,
            self.monitor.logical_rect.width,
            self.monitor.logical_rect.height,
            self.monitor.physical_size.0,
            self.monitor.physical_size.1,
            self.monitor.scale,
            sel_str,
        );
        frame.fill_rectangle(
            iced::Point::new(12.0, 12.0),
            iced::Size::new(660.0, 28.0),
            Color::from_rgba(0.0, 0.0, 0.0, 0.72),
        );
        frame.fill_text(canvas::Text {
            content: label,
            position: iced::Point::new(20.0, 18.0),
            color: Color::WHITE,
            size: iced::Pixels(13.0),
            ..Default::default()
        });

        vec![frame.into_geometry()]
    }

    fn mouse_interaction(
        &self,
        _state: &Self::State,
        _bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> mouse::Interaction {
        mouse::Interaction::Crosshair
    }
}
