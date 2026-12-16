use std::sync::LazyLock;

use ttf_parser::{Face, GlyphId, OutlineBuilder};

use crate::annotations::Style;
use crate::geometry::Point;

const LINE_HEIGHT: f32 = 1.25;
const CAP_HEIGHT: f32 = 0.7;

static HAND_DRAWN: LazyLock<Face<'static>> =
    LazyLock::new(|| load(include_bytes!("../../assets/fonts/Pangolin-Regular.ttf")));
static CLEAN: LazyLock<Face<'static>> =
    LazyLock::new(|| load(include_bytes!("../../assets/fonts/FiraSans-Medium.ttf")));

fn load(bytes: &'static [u8]) -> Face<'static> {
    Face::parse(bytes, 0).expect("bundled font is valid")
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PathSegment {
    Move(Point),
    Line(Point),
    Quad(Point, Point),
    Cubic(Point, Point, Point),
    Close,
}

pub fn font_size(stroke_width: f32) -> f32 {
    14.0 + stroke_width * 2.5
}

/// Glyph outlines of `content`. `pos` is the left end of the first line, at half letter height.
pub fn outline(content: &str, pos: Point, style: Style) -> Vec<PathSegment> {
    sized_outline(content, pos, font_size(style.stroke_width), style.sketchy)
}

/// Single-line outlines centered on `center`, shrunk to fit `max_width`.
pub fn centered_outline(
    content: &str,
    center: Point,
    max_size: f32,
    max_width: f32,
    sketchy: bool,
) -> Vec<PathSegment> {
    let width = layout(content, Point::default(), max_size, sketchy, |_, _, _, _| {}).x;
    let fit = (max_width / width.max(0.1)).min(1.0);
    let pos = Point::new(center.x - width * fit * 0.5, center.y);
    sized_outline(content, pos, max_size * fit, sketchy)
}

fn sized_outline(content: &str, pos: Point, size: f32, sketchy: bool) -> Vec<PathSegment> {
    let mut builder = Outline::default();
    layout(content, pos, size, sketchy, |face, glyph, origin, scale| {
        builder.origin = origin;
        builder.scale = scale;
        face.outline_glyph(glyph, &mut builder);
    });
    builder.segments
}

/// Top and bottom of the text cursor after the last character.
pub fn caret(content: &str, pos: Point, style: Style) -> (Point, Point) {
    let size = font_size(style.stroke_width);
    let end = layout(content, pos, size, style.sketchy, |_, _, _, _| {});
    (
        Point::new(end.x, end.y - size * 0.9),
        Point::new(end.x, end.y + size * 0.2),
    )
}

fn layout(
    content: &str,
    pos: Point,
    size: f32,
    sketchy: bool,
    mut place: impl FnMut(&Face<'static>, GlyphId, Point, f32),
) -> Point {
    let mut pen = Point::new(pos.x, pos.y + size * CAP_HEIGHT * 0.5);
    for c in content.chars() {
        if c == '\n' {
            pen = Point::new(pos.x, pen.y + size * LINE_HEIGHT);
            continue;
        }
        let (face, glyph) = find_glyph(c, sketchy);
        let scale = size / face.units_per_em() as f32;
        place(face, glyph, pen, scale);
        pen.x += face.glyph_hor_advance(glyph).unwrap_or(0) as f32 * scale;
    }
    pen
}

fn find_glyph(c: char, sketchy: bool) -> (&'static Face<'static>, GlyphId) {
    let faces: [&'static Face<'static>; 2] = if sketchy {
        [&HAND_DRAWN, &CLEAN]
    } else {
        [&CLEAN, &HAND_DRAWN]
    };
    faces
        .into_iter()
        .find_map(|face| face.glyph_index(c).map(|glyph| (face, glyph)))
        .unwrap_or((faces[0], GlyphId(0)))
}

#[derive(Default)]
struct Outline {
    segments: Vec<PathSegment>,
    origin: Point,
    scale: f32,
}

impl Outline {
    fn point(&self, x: f32, y: f32) -> Point {
        Point::new(
            self.origin.x + x * self.scale,
            self.origin.y - y * self.scale,
        )
    }
}

impl OutlineBuilder for Outline {
    fn move_to(&mut self, x: f32, y: f32) {
        self.segments.push(PathSegment::Move(self.point(x, y)));
    }

    fn line_to(&mut self, x: f32, y: f32) {
        self.segments.push(PathSegment::Line(self.point(x, y)));
    }

    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        self.segments
            .push(PathSegment::Quad(self.point(x1, y1), self.point(x, y)));
    }

    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        self.segments.push(PathSegment::Cubic(
            self.point(x1, y1),
            self.point(x2, y2),
            self.point(x, y),
        ));
    }

    fn close(&mut self) {
        self.segments.push(PathSegment::Close);
    }
}
