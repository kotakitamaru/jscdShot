use jscd_shot::save::save_png;

#[test]
fn saves_into_new_directory_without_overwriting() {
    let root = std::env::temp_dir().join(format!("jscdshot-save-test-{}", std::process::id()));
    let dir = root.join("nested");

    let first = save_png(&dir, b"first").unwrap();
    let second = save_png(&dir, b"second").unwrap();

    assert_ne!(first, second);
    assert_eq!(std::fs::read(&first).unwrap(), b"first");
    assert_eq!(std::fs::read(&second).unwrap(), b"second");
    assert_eq!(first.extension().unwrap(), "png");

    std::fs::remove_dir_all(root).unwrap();
}
