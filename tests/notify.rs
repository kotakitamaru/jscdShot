use std::path::Path;

use jscd_shot::platform::notify::file_uri;

#[test]
fn file_uri_escapes_spaces_and_non_ascii() {
    assert_eq!(
        file_uri(Path::new("/home/me/My Pics/Фото_1.png")),
        "file:///home/me/My%20Pics/%D0%A4%D0%BE%D1%82%D0%BE_1.png"
    );
}
