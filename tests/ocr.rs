use jscd_shot::ocr::Area;
use jscd_shot::ocr::alphabet::Alphabet;
use jscd_shot::ocr::layout::arrange;

fn piece(x: u32, y: u32, text: &str) -> (Area, String) {
    let (width, height) = (100, 20);
    let area = Area {
        x,
        y,
        width,
        height,
    };
    (area, text.to_string())
}

#[test]
fn alphabet_comes_from_letters_that_only_one_has() {
    assert_eq!(Alphabet::of("мова"), Some(Alphabet::Cyrillic));
    assert_eq!(Alphabet::of("Rust"), Some(Alphabet::Latin));
    assert_eq!(Alphabet::of("Руthоn"), Some(Alphabet::Latin));
    assert_eq!(Alphabet::of("ОСатӀ"), Some(Alphabet::Latin));
    assert_eq!(Alphabet::of("рос"), None);
    assert_eq!(Alphabet::of("2010"), None);
}

#[test]
fn lookalike_letters_change_to_the_alphabet_of_the_word() {
    assert_eq!(Alphabet::Cyrillic.unify("cиcтeмa"), "система");
    assert_eq!(Alphabet::Latin.unify("Руthоn"), "Python");
}

#[test]
fn pieces_of_a_line_go_from_left_to_right() {
    let pieces = vec![
        piece(200, 13, "world"),
        piece(0, 40, "second"),
        piece(0, 10, "hello"),
    ];
    assert_eq!(arrange(pieces), "hello world\nsecond");
}

#[test]
fn a_wider_distance_starts_a_paragraph() {
    let pieces = [(0, "a"), (26, "b"), (52, "c"), (94, "d"), (120, "e")];
    let pieces = pieces.map(|(y, text)| piece(0, y, text));
    assert_eq!(arrange(pieces.into()), "a\nb\nc\n\nd\ne");
}
