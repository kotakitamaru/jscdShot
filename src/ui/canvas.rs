use std::cell::RefCell;

use iced::keyboard::Modifiers;
use iced::widget::canvas::{self, Image, LineCap, LineJoin, Path, Stroke};
use iced::widget::image::{FilterMethod, Handle};
use iced::{Color, Event, Rectangle, Renderer, Theme, mouse};

use crate::annotations::paint::{Paint, Shape, shapes_of};
use crate::annotations::shapes::PathSegment;
use crate::annotations::{Annotation, AnnotationStore, ToolKind, text};
use crate::app::selection::{Selection, SelectionHit};
use crate::app::{AppEvent, Notice};
use crate::capture::MonitorCapture;
use crate::geometry::{Point, Rect, ResizeHandle};
use crate::render::shadow::Shadow;
use crate::ui::theme::{self, ACCENT, PANEL_BG, PANEL_BORDER, PANEL_TEXT, PROBLEM};

const SCRIM: Color = Color::from_rgba(0.0, 0.0, 0.0, 0.45);
const HANDLE_RADIUS: f32 = 5.0;

/// For drawing only images. An ordinary frame makes the GPU smooth paths on the whole screen, even
/// if it has none, and that makes animations slow on integrated GPUs. A cached one does not.
pub fn draw_images(
    renderer: &Renderer,
    size: iced::Size,
    draw: impl FnOnce(&mut canvas::Frame),
) -> Vec<canvas::Geometry> {
    vec![canvas::Cache::new().draw(renderer, size, draw)]
}

/// Blurs and shadows. Separate from `OverlayCanvas` because images render above strokes within
/// one canvas.
pub struct ImageCanvas<'a> {
    pub monitor: &'a MonitorCapture,
    pub annotations: &'a AnnotationStore,
}

pub struct CachedShadow {
    annotation: Annotation,
    /// `None` if the shadow is not on this monitor.
    image: Option<(Rect, Handle)>,
}

impl CachedShadow {
    fn new(annotation: &Annotation, visible: Rect) -> Self {
        let image = Shadow::of(annotation, visible).map(|mut shadow| {
            for pixel in shadow.image.pixels_mut().filter(|pixel| pixel[3] > 0) {
                pixel[3] = to_linear_blend(pixel[3]);
            }
            let (width, height) = shadow.image.dimensions();
            let handle = Handle::from_rgba(width, height, shadow.image.into_raw());
            (shadow.area, handle)
        });
        Self {
            annotation: annotation.clone(),
            image,
        }
    }
}

/// iced blends in linear light and the export in sRGB. This makes black look the same in both.
fn to_linear_blend(alpha: u8) -> u8 {
    let light = 1.0 - alpha as f32 / 255.0;
    ((1.0 - light.powf(2.2)) * 255.0).round() as u8
}

impl<Message> canvas::Program<Message> for ImageCanvas<'_> {
    type State = RefCell<Vec<CachedShadow>>;

    fn draw(
        &self,
        state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        draw_images(renderer, bounds.size(), |frame| {
            let to_local = |area: &Rect| to_iced_rect(area.to_local(&self.monitor.logical_rect));

            for annotation in self.annotations.iter_visible() {
                let Annotation::Blur {
                    rect,
                    preview: Some(preview),
                    ..
                } = annotation
                else {
                    continue;
                };
                let local = to_local(rect);
                frame.draw_image(
                    local,
                    Image::new(preview.blocks.clone()).filter_method(FilterMethod::Nearest),
                );
                frame.draw_image(
                    local,
                    Image::new(preview.smooth.clone())
                        .filter_method(FilterMethod::Linear)
                        .opacity(preview.smoothness),
                );
            }

            let mut shadows = state.borrow_mut();
            let mut previous = std::mem::take(&mut *shadows);
            for annotation in self.annotations.iter_visible().filter(|a| a.style().shadow) {
                let cached = previous.iter().position(|s| s.annotation == *annotation);
                let shadow = match cached {
                    Some(idx) => previous.swap_remove(idx),
                    None => CachedShadow::new(annotation, self.monitor.logical_rect),
                };
                if let Some((area, image)) = &shadow.image {
                    frame.draw_image(
                        to_local(area),
                        Image::new(image.clone()).filter_method(FilterMethod::Linear),
                    );
                }
                shadows.push(shadow);
            }
        })
    }
}

pub const SIZE_LABEL_HEIGHT: f32 = 24.0;

pub struct OverlayCanvas<'a, Message> {
    pub monitor_idx: usize,
    pub monitor: &'a MonitorCapture,
    pub selection: &'a Selection,
    pub hovered_window: Option<Rect>,
    pub picking_window: bool,
    pub annotations: &'a AnnotationStore,
    pub active_tool: ToolKind,
    pub pointer_active: bool,
    pub modifiers: Modifiers,
    pub size_label: Option<Rect>,
    pub notice: Option<Notice>,
    pub panel_open: bool,
    pub map_event: fn(AppEvent) -> Message,
}

impl<Message> canvas::Program<Message> for OverlayCanvas<'_, Message> {
    /// Whether windows were being picked at the last event.
    type State = bool;

    fn update(
        &self,
        was_picking: &mut Self::State,
        event: &Event,
        _bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<canvas::Action<Message>> {
        let started_picking = self.picking_window && !*was_picking;
        *was_picking = self.picking_window;

        match event {
            Event::Mouse(mouse::Event::ButtonPressed(
                button @ (mouse::Button::Left | mouse::Button::Right),
            )) => {
                let pos = cursor.position()?;
                Some(
                    canvas::Action::publish((self.map_event)(AppEvent::PointerDown {
                        monitor_idx: self.monitor_idx,
                        local: Point::new(pos.x, pos.y),
                        button: *button,
                    }))
                    .and_capture(),
                )
            }
            Event::Mouse(mouse::Event::CursorMoved { position })
                if self.pointer_active || self.picking_window =>
            {
                Some(canvas::Action::publish((self.map_event)(
                    AppEvent::PointerMoved {
                        monitor_idx: self.monitor_idx,
                        local: Point::new(position.x, position.y),
                    },
                )))
            }
            Event::Mouse(mouse::Event::ButtonReleased(
                button @ (mouse::Button::Left | mouse::Button::Right),
            )) if self.pointer_active => {
                let local = cursor.position().map(|pos| Point::new(pos.x, pos.y));
                Some(
                    canvas::Action::publish((self.map_event)(AppEvent::PointerUp {
                        monitor_idx: self.monitor_idx,
                        local,
                        button: *button,
                    }))
                    .and_capture(),
                )
            }
            Event::Mouse(mouse::Event::WheelScrolled { delta })
                if self.active_tool.is_drawing()
                    && (self.pointer_active || cursor.position().is_some()) =>
            {
                let dy = match delta {
                    mouse::ScrollDelta::Lines { y, .. } => *y,
                    mouse::ScrollDelta::Pixels { y, .. } => *y / 24.0,
                };
                if dy.abs() > 0.01 {
                    let step = if dy > 0.0 { 1.0 } else { -1.0 };
                    Some(
                        canvas::Action::publish((self.map_event)(AppEvent::AdjustStrokeWidth(
                            step,
                        )))
                        .and_capture(),
                    )
                } else {
                    None
                }
            }
            // Highlights the window below the pointer before it moves.
            _ if started_picking => {
                let pos = cursor.position()?;
                Some(canvas::Action::publish((self.map_event)(
                    AppEvent::PointerMoved {
                        monitor_idx: self.monitor_idx,
                        local: Point::new(pos.x, pos.y),
                    },
                )))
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

        frame.with_save(|frame| {
            frame.translate(iced::Vector::new(
                -self.monitor.logical_rect.x,
                -self.monitor.logical_rect.y,
            ));
            for shape in self.annotations.iter_visible().flat_map(shapes_of) {
                draw_shape(frame, &shape);
            }
            if let Some(Annotation::Text {
                pos,
                content,
                style,
            }) = self.annotations.active()
            {
                let (top, bottom) = text::caret(content, *pos, *style);
                frame.stroke(
                    &Path::line(to_iced_point(top), to_iced_point(bottom)),
                    Stroke::default().with_color(ACCENT).with_width(2.0),
                );
            }
            if let Some(Annotation::Blur { rect, .. }) = self.annotations.active() {
                let rect = to_iced_rect(*rect);
                frame.stroke(
                    &Path::rectangle(rect.position(), rect.size()),
                    Stroke::default().with_color(ACCENT).with_width(1.0),
                );
            }
        });

        self.draw_scrim(&mut frame);
        if let Some(window) = self.hovered_window {
            self.draw_outline(&mut frame, window);
        } else if let Some(selection) = self.selection.rect() {
            self.draw_selection(&mut frame, selection);
            if let Some(area) = self.size_label
                && selection.width >= 1.0
                && selection.height >= 1.0
            {
                self.draw_size_label(&mut frame, selection, area);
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
        if self.panel_open {
            return mouse::Interaction::Idle;
        }
        if self.selection.is_moving() {
            return mouse::Interaction::Grabbing;
        }
        if let Some(handle) = self.selection.resizing_handle() {
            return handle_cursor(handle);
        }
        if self.hovered_window.is_some() {
            return mouse::Interaction::Pointer;
        }
        if self.modifiers.alt() && self.selection.rect().is_some() && !self.pointer_active {
            return mouse::Interaction::Grab;
        }
        let Some(pos) = cursor.position() else {
            return mouse::Interaction::Crosshair;
        };
        let global = self.monitor.local_to_global(Point::new(pos.x, pos.y));
        match self.selection.hit_test(global) {
            SelectionHit::Handle(h) => handle_cursor(h),
            SelectionHit::Inside if !self.active_tool.is_drawing() => mouse::Interaction::Grab,
            _ if self.active_tool == ToolKind::Text => mouse::Interaction::Text,
            _ => mouse::Interaction::Crosshair,
        }
    }
}

impl<Message> OverlayCanvas<'_, Message> {
    fn draw_scrim(&self, frame: &mut canvas::Frame) {
        let monitor = &self.monitor.logical_rect;
        let mut fill = |x: f32, y: f32, width: f32, height: f32| {
            if width > 0.0 && height > 0.0 {
                let size = iced::Size::new(width, height);
                frame.fill_rectangle(iced::Point::new(x, y), size, SCRIM);
            }
        };

        let (w, h) = (monitor.width, monitor.height);
        let bright = self.hovered_window.or(self.selection.rect());
        let Some(hole) = bright.and_then(|area| area.intersect(monitor)) else {
            return fill(0.0, 0.0, w, h);
        };
        let hole = hole.to_local(monitor);
        fill(0.0, 0.0, w, hole.y);
        fill(0.0, hole.bottom(), w, h - hole.bottom());
        fill(0.0, hole.y, hole.x, hole.height);
        fill(hole.right(), hole.y, w - hole.right(), hole.height);
    }

    fn draw_outline(&self, frame: &mut canvas::Frame, area: Rect) {
        let local = to_iced_rect(area.to_local(&self.monitor.logical_rect));
        frame.stroke(
            &Path::rectangle(local.position(), local.size()),
            Stroke::default().with_color(ACCENT).with_width(1.8),
        );
    }

    fn draw_selection(&self, frame: &mut canvas::Frame, selection: Rect) {
        self.draw_outline(frame, selection);
        for handle in ResizeHandle::ALL {
            let center = self
                .monitor
                .global_to_local(selection.handle_position(handle));
            let circle = Path::circle(to_iced_point(center), HANDLE_RADIUS);
            frame.fill(&circle, Color::WHITE);
            frame.stroke(
                &circle,
                Stroke::default().with_color(ACCENT).with_width(1.4),
            );
        }
    }

    fn draw_size_label(&self, frame: &mut canvas::Frame, selection: Rect, area: Rect) {
        let background = Path::rounded_rectangle(
            iced::Point::new(area.x, area.y),
            iced::Size::new(area.width, area.height),
            6.0.into(),
        );
        frame.fill(&background, PANEL_BG);
        frame.stroke(
            &background,
            Stroke::default().with_color(PANEL_BORDER).with_width(1.0),
        );
        frame.fill_text(canvas::Text {
            content: label_text(selection, self.notice),
            position: iced::Point::new(area.center_x(), area.center_y()),
            color: if self.notice.is_some_and(Notice::is_problem) {
                PROBLEM
            } else {
                PANEL_TEXT
            },
            size: iced::Pixels(12.0),
            align_x: iced::advanced::text::Alignment::Center,
            align_y: iced::alignment::Vertical::Center,
            ..Default::default()
        });
    }
}

fn label_text(selection: Rect, notice: Option<Notice>) -> String {
    match notice {
        Some(notice) => notice.text().to_string(),
        None => format!("{:.0} × {:.0}", selection.width, selection.height),
    }
}

pub fn size_label_width(selection: Rect, notice: Option<Notice>) -> f32 {
    let letters = label_text(selection, notice).chars().count();
    // Digits are wider than most letters.
    let letter_width = if notice.is_some() { 6.0 } else { 7.2 };
    (letters as f32 * letter_width + 16.0).max(74.0)
}

fn to_iced_rect(r: Rect) -> Rectangle {
    Rectangle::new(
        iced::Point::new(r.x, r.y),
        iced::Size::new(r.width, r.height),
    )
}

fn to_iced_point(p: Point) -> iced::Point {
    iced::Point::new(p.x, p.y)
}

fn draw_shape(frame: &mut canvas::Frame, shape: &Shape) {
    let path = Path::new(|b| {
        for segment in &shape.path {
            match *segment {
                PathSegment::Move(p) => b.move_to(to_iced_point(p)),
                PathSegment::Line(p) => b.line_to(to_iced_point(p)),
                PathSegment::Quad(c, p) => b.quadratic_curve_to(to_iced_point(c), to_iced_point(p)),
                PathSegment::Cubic(c1, c2, p) => {
                    b.bezier_curve_to(to_iced_point(c1), to_iced_point(c2), to_iced_point(p))
                }
                PathSegment::Close => b.close(),
            }
        }
    });

    let color = theme::from_rgba(shape.color);
    match shape.paint {
        Paint::Fill => frame.fill(&path, color),
        Paint::Stroke(width) => frame.stroke(
            &path,
            Stroke {
                line_cap: LineCap::Round,
                line_join: LineJoin::Round,
                ..Stroke::default().with_color(color).with_width(width)
            },
        ),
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
