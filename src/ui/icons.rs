use iced::widget::canvas::{self, LineCap, LineJoin, Path, Stroke};
use iced::{Color, Element, Length, Point, Rectangle, Renderer, Size, Theme, mouse};

use crate::annotations::ToolKind;

#[derive(Debug, Clone, Copy)]
pub enum IconKind {
    Tool(ToolKind),
    Undo,
    Redo,
    Copy,
    Close,
    Minus,
    Plus,
    Dot(f32),
}

pub fn icon<'a, Message: 'a>(kind: IconKind, color: Color) -> Element<'a, Message> {
    canvas::Canvas::new(IconCanvas { kind, color })
        .width(Length::Fixed(16.0))
        .height(Length::Fixed(16.0))
        .into()
}

struct IconCanvas {
    kind: IconKind,
    color: Color,
}

impl<Message> canvas::Program<Message> for IconCanvas {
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
        let stroke = Stroke {
            style: canvas::Style::Solid(self.color),
            width: 1.7,
            line_cap: LineCap::Round,
            line_join: LineJoin::Round,
            line_dash: canvas::LineDash::default(),
        };

        match self.kind {
            IconKind::Tool(ToolKind::Select) => {
                frame.stroke(&Path::line(Point::new(8.0, 2.0), Point::new(8.0, 14.0)), stroke);
                frame.stroke(&Path::line(Point::new(2.0, 8.0), Point::new(14.0, 8.0)), stroke);
                let heads = Path::new(|b| {
                    b.move_to(Point::new(5.5, 4.5));
                    b.line_to(Point::new(8.0, 2.0));
                    b.line_to(Point::new(10.5, 4.5));

                    b.move_to(Point::new(5.5, 11.5));
                    b.line_to(Point::new(8.0, 14.0));
                    b.line_to(Point::new(10.5, 11.5));

                    b.move_to(Point::new(4.5, 5.5));
                    b.line_to(Point::new(2.0, 8.0));
                    b.line_to(Point::new(4.5, 10.5));

                    b.move_to(Point::new(11.5, 5.5));
                    b.line_to(Point::new(14.0, 8.0));
                    b.line_to(Point::new(11.5, 10.5));
                });
                frame.stroke(&heads, stroke);
            }
            IconKind::Tool(ToolKind::Freehand) => {
                let body = Path::new(|b| {
                    b.move_to(Point::new(11.5, 2.5));
                    b.line_to(Point::new(13.5, 4.5));
                    b.line_to(Point::new(5.5, 12.5));
                    b.line_to(Point::new(2.5, 13.5));
                    b.line_to(Point::new(3.5, 10.5));
                    b.close();
                });
                frame.stroke(&body, stroke);
                frame.stroke(&Path::line(Point::new(9.5, 4.5), Point::new(11.5, 6.5)), stroke);
            }
            IconKind::Tool(ToolKind::Arrow) => {
                frame.stroke(&Path::line(Point::new(3.0, 13.0), Point::new(12.5, 3.5)), stroke);
                let head = Path::new(|b| {
                    b.move_to(Point::new(7.0, 3.0));
                    b.line_to(Point::new(13.0, 3.0));
                    b.line_to(Point::new(13.0, 9.0));
                });
                frame.stroke(&head, stroke);
            }
            IconKind::Tool(ToolKind::Line) => {
                frame.stroke(&Path::line(Point::new(3.0, 13.0), Point::new(13.0, 3.0)), stroke);
                frame.fill(&Path::circle(Point::new(3.0, 13.0), 1.6), self.color);
                frame.fill(&Path::circle(Point::new(13.0, 3.0), 1.6), self.color);
            }
            IconKind::Tool(ToolKind::Rect) => {
                let rect = Path::rounded_rectangle(
                    Point::new(2.5, 3.5),
                    Size::new(11.0, 9.0),
                    1.2.into(),
                );
                frame.stroke(&rect, stroke);
            }
            IconKind::Tool(ToolKind::Ellipse) => {
                frame.stroke(&Path::circle(Point::new(8.0, 8.0), 5.5), stroke);
            }
            IconKind::Undo => {
                let path = Path::new(|b| {
                    b.move_to(Point::new(5.5, 3.5));
                    b.line_to(Point::new(2.5, 6.5));
                    b.line_to(Point::new(5.5, 9.5));

                    b.move_to(Point::new(3.0, 6.5));
                    b.line_to(Point::new(9.5, 6.5));
                    b.bezier_curve_to(
                        Point::new(13.5, 6.5),
                        Point::new(13.5, 12.5),
                        Point::new(9.5, 12.5),
                    );
                    b.line_to(Point::new(5.5, 12.5));
                });
                frame.stroke(&path, stroke);
            }
            IconKind::Redo => {
                let path = Path::new(|b| {
                    b.move_to(Point::new(10.5, 3.5));
                    b.line_to(Point::new(13.5, 6.5));
                    b.line_to(Point::new(10.5, 9.5));

                    b.move_to(Point::new(13.0, 6.5));
                    b.line_to(Point::new(6.5, 6.5));
                    b.bezier_curve_to(
                        Point::new(2.5, 6.5),
                        Point::new(2.5, 12.5),
                        Point::new(6.5, 12.5),
                    );
                    b.line_to(Point::new(10.5, 12.5));
                });
                frame.stroke(&path, stroke);
            }
            IconKind::Copy => {
                let front = Path::rounded_rectangle(
                    Point::new(5.5, 5.5),
                    Size::new(8.0, 8.0),
                    1.2.into(),
                );
                frame.stroke(&front, stroke);
                let back = Path::new(|b| {
                    b.move_to(Point::new(10.5, 5.0));
                    b.line_to(Point::new(10.5, 3.5));
                    b.line_to(Point::new(3.5, 3.5));
                    b.line_to(Point::new(3.5, 10.5));
                    b.line_to(Point::new(5.0, 10.5));
                });
                frame.stroke(&back, stroke);
            }
            IconKind::Close => {
                frame.stroke(&Path::line(Point::new(3.5, 3.5), Point::new(12.5, 12.5)), stroke);
                frame.stroke(&Path::line(Point::new(12.5, 3.5), Point::new(3.5, 12.5)), stroke);
            }
            IconKind::Minus => {
                frame.stroke(&Path::line(Point::new(3.5, 8.0), Point::new(12.5, 8.0)), stroke);
            }
            IconKind::Plus => {
                frame.stroke(&Path::line(Point::new(3.5, 8.0), Point::new(12.5, 8.0)), stroke);
                frame.stroke(&Path::line(Point::new(8.0, 3.5), Point::new(8.0, 12.5)), stroke);
            }
            IconKind::Dot(radius) => {
                frame.fill(&Path::circle(Point::new(8.0, 8.0), radius), self.color);
            }
        }

        vec![frame.into_geometry()]
    }
}
