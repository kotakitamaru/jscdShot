use std::cell::RefCell;
use std::f32::consts::{PI, TAU};

use iced::widget::canvas::path::Arc;
use iced::widget::canvas::path::lyon_path::Event;
use iced::widget::canvas::{self, Path};
use iced::widget::image::Handle;
use iced::{
    Color, Element, Length, Point, Radians, Rectangle, Renderer, Size, Theme, Vector, mouse,
};

use tiny_skia::{FillRule, LineCap, LineJoin, Paint, PathBuilder, Pixmap, Stroke, Transform};

use crate::annotations::ToolKind;
use crate::ui::canvas::draw_images;
use crate::ui::theme::{ACCENT, PANEL_BG};

/// The side of the square that icons are drawn in.
const ICON_SIZE: f32 = 20.0;
const LINE_WIDTH: f32 = 1.5;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum IconKind {
    Tool(ToolKind),
    Undo,
    Redo,
    Copy,
    Save,
    CopyText,
    Close,
    Sketch,
    Shadow,
    Filled,
    Dot(f32),
    Window,
    Refresh,
    Folder,
    Sliders,
    Keyboard,
    Search,
    Globe,
    Trash,
    Gear { badge: bool },
}

pub fn icon<'a, Message: 'a>(kind: IconKind, color: Color) -> Element<'a, Message> {
    sized_icon(kind, color, ICON_SIZE)
}

pub fn sized_icon<'a, Message: 'a>(
    kind: IconKind,
    color: Color,
    size: f32,
) -> Element<'a, Message> {
    canvas::Canvas::new(IconCanvas { kind, color })
        .width(Length::Fixed(size))
        .height(Length::Fixed(size))
        .into()
}

struct IconCanvas {
    kind: IconKind,
    color: Color,
}

impl<Message> canvas::Program<Message> for IconCanvas {
    /// The last picture and what it shows.
    type State = RefCell<Option<(IconKind, Color, Handle)>>;

    fn draw(
        &self,
        state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut cached = state.borrow_mut();
        let is_current = |kind, color| kind == self.kind && color == self.color;
        let picture = match cached.take() {
            Some((kind, color, picture)) if is_current(kind, color) => picture,
            _ => self.picture(bounds.width),
        };
        *cached = Some((self.kind, self.color, picture.clone()));

        draw_images(renderer, bounds.size(), |frame| {
            frame.draw_image(Rectangle::with_size(bounds.size()), &picture);
        })
    }
}

/// Icons are pictures, because every layer with canvas paths costs a pass over the whole screen,
/// which makes animations slow on integrated GPUs.
struct Picture {
    pixels: Pixmap,
    color: Color,
    scale: f32,
}

impl Picture {
    /// Twice the size, for sharp icons on scaled monitors.
    const DETAIL: f32 = 2.0;

    fn new(color: Color, size: f32) -> Self {
        let side = (size * Self::DETAIL).ceil().max(1.0) as u32;
        Self {
            pixels: Pixmap::new(side, side).expect("the size is not zero"),
            color,
            scale: side as f32 / ICON_SIZE,
        }
    }

    fn fill(&mut self, path: &Path, color: Color) {
        if let Some(path) = to_skia(path) {
            let transform = Transform::from_scale(self.scale, self.scale);
            let paint = paint(color);
            self.pixels
                .fill_path(&path, &paint, FillRule::Winding, transform, None);
        }
    }

    fn stroke(&mut self, path: &Path, width: f32) {
        if let Some(path) = to_skia(path) {
            let stroke = Stroke {
                width,
                line_cap: LineCap::Round,
                line_join: LineJoin::Round,
                ..Stroke::default()
            };
            let transform = Transform::from_scale(self.scale, self.scale);
            self.pixels
                .stroke_path(&path, &paint(self.color), &stroke, transform, None);
        }
    }

    /// Empty pixels get the color too, or they would darken the edges when the picture is resized.
    fn into_handle(self) -> Handle {
        let [r, g, b, _] = self.color.into_rgba8();
        let pixels = self.pixels.pixels().iter().flat_map(|pixel| {
            let pixel = pixel.demultiply();
            match pixel.alpha() {
                0 => [r, g, b, 0],
                alpha => [pixel.red(), pixel.green(), pixel.blue(), alpha],
            }
        });
        let (width, height) = (self.pixels.width(), self.pixels.height());
        Handle::from_rgba(width, height, pixels.collect::<Vec<u8>>())
    }
}

fn paint(color: Color) -> Paint<'static> {
    let [r, g, b, a] = color.into_rgba8();
    let mut paint = Paint::default();
    paint.set_color_rgba8(r, g, b, a);
    paint
}

fn to_skia(path: &Path) -> Option<tiny_skia::Path> {
    let mut builder = PathBuilder::new();
    for event in path.raw() {
        match event {
            Event::Begin { at } => builder.move_to(at.x, at.y),
            Event::Line { to, .. } => builder.line_to(to.x, to.y),
            Event::Quadratic { ctrl, to, .. } => builder.quad_to(ctrl.x, ctrl.y, to.x, to.y),
            Event::Cubic {
                ctrl1, ctrl2, to, ..
            } => builder.cubic_to(ctrl1.x, ctrl1.y, ctrl2.x, ctrl2.y, to.x, to.y),
            Event::End { close: true, .. } => builder.close(),
            Event::End { .. } => {}
        }
    }
    builder.finish()
}

impl IconCanvas {
    fn picture(&self, size: f32) -> Handle {
        let mut picture = Picture::new(self.color, size);

        match self.kind {
            IconKind::Tool(ToolKind::Select) => {
                picture.stroke(
                    &Path::line(Point::new(10.0, 2.0), Point::new(10.0, 18.0)),
                    LINE_WIDTH,
                );
                picture.stroke(
                    &Path::line(Point::new(2.0, 10.0), Point::new(18.0, 10.0)),
                    LINE_WIDTH,
                );
                let heads = Path::new(|b| {
                    b.move_to(Point::new(7.2, 4.8));
                    b.line_to(Point::new(10.0, 2.0));
                    b.line_to(Point::new(12.8, 4.8));

                    b.move_to(Point::new(7.2, 15.2));
                    b.line_to(Point::new(10.0, 18.0));
                    b.line_to(Point::new(12.8, 15.2));

                    b.move_to(Point::new(4.8, 7.2));
                    b.line_to(Point::new(2.0, 10.0));
                    b.line_to(Point::new(4.8, 12.8));

                    b.move_to(Point::new(15.2, 7.2));
                    b.line_to(Point::new(18.0, 10.0));
                    b.line_to(Point::new(15.2, 12.8));
                });
                picture.stroke(&heads, LINE_WIDTH);
            }
            IconKind::Tool(ToolKind::Freehand) => {
                let body = Path::new(|b| {
                    b.move_to(Point::new(14.2, 2.6));
                    b.line_to(Point::new(17.4, 5.8));
                    b.line_to(Point::new(6.4, 16.8));
                    b.line_to(Point::new(2.4, 17.6));
                    b.line_to(Point::new(3.2, 13.6));
                    b.close();
                });
                picture.stroke(&body, LINE_WIDTH);
                picture.stroke(
                    &Path::line(Point::new(11.8, 5.0), Point::new(15.0, 8.2)),
                    LINE_WIDTH,
                );
            }
            IconKind::Tool(ToolKind::Arrow) => {
                picture.stroke(
                    &Path::line(Point::new(3.2, 16.8), Point::new(16.4, 3.6)),
                    LINE_WIDTH,
                );
                let head = Path::new(|b| {
                    b.move_to(Point::new(9.2, 3.2));
                    b.line_to(Point::new(16.8, 3.2));
                    b.line_to(Point::new(16.8, 10.8));
                });
                picture.stroke(&head, LINE_WIDTH);
            }
            IconKind::Tool(ToolKind::Line) => {
                picture.stroke(
                    &Path::line(Point::new(3.0, 17.0), Point::new(17.0, 3.0)),
                    LINE_WIDTH,
                );
            }
            IconKind::Tool(ToolKind::Rect) => {
                let rect = Path::rounded_rectangle(
                    Point::new(2.5, 3.5),
                    Size::new(15.0, 13.0),
                    2.0.into(),
                );
                picture.stroke(&rect, LINE_WIDTH);
            }
            IconKind::Tool(ToolKind::Ellipse) => {
                picture.stroke(&Path::circle(Point::new(10.0, 10.0), 7.4), LINE_WIDTH);
            }
            IconKind::Tool(ToolKind::Blur) => {
                let drop = Path::new(|b| {
                    b.move_to(Point::new(10.0, 2.4));
                    b.bezier_curve_to(
                        Point::new(13.2, 6.0),
                        Point::new(15.4, 8.7),
                        Point::new(15.4, 11.6),
                    );
                    b.bezier_curve_to(
                        Point::new(15.4, 14.6),
                        Point::new(13.0, 17.0),
                        Point::new(10.0, 17.0),
                    );
                    b.bezier_curve_to(
                        Point::new(7.0, 17.0),
                        Point::new(4.6, 14.6),
                        Point::new(4.6, 11.6),
                    );
                    b.bezier_curve_to(
                        Point::new(4.6, 8.7),
                        Point::new(6.8, 6.0),
                        Point::new(10.0, 2.4),
                    );
                    b.close();

                    b.move_to(Point::new(7.3, 11.8));
                    b.bezier_curve_to(
                        Point::new(7.3, 13.3),
                        Point::new(8.5, 14.5),
                        Point::new(10.0, 14.5),
                    );
                });
                picture.stroke(&drop, LINE_WIDTH);
            }
            IconKind::Tool(ToolKind::Text) => {
                let letter = Path::new(|b| {
                    b.move_to(Point::new(4.0, 6.2));
                    b.line_to(Point::new(4.0, 3.6));
                    b.line_to(Point::new(16.0, 3.6));
                    b.line_to(Point::new(16.0, 6.2));

                    b.move_to(Point::new(10.0, 3.6));
                    b.line_to(Point::new(10.0, 16.4));

                    b.move_to(Point::new(7.4, 16.4));
                    b.line_to(Point::new(12.6, 16.4));
                });
                picture.stroke(&letter, LINE_WIDTH);
            }
            IconKind::Tool(ToolKind::Number) => {
                picture.stroke(&Path::circle(Point::new(10.0, 10.0), 7.4), LINE_WIDTH);
                let one = Path::new(|b| {
                    b.move_to(Point::new(8.2, 7.6));
                    b.line_to(Point::new(10.4, 6.0));
                    b.line_to(Point::new(10.4, 14.0));
                });
                picture.stroke(&one, LINE_WIDTH);
            }
            IconKind::Undo => {
                let path = Path::new(|b| {
                    b.move_to(Point::new(6.8, 4.2));
                    b.line_to(Point::new(3.0, 8.0));
                    b.line_to(Point::new(6.8, 11.8));

                    b.move_to(Point::new(3.5, 8.0));
                    b.line_to(Point::new(12.2, 8.0));
                    b.bezier_curve_to(
                        Point::new(17.2, 8.0),
                        Point::new(17.2, 15.6),
                        Point::new(12.2, 15.6),
                    );
                    b.line_to(Point::new(7.2, 15.6));
                });
                picture.stroke(&path, LINE_WIDTH);
            }
            IconKind::Redo => {
                let path = Path::new(|b| {
                    b.move_to(Point::new(13.2, 4.2));
                    b.line_to(Point::new(17.0, 8.0));
                    b.line_to(Point::new(13.2, 11.8));

                    b.move_to(Point::new(16.5, 8.0));
                    b.line_to(Point::new(7.8, 8.0));
                    b.bezier_curve_to(
                        Point::new(2.8, 8.0),
                        Point::new(2.8, 15.6),
                        Point::new(7.8, 15.6),
                    );
                    b.line_to(Point::new(12.8, 15.6));
                });
                picture.stroke(&path, LINE_WIDTH);
            }
            IconKind::Copy => {
                let front = Path::rounded_rectangle(
                    Point::new(6.8, 6.8),
                    Size::new(10.4, 10.4),
                    2.0.into(),
                );
                picture.stroke(&front, LINE_WIDTH);
                let back = Path::new(|b| {
                    b.move_to(Point::new(13.2, 6.2));
                    b.line_to(Point::new(13.2, 3.0));
                    b.line_to(Point::new(3.0, 3.0));
                    b.line_to(Point::new(3.0, 13.2));
                    b.line_to(Point::new(6.2, 13.2));
                });
                picture.stroke(&back, LINE_WIDTH);
            }
            IconKind::Save => {
                let path = Path::new(|b| {
                    b.move_to(Point::new(10.0, 2.8));
                    b.line_to(Point::new(10.0, 12.4));

                    b.move_to(Point::new(6.2, 8.8));
                    b.line_to(Point::new(10.0, 12.6));
                    b.line_to(Point::new(13.8, 8.8));

                    b.move_to(Point::new(3.0, 12.8));
                    b.line_to(Point::new(3.0, 17.0));
                    b.line_to(Point::new(17.0, 17.0));
                    b.line_to(Point::new(17.0, 12.8));
                });
                picture.stroke(&path, LINE_WIDTH);
            }
            IconKind::CopyText => {
                let corners = Path::new(|b| {
                    for turn in 0..4 {
                        let at = |x: f32, y: f32| match turn {
                            0 => Point::new(x, y),
                            1 => Point::new(20.0 - y, x),
                            2 => Point::new(20.0 - x, 20.0 - y),
                            _ => Point::new(y, 20.0 - x),
                        };
                        b.move_to(at(3.0, 6.5));
                        b.line_to(at(3.0, 5.0));
                        b.quadratic_curve_to(at(3.0, 3.0), at(5.0, 3.0));
                        b.line_to(at(6.5, 3.0));
                    }
                });
                picture.stroke(&corners, LINE_WIDTH);
                for (y, right) in [(7.5, 13.5), (10.0, 13.5), (12.5, 10.5)] {
                    let line = Path::line(Point::new(6.5, y), Point::new(right, y));
                    picture.stroke(&line, LINE_WIDTH);
                }
            }
            IconKind::Close => {
                picture.stroke(
                    &Path::line(Point::new(4.2, 4.2), Point::new(15.8, 15.8)),
                    LINE_WIDTH,
                );
                picture.stroke(
                    &Path::line(Point::new(15.8, 4.2), Point::new(4.2, 15.8)),
                    LINE_WIDTH,
                );
            }
            IconKind::Sketch => {
                let wave = Path::new(|b| {
                    b.move_to(Point::new(2.5, 11.5));
                    b.bezier_curve_to(
                        Point::new(5.5, 4.5),
                        Point::new(8.0, 4.5),
                        Point::new(10.0, 10.0),
                    );
                    b.bezier_curve_to(
                        Point::new(12.0, 15.5),
                        Point::new(14.5, 15.5),
                        Point::new(17.5, 8.5),
                    );
                });
                picture.stroke(&wave, LINE_WIDTH);
            }
            IconKind::Shadow => {
                let front = Path::rounded_rectangle(
                    Point::new(2.8, 2.8),
                    Size::new(11.0, 11.0),
                    2.0.into(),
                );
                picture.stroke(&front, LINE_WIDTH);
                let shadow = Path::new(|b| {
                    b.move_to(Point::new(16.6, 7.2));
                    b.line_to(Point::new(16.6, 16.6));
                    b.line_to(Point::new(7.2, 16.6));
                });
                picture.stroke(&shadow, 3.0);
            }
            IconKind::Filled => {
                let outline = Path::rounded_rectangle(
                    Point::new(2.8, 2.8),
                    Size::new(14.4, 14.4),
                    2.5.into(),
                );
                picture.stroke(&outline, LINE_WIDTH);
                let inside =
                    Path::rounded_rectangle(Point::new(5.6, 5.6), Size::new(8.8, 8.8), 1.0.into());
                picture.fill(&inside, self.color);
            }
            IconKind::Dot(radius) => {
                picture.fill(&Path::circle(Point::new(10.0, 10.0), radius), self.color);
            }
            IconKind::Window => {
                let outline = Path::rounded_rectangle(
                    Point::new(2.5, 3.5),
                    Size::new(15.0, 13.0),
                    2.0.into(),
                );
                picture.stroke(&outline, LINE_WIDTH);
                picture.stroke(
                    &Path::line(Point::new(2.5, 7.4), Point::new(17.5, 7.4)),
                    LINE_WIDTH,
                );
            }
            IconKind::Folder => {
                let folder = Path::new(|b| {
                    b.move_to(Point::new(2.5, 5.0));
                    b.line_to(Point::new(3.5, 4.0));
                    b.line_to(Point::new(7.6, 4.0));
                    b.line_to(Point::new(9.5, 6.2));
                    b.line_to(Point::new(16.5, 6.2));
                    b.line_to(Point::new(17.5, 7.2));
                    b.line_to(Point::new(17.5, 15.5));
                    b.line_to(Point::new(16.5, 16.5));
                    b.line_to(Point::new(3.5, 16.5));
                    b.line_to(Point::new(2.5, 15.5));
                    b.close();
                });
                picture.stroke(&folder, LINE_WIDTH);
            }
            IconKind::Sliders => {
                let sliders = Path::new(|b| {
                    for (from, to) in [
                        ((3.0, 6.0), (11.0, 6.0)),
                        ((15.0, 6.0), (17.0, 6.0)),
                        ((13.0, 4.0), (13.0, 8.0)),
                        ((3.0, 14.0), (5.0, 14.0)),
                        ((9.0, 14.0), (17.0, 14.0)),
                        ((7.0, 12.0), (7.0, 16.0)),
                    ] {
                        b.move_to(from.into());
                        b.line_to(to.into());
                    }
                });
                picture.stroke(&sliders, LINE_WIDTH);
            }
            IconKind::Keyboard => {
                let outline = Path::rounded_rectangle(
                    Point::new(2.2, 5.0),
                    Size::new(15.6, 10.0),
                    2.0.into(),
                );
                picture.stroke(&outline, LINE_WIDTH);
                for x in [5.5, 8.5, 11.5, 14.5] {
                    picture.fill(&Path::circle(Point::new(x, 8.4), 0.9), self.color);
                }
                picture.stroke(
                    &Path::line(Point::new(6.5, 11.8), Point::new(13.5, 11.8)),
                    LINE_WIDTH,
                );
            }
            IconKind::Search => {
                picture.stroke(&Path::circle(Point::new(8.8, 8.8), 5.6), LINE_WIDTH);
                picture.stroke(
                    &Path::line(Point::new(13.0, 13.0), Point::new(17.0, 17.0)),
                    LINE_WIDTH,
                );
            }
            IconKind::Globe => {
                let globe = Path::new(|b| {
                    b.circle(Point::new(10.0, 10.0), 7.4);
                    b.ellipse(canvas::path::arc::Elliptical {
                        center: Point::new(10.0, 10.0),
                        radii: Vector::new(3.2, 7.4),
                        rotation: Radians(0.0),
                        start_angle: Radians(0.0),
                        end_angle: Radians(TAU),
                    });
                    b.move_to(Point::new(2.6, 10.0));
                    b.line_to(Point::new(17.4, 10.0));
                });
                picture.stroke(&globe, LINE_WIDTH);
            }
            IconKind::Trash => {
                let lines: [&[(f32, f32)]; 3] = [
                    &[(3.5, 5.5), (16.5, 5.5)],
                    &[(8.0, 5.5), (8.0, 3.5), (12.0, 3.5), (12.0, 5.5)],
                    &[(5.0, 5.5), (5.8, 16.5), (14.2, 16.5), (15.0, 5.5)],
                ];
                for line in lines {
                    let line = Path::new(|b| {
                        b.move_to(line[0].into());
                        for &point in &line[1..] {
                            b.line_to(point.into());
                        }
                    });
                    picture.stroke(&line, LINE_WIDTH);
                }
            }
            IconKind::Refresh => {
                let arrows = Path::new(|b| {
                    for turn in [0.0, PI] {
                        let at = |angle: f32, radius: f32| {
                            let angle = angle + turn;
                            Point::new(10.0 + radius * angle.cos(), 10.0 + radius * angle.sin())
                        };
                        b.move_to(at(-2.8, 6.8));
                        b.arc(Arc {
                            center: Point::new(10.0, 10.0),
                            radius: 6.8,
                            start_angle: Radians(turn - 2.8),
                            end_angle: Radians(turn - 0.5),
                        });
                        b.move_to(at(-0.95, 7.6));
                        b.line_to(at(-0.42, 6.8));
                        b.line_to(at(-0.72, 3.6));
                    }
                });
                picture.stroke(&arrows, LINE_WIDTH);
            }
            IconKind::Gear { badge } => {
                const TEETH: u8 = 8;
                let outline = Path::new(|b| {
                    for tooth in 0..TEETH {
                        let center = f32::from(tooth) * TAU / f32::from(TEETH);
                        for (offset, radius) in
                            [(-0.26, 6.1), (-0.17, 8.2), (0.17, 8.2), (0.26, 6.1)]
                        {
                            let (sin, cos) = (center + offset).sin_cos();
                            let point = Point::new(10.0 + radius * cos, 10.0 + radius * sin);
                            if tooth == 0 && offset == -0.26 {
                                b.move_to(point);
                            } else {
                                b.line_to(point);
                            }
                        }
                    }
                    b.close();
                });
                picture.stroke(&outline, LINE_WIDTH);
                picture.stroke(&Path::circle(Point::new(10.0, 10.0), 2.6), LINE_WIDTH);
                if badge {
                    let corner = Point::new(15.6, 4.4);
                    picture.fill(&Path::circle(corner, 4.4), PANEL_BG);
                    picture.fill(&Path::circle(corner, 3.0), ACCENT);
                }
            }
        }

        picture.into_handle()
    }
}
