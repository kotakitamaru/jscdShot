use iced::widget::canvas;
use iced::{Color, Event, Rectangle, Renderer, Theme, mouse};

use crate::app::AppEvent;
use crate::geometry::{Point, ResizeHandle};
use crate::platform::MonitorCapture;
use crate::selection::{Selection, SelectionHit};

const ACCENT: Color = Color::from_rgb(0.22, 0.74, 0.97); // #38BDF8
const SCRIM: Color = Color::from_rgba(0.0, 0.0, 0.0, 0.45);
const HANDLE_RADIUS: f32 = 5.0;

pub struct OverlayCanvas<'a, Message> {
    pub monitor_idx: usize,
    pub monitor: &'a MonitorCapture,
    pub selection: &'a Selection,
    pub show_badge: bool,
    pub map_event: fn(AppEvent) -> Message,
}

impl<Message> canvas::Program<Message> for OverlayCanvas<'_, Message> {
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
                    canvas::Action::publish((self.map_event)(AppEvent::PointerDown {
                        monitor_idx: self.monitor_idx,
                        local: Point::new(pos.x, pos.y),
                    }))
                    .and_capture(),
                )
            }
            Event::Mouse(mouse::Event::CursorMoved { position })
                if self.selection.is_dragging() =>
            {
                Some(canvas::Action::publish((self.map_event)(
                    AppEvent::PointerMoved {
                        monitor_idx: self.monitor_idx,
                        local: Point::new(position.x, position.y),
                    },
                )))
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left))
                if self.selection.is_dragging() =>
            {
                let local = cursor.position().map(|pos| Point::new(pos.x, pos.y));
                Some(
                    canvas::Action::publish((self.map_event)(AppEvent::PointerUp {
                        monitor_idx: self.monitor_idx,
                        local,
                    }))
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
        let w = bounds.width;
        let h = bounds.height;

        // 1. Dark scrim outside the selection intersection on this monitor.
        match self
            .selection
            .rect()
            .and_then(|sel| sel.intersect(&self.monitor.logical_rect))
            .map(|inter| inter.to_local(&self.monitor.logical_rect))
        {
            Some(local) => {
                let x0 = local.x.clamp(0.0, w);
                let y0 = local.y.clamp(0.0, h);
                let x1 = local.right().clamp(0.0, w);
                let y1 = local.bottom().clamp(0.0, h);

                if y0 > 0.0 {
                    frame.fill_rectangle(iced::Point::new(0.0, 0.0), iced::Size::new(w, y0), SCRIM);
                }
                if y1 < h {
                    frame.fill_rectangle(
                        iced::Point::new(0.0, y1),
                        iced::Size::new(w, h - y1),
                        SCRIM,
                    );
                }
                if x0 > 0.0 && y1 > y0 {
                    frame.fill_rectangle(
                        iced::Point::new(0.0, y0),
                        iced::Size::new(x0, y1 - y0),
                        SCRIM,
                    );
                }
                if x1 < w && y1 > y0 {
                    frame.fill_rectangle(
                        iced::Point::new(x1, y0),
                        iced::Size::new(w - x1, y1 - y0),
                        SCRIM,
                    );
                }
            }
            None => {
                frame.fill_rectangle(iced::Point::ORIGIN, bounds.size(), SCRIM);
            }
        }

        // 2. Selection border, 8 resize handles, and size badge.
        if let Some(sel) = self.selection.rect() {
            let local = sel.to_local(&self.monitor.logical_rect);
            let border = canvas::Path::rectangle(
                iced::Point::new(local.x, local.y),
                iced::Size::new(local.width, local.height),
            );
            frame.stroke(
                &border,
                canvas::Stroke::default()
                    .with_color(Color::from_rgba(0.0, 0.0, 0.0, 0.6))
                    .with_width(3.0),
            );
            frame.stroke(
                &border,
                canvas::Stroke::default()
                    .with_color(ACCENT)
                    .with_width(1.5),
            );

            // Draw the 8 resize handles (circles) whenever they fall near/inside this monitor.
            for handle in ResizeHandle::ALL {
                let p = self.monitor.global_to_local(sel.handle_position(handle));
                if p.x >= -HANDLE_RADIUS
                    && p.x <= w + HANDLE_RADIUS
                    && p.y >= -HANDLE_RADIUS
                    && p.y <= h + HANDLE_RADIUS
                {
                    let circle = canvas::Path::circle(iced::Point::new(p.x, p.y), HANDLE_RADIUS);
                    frame.fill(&circle, Color::WHITE);
                    frame.stroke(
                        &circle,
                        canvas::Stroke::default()
                            .with_color(ACCENT)
                            .with_width(1.5),
                    );
                }
            }

            // Compact W x H badge near top-left of selection on the chosen monitor.
            if self.show_badge && sel.width >= 1.0 && sel.height >= 1.0 {
                let label = format!("{:.0} × {:.0}", sel.width, sel.height);
                let badge_w = (label.len() as f32 * 7.8 + 16.0).max(74.0);
                let badge_h = 24.0;
                let margin = 8.0;

                let bx = local.x.clamp(margin, (w - badge_w - margin).max(margin));
                let by = if local.y - badge_h - margin >= margin {
                    local.y - badge_h - margin
                } else {
                    (local.y + margin).clamp(margin, (h - badge_h - margin).max(margin))
                };

                let bg = canvas::Path::rounded_rectangle(
                    iced::Point::new(bx, by),
                    iced::Size::new(badge_w, badge_h),
                    4.0.into(),
                );
                frame.fill(&bg, Color::from_rgba(0.07, 0.09, 0.12, 0.85));
                frame.fill_text(canvas::Text {
                    content: label,
                    position: iced::Point::new(bx + 8.0, by + 5.0),
                    color: Color::WHITE,
                    size: iced::Pixels(13.0),
                    ..Default::default()
                });
            }
        }

        vec![frame.into_geometry()]
    }

    fn mouse_interaction(
        &self,
        _state: &Self::State,
        _bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> mouse::Interaction {
        if self.selection.is_moving() {
            return mouse::Interaction::Grabbing;
        }
        let Some(pos) = cursor.position() else {
            return mouse::Interaction::Crosshair;
        };
        let global = self.monitor.local_to_global(Point::new(pos.x, pos.y));
        match self.selection.hit_test(global) {
            SelectionHit::Handle(h) => handle_cursor(h),
            SelectionHit::Inside => mouse::Interaction::Grab,
            SelectionHit::Outside => mouse::Interaction::Crosshair,
        }
    }
}

fn handle_cursor(handle: ResizeHandle) -> mouse::Interaction {
    match handle {
        ResizeHandle::North | ResizeHandle::South => mouse::Interaction::ResizingVertically,
        ResizeHandle::East | ResizeHandle::West => mouse::Interaction::ResizingHorizontally,
        ResizeHandle::NorthWest | ResizeHandle::SouthEast => {
            mouse::Interaction::ResizingDiagonallyDown
        }
        ResizeHandle::NorthEast | ResizeHandle::SouthWest => {
            mouse::Interaction::ResizingDiagonallyUp
        }
    }
}
