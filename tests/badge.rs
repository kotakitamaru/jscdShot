mod common;

use common::{drag, monitor};
use iced::mouse::Button;
use jscd_shot::annotations::{Annotation, Style, ToolKind, badge};
use jscd_shot::app::{AppEvent, AppState};
use jscd_shot::geometry::{Point, Rect};
use jscd_shot::render::export::export_selection_png;

const SCREEN: Rect = Rect::new(0.0, 0.0, 400.0, 200.0);
const GRAY: [u8; 4] = [120, 120, 120, 255];

fn numbers(state: &AppState) -> Vec<(u32, Point)> {
    state
        .annotations
        .committed()
        .iter()
        .filter_map(|a| match a {
            Annotation::Number { value, center, .. } => Some((*value, *center)),
            _ => None,
        })
        .collect()
}

#[test]
fn clicks_place_increasing_numbers_and_undo_frees_the_last() {
    let mut state = AppState::new(vec![monitor(SCREEN, 1.0, GRAY)]);
    drag(
        &mut state,
        Point::new(0.0, 0.0),
        Point::new(400.0, 200.0),
        Button::Left,
    );
    state.handle_event(AppEvent::SelectTool(ToolKind::Number));

    let (a, b, c) = (
        Point::new(50.0, 50.0),
        Point::new(100.0, 50.0),
        Point::new(150.0, 60.0),
    );
    drag(&mut state, a, a, Button::Left);
    drag(&mut state, b, c, Button::Left);
    assert_eq!(numbers(&state), [(1, a), (2, c)]);

    state.handle_event(AppEvent::Undo);
    drag(&mut state, b, b, Button::Left);
    assert_eq!(numbers(&state), [(1, a), (2, b)]);
}

#[test]
fn badge_is_filled_with_readable_digits() {
    for (color, digit) in [
        ([0xFF, 0x3B, 0x30, 0xFF], [0xFF, 0xFF, 0xFF, 0xFF]),
        ([0xFF, 0xFF, 0xFF, 0xFF], [0x1C, 0x1C, 0x1E, 0xFF]),
    ] {
        for value in [8, 88, 888] {
            let center = Point::new(100.0, 100.0);
            let style = Style {
                color,
                stroke_width: 8.0,
                sketchy: false,
                seed: 1,
                ..Style::default()
            };
            let number = Annotation::Number {
                center,
                value,
                style,
            };
            let png =
                export_selection_png(&[monitor(SCREEN, 1.0, GRAY)], SCREEN, &[number]).unwrap();
            let img = image::load_from_memory(&png).unwrap().into_rgba8();

            let r = badge::radius(style.stroke_width);
            assert_eq!(img.get_pixel(100, (100.0 - r + 2.0) as u32).0, color);
            assert_eq!(img.get_pixel(100, (100.0 - r - 2.0) as u32).0, GRAY);
            let digits: Vec<_> = img
                .enumerate_pixels()
                .filter(|(_, _, p)| p.0 == digit)
                .collect();
            assert!(digits.len() > 20, "{value}");
            assert!(
                digits
                    .iter()
                    .all(|(x, y, _)| { Point::new(*x as f32, *y as f32).dist_sq(center) < r * r })
            );
        }
    }
}
