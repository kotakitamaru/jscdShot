use std::fs::{self, File};
use std::time::{Duration, SystemTime};

use jscd_shot::app::PackStatus;
use jscd_shot::ocr::pack::Pack;
use jscd_shot::platform::packs::PackStore;

#[test]
fn status_follows_the_files() {
    let dir = std::env::temp_dir().join(format!("jscdshot-packs-test-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let store = PackStore::new(dir.clone());
    let pack = Pack::Latin;
    assert_eq!(store.status(pack), PackStatus::Missing);

    let unfinished = File::create(store.unfinished_path(pack)).unwrap();
    unfinished.set_len(pack.size() / 2).unwrap();
    let PackStatus::Downloading(share) = store.status(pack) else {
        panic!("the file has just changed");
    };
    assert!((share - 0.5).abs() < 0.01);

    let long_ago = SystemTime::now() - Duration::from_secs(60);
    unfinished.set_modified(long_ago).unwrap();
    assert_eq!(store.status(pack), PackStatus::Missing);
    store.cancel(pack);
    assert!(!store.unfinished_path(pack).exists());

    fs::write(store.path(pack), "").unwrap();
    assert_eq!(store.status(pack), PackStatus::Installed);
    assert_eq!(store.status(Pack::Cyrillic), PackStatus::Missing);
    store.remove(pack).unwrap();
    assert_eq!(store.status(pack), PackStatus::Missing);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn packs_are_found_by_their_name() {
    for pack in Pack::ALL {
        assert_eq!(Pack::from_name(pack.name()), Some(pack));
    }
    assert_eq!(Pack::from_name("../Latin"), None);
}
