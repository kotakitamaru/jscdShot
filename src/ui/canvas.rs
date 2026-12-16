use iced::widget::canvas::{self, Image, LineCap, LineJoin, Path, Stroke};
use iced::keyboard::Modifiers;
use iced::widget::image::FilterMethod;
use iced::{Color, Event, Rectangle, Renderer, Theme, mouse};

use crate::annotations::badge;
use crate::annotations::rough::{self, RoughStroke};
use crate::annotations::shapes;
use crate::annotations::text::{self, PathSegment};
use crate::annotations::{Annotation, AnnotationStore, Style, ToolKind};
use crate::app::AppEvent;
use crate::geometry::{Point, ResizeHandle};
use crate::platform::MonitorCapture;
use crate::selection::{Selection, SelectionHit};

const ACCENT: Color = Color::from_rgb(0.22, 0.74, 0.97);
const SCRIM: Color = Color::from_rgba(0.0, 0.0, 0.0, 0.45);
const HANDLE_RADIUS: f32 = 5.0;

/// Separate from `OverlayCanvas` because images render above strokes within one canvas.
pub struct BlurCanvas<'a> {
    pub monitor: &'a MonitorCapture,
    pub annotations: &'a AnnotationStore,
}

impl<Message> canvas::Program<Message> for BlurCanvas<'_> {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        for annotation in self.annotations.iter_visible() {
            let Annotation::Blur {
                rect,
                preview: Some(preview),
                ..
            } = annotation
            else {
                continue;
            };
            let local = to_iced_rect(rect.to_local(&self.monitor.logical_rect));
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
        vec![frame.into_geometry()]
    }
}

pub struct OverlayCanvas<'a, Message> {
    pub monitor_idx: usize,
    pub monitor: &'a MonitorCapture,
    pub selection: &'a Selection,
    pub annotations: &'a AnnotationStore,
    pub active_tool: ToolKind,
    pub pointer_active: bool,
    pub modifiers: Modifiers,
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
            Event::Mouse(mouse::Event::CursorMoved { position }) if self.pointer_active => {
                Some(canvas::Action::publish((self.map_event)(
                    AppEvent::PointerMoved {
                        monitor_idx: self.monitor_idx,
                        local: Point::new(position.x, position.y),
                    },
                )))
            }
            Event::Mouse(mouse::Event::ButtonReleased(
                button @ (mouse::Button::Left | mouse::Button::Right),
            )) if self.pointer_active =>
            {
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

        frame.with_save(|frame| {
            frame.translate(iced::Vector::new(
                -self.monitor.logical_rect.x,
                -self.monitor.logical_rect.y,
            ));
            for annotation in self.annotations.iter_visible() {
                draw_annotation(frame, annotation);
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

        if let Some(sel) = self.selection.rect() {
            let local = sel.to_local(&self.monitor.logical_rect);
            let border = Path::rectangle(
                iced::Point::new(local.x, local.y),
                iced::Size::new(local.width, local.height),
            );
            frame.stroke(&border, Stroke::default().with_color(ACCENT).with_width(1.8));

            for handle in ResizeHandle::ALL {
                let p = self.monitor.global_to_local(sel.handle_position(handle));
                if p.x >= -HANDLE_RADIUS
                    && p.x <= w + HANDLE_RADIUS
                    && p.y >= -HANDLE_RADIUS
                    && p.y <= h + HANDLE_RADIUS
                {
                    let circle = Path::circle(iced::Point::new(p.x, p.y), HANDLE_RADIUS);
                    frame.fill(&circle, Color::WHITE);
                    frame.stroke(&circle, Stroke::default().with_color(ACCENT).with_width(1.4));
                }
            }

            if self.show_badge && sel.width >= 1.0 && sel.height >= 1.0 {
                let label = format!("{:.0} × {:.0}", sel.width, sel.height);
                let badge_w = (label.len() as f32 * 7.2 + 16.0).max(74.0);
                let badge_h = 24.0;
                let margin = 8.0;

                let bx = local.x.clamp(margin, (w - badge_w - margin).max(margin));
                let by = if local.y - badge_h - margin >= margin {
                    local.y - badge_h - margin
                } else {
                    (local.y + margin).clamp(margin, (h - badge_h - margin).max(margin))
                };

                let bg = Path::rounded_rectangle(
                    iced::Point::new(bx, by),
                    iced::Size::new(badge_w, badge_h),
                    6.0.into(),
                );
                frame.fill(&bg, Color::from_rgba(0.13, 0.145, 0.175, 0.88));
                frame.stroke(
                    &bg,
                    Stroke::default()
                        .with_color(Color::from_rgba(1.0, 1.0, 1.0, 0.14))
                        .with_width(1.0),
                );
                frame.fill_text(canvas::Text {
                    content: label,
                    position: iced::Point::new(bx + 9.0, by + 5.0),
                    color: Color::from_rgba(0.92, 0.94, 0.97, 0.95),
                    size: iced::Pixels(12.0),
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
        if let Some(handle) = self.selection.resizing_handle() {
            return handle_cursor(handle);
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

fn to_iced_color(rgba: [u8; 4]) -> Color {
    Color::from_rgba8(rgba[0], rgba[1], rgba[2], rgba[3] as f32 / 255.0)
}

fn to_iced_rect(r: crate::geometry::Rect) -> Rectangle {
    Rectangle::new(
        iced::Point::new(r.x, r.y),
        iced::Size::new(r.width, r.height),
    )
}

fn to_iced_point(p: Point) -> iced::Point {
    iced::Point::new(p.x, p.y)
}

fn stroke_for(style: Style) -> Stroke<'static> {
    Stroke {
        style: canvas::Style::Solid(to_iced_color(style.color)),
        width: style.stroke_width,
        line_cap: LineCap::Round,
        line_join: LineJoin::Round,
        line_dash: canvas::LineDash::default(),
    }
}

fn draw_rough_strokes(frame: &mut canvas::Frame, strokes: &[RoughStroke], mut style: Style) {
    style.stroke_width = (style.stroke_width * 0.85).max(1.0);
    let stroke = stroke_for(style);
    for rs in strokes {
        if rs.segments.is_empty() {
            continue;
        }
        let path = Path::new(|b| {
            b.move_to(to_iced_point(rs.start));
            for seg in &rs.segments {
                b.bezier_curve_to(
                    to_iced_point(seg.c1),
                    to_iced_point(seg.c2),
                    to_iced_point(seg.to),
                );
            }
        });
        frame.stroke(&path, stroke);
    }
}

fn fill_outline(frame: &mut canvas::Frame, outline: &[PathSegment], color: [u8; 4]) {
    let path = Path::new(|b| {
        for segment in outline {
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
    frame.fill(&path, to_iced_color(color));
}

fn draw_annotation(frame: &mut canvas::Frame, annotation: &Annotation) {
    match annotation {
        Annotation::Blur { .. } => {}
        Annotation::Text {
            pos,
            content,
            style,
        } => {
            let outline = text::outline(content, *pos, *style);
            fill_outline(frame, &outline, style.color);
        }
        Annotation::Number {
            center,
            value,
            style,
        } => {
            let badge = badge::number_badge(*center, *value, *style);
            fill_outline(frame, &badge.circle, style.color);
            draw_rough_strokes(frame, &badge.ring, badge.ring_style);
            fill_outline(frame, &badge.digits, badge.digit_color);
        }
        Annotation::Freehand {
            points,
            times_ms,
            style,
        } => {
            if points.len() < 2 {
                return;
            }
            if style.sketchy {
                if let Some(outline) =
                    rough::freehand_outline(points, times_ms, style.stroke_width)
                {
                    let path = Path::new(|b| {
                        b.move_to(to_iced_point(outline.start));
                        for seg in &outline.segments {
                            b.bezier_curve_to(
                                to_iced_point(seg.c1),
                                to_iced_point(seg.c2),
                                to_iced_point(seg.to),
                            );
                        }
                        b.close();
                    });
                    frame.fill(&path, to_iced_color(style.color));
                }
                return;
            }
            let path = Path::new(|b| {
                b.move_to(to_iced_point(points[0]));
                for p in &points[1..] {
                    b.line_to(to_iced_point(*p));
                }
            });
            frame.stroke(&path, stroke_for(*style));
        }
        Annotation::Line { start, end, style } => {
            if style.sketchy {
                let strokes = rough::rough_line(*start, *end, style.stroke_width, style.seed);
                draw_rough_strokes(frame, &strokes, *style);
                return;
            }
            let path = Path::line(to_iced_point(*start), to_iced_point(*end));
            frame.stroke(&path, stroke_for(*style));
        }
        Annotation::Arrow { start, end, style } => {
            if style.sketchy {
                let strokes = rough::rough_arrow(*start, *end, style.stroke_width, style.seed);
                draw_rough_strokes(frame, &strokes, *style);
                return;
            }
            let Some(geo) = shapes::arrow_geometry(*start, *end, style.stroke_width) else {
                return;
            };
            let shaft = Path::line(to_iced_point(*start), to_iced_point(geo.shaft_end));
            frame.stroke(&shaft, stroke_for(*style));

            let head = Path::new(|b| {
                b.move_to(to_iced_point(geo.head[0]));
                b.line_to(to_iced_point(geo.head[1]));
                b.line_to(to_iced_point(geo.head[2]));
                b.close();
            });
            frame.fill(&head, to_iced_color(style.color));
        }
        Annotation::Rect { rect, style } => {
            if style.sketchy {
                let strokes = rough::rough_rect(*rect, style.stroke_width, style.seed);
                draw_rough_strokes(frame, &strokes, *style);
                return;
            }
            let path = Path::rectangle(
                iced::Point::new(rect.x, rect.y),
                iced::Size::new(rect.width, rect.height),
            );
            frame.stroke(&path, stroke_for(*style));
        }
        Annotation::Ellipse { rect, style } => {
            if rect.width < 0.5 || rect.height < 0.5 {
                return;
            }
            if style.sketchy {
                let strokes = rough::rough_ellipse(*rect, style.stroke_width, style.seed);
                draw_rough_strokes(frame, &strokes, *style);
                return;
            }
            let (start, segs) = shapes::ellipse_beziers(*rect);
            let path = Path::new(|b| {
                b.move_to(to_iced_point(start));
                for s in segs {
                    b.bezier_curve_to(
                        to_iced_point(s.c1),
                        to_iced_point(s.c2),
                        to_iced_point(s.to),
                    );
                }
                b.close();
            });
            frame.stroke(&path, stroke_for(*style));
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
