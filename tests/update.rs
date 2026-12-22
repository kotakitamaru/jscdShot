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
fn checks_once_a_day_and_offers_newer_versions_until_skipped() {
    let dir = std::env::temp_dir().join(format!("jscdshot-update-test-{}", std::process::id()));
    let state = UpdateState::new(dir.clone());
    assert!(state.is_check_due());
    assert_eq!(state.available(), None);

    state.record_check(Version::current()).unwrap();
    assert!(!state.is_check_due());
    assert_eq!(state.available(), None);

    let newer = Version::parse("99.0.0").unwrap();
    state.record_check(newer).unwrap();
    assert_eq!(state.available(), Some(newer));
    state.skip(newer).unwrap();
    assert_eq!(state.available(), None);
    let newest = Version::parse("99.0.1").unwrap();
    state.record_check(newest).unwrap();
    assert_eq!(state.available(), Some(newest));

    let yesterday = std::time::SystemTime::now() - std::time::Duration::from_secs(25 * 60 * 60);
    let file = std::fs::File::options()
        .write(true)
        .open(dir.join("latest-version"))
        .unwrap();
    file.set_modified(yesterday).unwrap();
    assert!(state.is_check_due());
    std::fs::remove_dir_all(dir).unwrap();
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
