mod common;

use common::monitor;
use jscd_shot::annotations::{Annotation, Style};
use jscd_shot::capture::composite;
use jscd_shot::geometry::Rect;
use jscd_shot::render::export::rasterize_annotations;

const SCREEN: Rect = Rect::new(0.0, 0.0, 200.0, 200.0);
const AREA: Rect = Rect::new(40.0, 40.0, 120.0, 120.0);
const RED: [u8; 4] = [255, 0, 0, 255];
const WHITE: [u8; 4] = [255; 4];

#[test]
fn filled_shapes_hide_everything_inside() {
    for sketchy in [true, false] {
        let style = |filled| Style {
            color: RED,
            sketchy,
            filled,
            ..Style::default()
        };
        let pixel = |annotation, x, y| {
            let mon = monitor(SCREEN, 1.0, WHITE);
            let (mut img, scale) = composite(&[mon], SCREEN).unwrap();
            rasterize_annotations(&mut img, SCREEN, scale, &[annotation]).unwrap();
            img.get_pixel(x, y).0
        };
        let rect = |filled| Annotation::Rect {
            rect: AREA,
            style: style(filled),
        };
        let ellipse = |filled| Annotation::Ellipse {
            rect: AREA,
            style: style(filled),
        };

        assert_eq!(pixel(rect(true), 100, 100), RED);
        assert_eq!(pixel(rect(true), 50, 50), RED);
        assert_eq!(pixel(rect(false), 100, 100), WHITE);

        assert_eq!(pixel(ellipse(true), 100, 100), RED);
        assert_eq!(pixel(ellipse(true), 45, 45), WHITE);
        assert_eq!(pixel(ellipse(false), 100, 100), WHITE);
    }
}
