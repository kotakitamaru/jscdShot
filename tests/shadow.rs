mod common;

use common::{drag, monitor};
use iced::mouse::Button;
use jscd_shot::annotations::{Annotation, Style, ToolKind};
use jscd_shot::app::{AppEvent, AppState};
use jscd_shot::capture::composite;
use jscd_shot::geometry::{Point, Rect};
use jscd_shot::render::export::rasterize_annotations;
use jscd_shot::render::shadow::Shadow;

const SCREEN: Rect = Rect::new(0.0, 0.0, 200.0, 200.0);

fn line(shadow: bool) -> Annotation {
    Annotation::Line {
        start: Point::new(40.0, 100.0),
        end: Point::new(160.0, 100.0),
        style: Style {
            color: [255, 0, 0, 255],
            sketchy: false,
            shadow,
            ..Style::default()
        },
    }
}

#[test]
fn shadow_darkens_the_area_below_a_shape_at_every_scale() {
    for scale in [1.0, 2.0] {
        let mon = monitor(SCREEN, scale, [255; 4]);
        let pixel_below = |shadow| {
            let (mut img, scale) = composite(std::slice::from_ref(&mon), SCREEN).unwrap();
            rasterize_annotations(&mut img, SCREEN, scale, &[line(shadow)]).unwrap();
            img.get_pixel((100.0 * scale) as u32, (104.0 * scale) as u32)
                .0
        };
        assert_eq!(pixel_below(false), [255; 4]);
        assert!(pixel_below(true)[0] < 230);
    }
}

#[test]
fn shadow_fades_out_before_the_edge_of_its_image() {
    let image = Shadow::of(&line(true), SCREEN).unwrap().image;
    let (width, height) = image.dimensions();
    let alpha = |x, y| image.get_pixel(x, y)[3];
    assert!((0..width).all(|x| alpha(x, 0) == 0 && alpha(x, height - 1) == 0));
    assert!((0..height).all(|y| alpha(0, y) == 0 && alpha(width - 1, y) == 0));
}

#[test]
fn only_annotations_with_the_option_have_a_shadow() {
    assert!(Shadow::of(&line(false), SCREEN).is_none());

    let blur = Annotation::Blur {
        rect: SCREEN,
        style: Style {
            shadow: true,
            ..Style::default()
        },
        preview: None,
    };
    assert!(Shadow::of(&blur, SCREEN).is_none());
}

#[test]
fn toggling_shadow_affects_only_new_annotations() {
    let mut state = AppState::new(vec![monitor(SCREEN, 1.0, [0; 4])]);
    let (start, end) = (Point::new(20.0, 20.0), Point::new(180.0, 180.0));
    drag(&mut state, start, end, Button::Left);
    state.handle_event(AppEvent::SelectTool(ToolKind::Arrow));

    let (start, end) = (Point::new(60.0, 60.0), Point::new(120.0, 120.0));
    drag(&mut state, start, end, Button::Left);
    state.handle_event(AppEvent::ToggleShadow);
    drag(&mut state, start, end, Button::Left);

    let shadows: Vec<bool> = state
        .annotations
        .committed()
        .iter()
        .map(|a| a.style().shadow)
        .collect();
    assert_eq!(shadows, [false, true]);
}

#[test]
fn shadow_is_skipped_where_it_cannot_be_seen() {
    let other_monitor = Rect::new(200.0, 0.0, 200.0, 200.0);
    assert!(Shadow::of(&line(true), other_monitor).is_none());
}
