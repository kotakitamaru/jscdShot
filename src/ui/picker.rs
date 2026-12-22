use std::cell::RefCell;

use iced::widget::canvas::{self, Canvas, Image, Path, Stroke};
use iced::widget::image::Handle;
use iced::widget::{column, row, stack, text_input};
use iced::{
    Background, Border, Color, Element, Event, Length, Padding, Point, Rectangle, Renderer, Theme,
    mouse,
};

use crate::app::{AppEvent, AppState};
use crate::color::Hsv;
use crate::ui::icons::{IconKind, sized_icon};
use crate::ui::settings::{MUTED, TEXT_SIZE, control};
use crate::ui::theme::{self, ACCENT, PANEL_BORDER, PANEL_TEXT};
use crate::ui::toolbar::with_tip;

const SHADES_HEIGHT: f32 = 130.0;
const HUES_HEIGHT: f32 = 16.0;
const CODE_HEIGHT: f32 = 30.0;
const SPACING: f32 = 9.0;
const MARKER_RADIUS: f32 = 7.0;
const FIELD_BG: Color = Color::from_rgb(0.09, 0.106, 0.129);

#[derive(Debug, Clone, Copy, PartialEq)]
enum Area {
    /// Saturation from left to right, brightness from bottom to top.
    Shades,
    Hues,
}

impl Area {
    fn height(self) -> f32 {
        match self {
            Area::Shades => SHADES_HEIGHT,
            Area::Hues => HUES_HEIGHT,
        }
    }

    /// The color at a place given from 0 to 1. The part this area does not show comes from `hsv`.
    fn color_at(self, x: f32, y: f32, hsv: Hsv) -> Hsv {
        match self {
            Area::Shades => Hsv {
                saturation: x,
                value: 1.0 - y,
                ..hsv
            },
            Area::Hues => Hsv {
                hue: x * 360.0,
                ..hsv
            },
        }
    }

    fn place_of(self, hsv: Hsv) -> (f32, f32) {
        match self {
            Area::Shades => (hsv.saturation, 1.0 - hsv.value),
            Area::Hues => (hsv.hue / 360.0, 0.5),
        }
    }
}

pub fn view<'a, Message: Clone + 'a>(
    state: &'a AppState,
    map_event: fn(AppEvent) -> Message,
) -> Element<'a, Message> {
    let hsv = state.palette.hsv();
    let area = |area: Area| {
        let height = Length::Fixed(area.height());
        stack![
            Canvas::new(Colors { area, hue: hsv.hue })
                .width(Length::Fill)
                .height(height),
            Canvas::new(Marker {
                area,
                hsv,
                map_event
            })
            .width(Length::Fill)
            .height(height),
        ]
    };

    let code = text_input("#RRGGBB", state.palette.code())
        .on_input(move |typed| map_event(AppEvent::EditColorCode(typed)))
        .size(TEXT_SIZE)
        .padding(Padding::from([6, 10]))
        .style(|_theme, status| text_input::Style {
            background: Background::Color(FIELD_BG),
            border: Border {
                color: if matches!(status, text_input::Status::Focused { .. }) {
                    ACCENT
                } else {
                    PANEL_BORDER
                },
                width: 1.0,
                radius: 7.0.into(),
            },
            icon: MUTED,
            placeholder: MUTED,
            value: PANEL_TEXT,
            selection: ACCENT.scale_alpha(0.4),
        });
    let reset = state.palette.original().map(|_| {
        let icon = sized_icon(IconKind::Undo, PANEL_TEXT, 16.0);
        let button = control(icon, Some(map_event(AppEvent::ResetColor)), false);
        with_tip(button.height(CODE_HEIGHT), "Back to the original color")
    });

    column![
        area(Area::Shades),
        area(Area::Hues),
        row![code].push(reset).spacing(6),
    ]
    .spacing(SPACING)
    .into()
}

/// Only the colors of an area. The marker needs its own canvas, because images render above
/// everything else within one canvas.
struct Colors {
    area: Area,
    hue: f32,
}

impl<Message> canvas::Program<Message> for Colors {
    /// The hue of the last image.
    type State = RefCell<Option<(f32, Handle)>>;

    fn draw(
        &self,
        state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut cached = state.borrow_mut();
        let is_current = |hue: f32| self.area == Area::Hues || hue == self.hue;
        let image = match cached.take().filter(|(hue, _)| is_current(*hue)) {
            Some((_, image)) => image,
            None => self.image(bounds.width as u32, bounds.height as u32),
        };
        *cached = Some((self.hue, image.clone()));

        let mut frame = canvas::Frame::new(renderer, bounds.size());
        frame.draw_image(
            Rectangle::with_size(bounds.size()),
            Image {
                border_radius: 8.0.into(),
                ..Image::new(image)
            },
        );
        vec![frame.into_geometry()]
    }
}

impl Colors {
    fn image(&self, width: u32, height: u32) -> Handle {
        let base = Hsv {
            hue: self.hue,
            saturation: 1.0,
            value: 1.0,
        };
        let place = |pixel: u32, size: u32| pixel as f32 / (size.max(2) - 1) as f32;
        let pixels: Vec<u8> = (0..height)
            .flat_map(|y| (0..width).map(move |x| (x, y)))
            .flat_map(|(x, y)| {
                self.area
                    .color_at(place(x, width), place(y, height), base)
                    .to_rgba()
            })
            .collect();
        Handle::from_rgba(width, height, pixels)
    }
}

struct Marker<Message> {
    area: Area,
    hsv: Hsv,
    map_event: fn(AppEvent) -> Message,
}

impl<Message> canvas::Program<Message> for Marker<Message> {
    /// Whether the marker is being dragged.
    type State = bool;

    fn update(
        &self,
        is_dragging: &mut Self::State,
        event: &Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<canvas::Action<Message>> {
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))
                if cursor.is_over(bounds) =>
            {
                *is_dragging = true;
            }
            Event::Mouse(mouse::Event::CursorMoved { .. }) if *is_dragging => {}
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                *is_dragging = false;
                return None;
            }
            _ => return None,
        }
        let position = cursor.position_from(bounds.position())?;
        let x = (position.x / bounds.width).clamp(0.0, 1.0);
        let y = (position.y / bounds.height).clamp(0.0, 1.0);
        let color = self.area.color_at(x, y, self.hsv);
        let event = (self.map_event)(AppEvent::PickColor(color));
        Some(canvas::Action::publish(event).and_capture())
    }

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let inside = |place: f32, size: f32| {
            let edge = MARKER_RADIUS + 1.0;
            (place * size).clamp(edge, (size - edge).max(edge))
        };
        let (x, y) = self.area.place_of(self.hsv);
        let center = Point::new(inside(x, bounds.width), inside(y, bounds.height));
        let color = match self.area {
            Area::Shades => self.hsv,
            Area::Hues => Hsv {
                saturation: 1.0,
                value: 1.0,
                ..self.hsv
            },
        };

        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let circle = Path::circle(center, MARKER_RADIUS);
        frame.fill(&circle, Color::BLACK.scale_alpha(0.5));
        let ring = Path::circle(center, MARKER_RADIUS - 1.5);
        frame.fill(&ring, theme::from_rgba(color.to_rgba()));
        frame.stroke(
            &ring,
            Stroke::default().with_color(Color::WHITE).with_width(2.0),
        );
        vec![frame.into_geometry()]
    }

    fn mouse_interaction(
        &self,
        is_dragging: &Self::State,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> mouse::Interaction {
        if *is_dragging || cursor.is_over(bounds) {
            mouse::Interaction::Crosshair
        } else {
            mouse::Interaction::None
        }
    }
}
