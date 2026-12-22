use std::path::Path;

use jscd_shot::platform::file_uri::{file_uri, path_from_uri};

#[test]
fn file_uri_escapes_spaces_and_non_ascii() {
    assert_eq!(
        file_uri(Path::new("/home/me/My Pics/Фото_1.png")),
        "file:///home/me/My%20Pics/%D0%A4%D0%BE%D1%82%D0%BE_1.png"
    );
}

#[test]
fn paths_survive_the_trip_through_a_uri() {
    let path = Path::new("/home/me/100% Фото/~shots");
    assert_eq!(path_from_uri(&file_uri(path)).as_deref(), Some(path));
    for uri in ["https://example.com", "file:///a%", "file:///a%zz"] {
        assert_eq!(path_from_uri(uri), None, "{uri}");
    }
}
