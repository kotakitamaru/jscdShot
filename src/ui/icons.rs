use std::f32::consts::{PI, TAU};

use iced::widget::canvas::path::Arc;
use iced::widget::canvas::{self, LineCap, LineJoin, Path, Stroke};
use iced::{Color, Element, Length, Point, Radians, Rectangle, Renderer, Size, Theme, mouse};

use crate::annotations::ToolKind;
use crate::ui::theme::{ACCENT, PANEL_BG};

/// The side of the square that icons are drawn in.
const ICON_SIZE: f32 = 20.0;

#[derive(Debug, Clone, Copy)]
pub enum IconKind {
    Tool(ToolKind),
    Undo,
    Redo,
    Copy,
    Save,
    Close,
    Sketch,
    Shadow,
    Filled,
    Dot(f32),
    Window,
    Refresh,
    Folder,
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
        frame.scale(bounds.width / ICON_SIZE);
        let stroke = Stroke {
            style: canvas::Style::Solid(self.color),
            width: 1.5,
            line_cap: LineCap::Round,
            line_join: LineJoin::Round,
            line_dash: canvas::LineDash::default(),
        };

        match self.kind {
            IconKind::Tool(ToolKind::Select) => {
                frame.stroke(
                    &Path::line(Point::new(10.0, 2.0), Point::new(10.0, 18.0)),
                    stroke,
                );
                frame.stroke(
                    &Path::line(Point::new(2.0, 10.0), Point::new(18.0, 10.0)),
                    stroke,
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
                frame.stroke(&heads, stroke);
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
                frame.stroke(&body, stroke);
                frame.stroke(
                    &Path::line(Point::new(11.8, 5.0), Point::new(15.0, 8.2)),
                    stroke,
                );
            }
            IconKind::Tool(ToolKind::Arrow) => {
                frame.stroke(
                    &Path::line(Point::new(3.2, 16.8), Point::new(16.4, 3.6)),
                    stroke,
                );
                let head = Path::new(|b| {
                    b.move_to(Point::new(9.2, 3.2));
                    b.line_to(Point::new(16.8, 3.2));
                    b.line_to(Point::new(16.8, 10.8));
                });
                frame.stroke(&head, stroke);
            }
            IconKind::Tool(ToolKind::Line) => {
                frame.stroke(
                    &Path::line(Point::new(3.0, 17.0), Point::new(17.0, 3.0)),
                    stroke,
                );
            }
            IconKind::Tool(ToolKind::Rect) => {
                let rect = Path::rounded_rectangle(
                    Point::new(2.5, 3.5),
                    Size::new(15.0, 13.0),
                    2.0.into(),
                );
                frame.stroke(&rect, stroke);
            }
            IconKind::Tool(ToolKind::Ellipse) => {
                frame.stroke(&Path::circle(Point::new(10.0, 10.0), 7.4), stroke);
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
                frame.stroke(&drop, stroke);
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
                frame.stroke(&letter, stroke);
            }
            IconKind::Tool(ToolKind::Number) => {
                frame.stroke(&Path::circle(Point::new(10.0, 10.0), 7.4), stroke);
                let one = Path::new(|b| {
                    b.move_to(Point::new(8.2, 7.6));
                    b.line_to(Point::new(10.4, 6.0));
                    b.line_to(Point::new(10.4, 14.0));
                });
                frame.stroke(&one, stroke);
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
                frame.stroke(&path, stroke);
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
                frame.stroke(&path, stroke);
            }
            IconKind::Copy => {
                let front = Path::rounded_rectangle(
                    Point::new(6.8, 6.8),
                    Size::new(10.4, 10.4),
                    2.0.into(),
                );
                frame.stroke(&front, stroke);
                let back = Path::new(|b| {
                    b.move_to(Point::new(13.2, 6.2));
                    b.line_to(Point::new(13.2, 3.0));
                    b.line_to(Point::new(3.0, 3.0));
                    b.line_to(Point::new(3.0, 13.2));
                    b.line_to(Point::new(6.2, 13.2));
                });
                frame.stroke(&back, stroke);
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
                frame.stroke(&path, stroke);
            }
            IconKind::Close => {
                frame.stroke(
                    &Path::line(Point::new(4.2, 4.2), Point::new(15.8, 15.8)),
                    stroke,
                );
                frame.stroke(
                    &Path::line(Point::new(15.8, 4.2), Point::new(4.2, 15.8)),
                    stroke,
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
                frame.stroke(&wave, stroke);
            }
            IconKind::Shadow => {
                let front = Path::rounded_rectangle(
                    Point::new(2.8, 2.8),
                    Size::new(11.0, 11.0),
                    2.0.into(),
                );
                frame.stroke(&front, stroke);
                let shadow = Path::new(|b| {
                    b.move_to(Point::new(16.6, 7.2));
                    b.line_to(Point::new(16.6, 16.6));
                    b.line_to(Point::new(7.2, 16.6));
                });
                frame.stroke(
                    &shadow,
                    Stroke {
                        width: 3.0,
                        ..stroke
                    },
                );
            }
            IconKind::Filled => {
                let outline = Path::rounded_rectangle(
                    Point::new(2.8, 2.8),
                    Size::new(14.4, 14.4),
                    2.5.into(),
                );
                frame.stroke(&outline, stroke);
                let inside =
                    Path::rounded_rectangle(Point::new(5.6, 5.6), Size::new(8.8, 8.8), 1.0.into());
                frame.fill(&inside, self.color);
            }
            IconKind::Dot(radius) => {
                frame.fill(&Path::circle(Point::new(10.0, 10.0), radius), self.color);
            }
            IconKind::Window => {
                let outline = Path::rounded_rectangle(
                    Point::new(2.5, 3.5),
                    Size::new(15.0, 13.0),
                    2.0.into(),
                );
                frame.stroke(&outline, stroke);
                frame.stroke(
                    &Path::line(Point::new(2.5, 7.4), Point::new(17.5, 7.4)),
                    stroke,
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
                frame.stroke(&folder, stroke);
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
                frame.stroke(&arrows, stroke);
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
                frame.stroke(&outline, stroke);
                frame.stroke(&Path::circle(Point::new(10.0, 10.0), 2.6), stroke);
                if badge {
                    let corner = Point::new(15.6, 4.4);
                    frame.fill(&Path::circle(corner, 4.4), PANEL_BG);
                    frame.fill(&Path::circle(corner, 3.0), ACCENT);
                }
            }
        }

        vec![frame.into_geometry()]
    }
}
