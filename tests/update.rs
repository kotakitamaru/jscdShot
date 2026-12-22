use std::path::Path;

use jscd_shot::platform::update::{UpdateState, Version, launches};

#[test]
fn versions_compare_by_number() {
    let version = |text| Version::parse(text).unwrap();
    assert!(version("v0.10.0") > version("0.9.9"));
    assert!(version("1.0.0") > version("0.99.99"));
    assert_eq!(version("v0.4.0\n"), version("0.4.0"));
    assert_eq!(version("v0.4.0").to_string(), "0.4.0");
}

#[test]
fn rejects_text_that_is_not_a_release_version() {
    for text in ["", "releases", "v1.2", "1.2.3.4", "v1.2.3-beta"] {
        assert_eq!(Version::parse(text), None, "{text}");
    }
}

#[test]
fn checks_once_a_day_and_remembers_the_skipped_version() {
    let root = std::env::temp_dir().join(format!("jscdshot-update-test-{}", std::process::id()));
    let path = root.join("jscdShot").join("skipped-update");
    let state = UpdateState::new(path.clone());
    assert!(state.is_check_due());
    assert_eq!(state.skipped(), None);

    let skipped = Version::parse("0.5.0");
    state.record_check(skipped).unwrap();
    assert!(!state.is_check_due());
    assert_eq!(state.skipped(), skipped);

    let yesterday = std::time::SystemTime::now() - std::time::Duration::from_secs(25 * 60 * 60);
    let file = std::fs::File::options().write(true).open(&path).unwrap();
    file.set_modified(yesterday).unwrap();
    assert!(state.is_check_due());
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn only_the_installed_binary_updates_itself() {
    let entry = "[Desktop Entry]\nName=jscdShot\nExec=/home/me/.local/bin/jscdShot\n";
    assert!(launches(entry, Path::new("/home/me/.local/bin/jscdShot")));
    assert!(!launches(
        entry,
        Path::new("/home/me/jscdShot/target/debug/jscdShot")
    ));
}
