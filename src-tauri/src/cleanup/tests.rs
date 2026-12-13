use super::*;
use crate::tests::Fixture;
use std::fs;
#[test]
fn protect_and_delete() {
    let f = Fixture::new();
    let path = f.path("victim.txt");
    fs::write(&path, b"one").unwrap();
    let app = Arc::new(App::default());
    let mut job = app.begin(1, None).unwrap();
    let original = Selection {
        file: inspect(path.clone()).unwrap(),
        keep: None,
    };
    safety::checked(&original.file, false, true).unwrap();
    assert!(safety::protected(Path::new(r"C:\Windows\System32\fake.txt")).is_err());
    assert!(safety::protected(Path::new(r"D:\Program Files\Test\fake.txt")).is_err());
    assert!(recycle_bin::query("").is_err());
    fs::rename(&path, f.path("renamed.txt")).unwrap();
    fs::write(&path, b"one").unwrap();
    assert!(remove(&original, false, &mut job).is_err());
    assert!(path.exists());
    let selected = Selection {
        file: inspect(path.clone()).unwrap(),
        keep: None,
    };
    let lock = read(&path).unwrap();
    assert!(remove(&selected, false, &mut job).is_err());
    drop(lock);
    remove(&selected, false, &mut job).unwrap();
    assert!(!path.exists());
}
#[test]
fn additional_stream() {
    let f = Fixture::new();
    let path = f.path("test.txt");
    fs::write(&path, b"one").unwrap();
    fs::write(f.path("test.txt:private"), b"two").unwrap();
    let file = inspect(path.clone()).unwrap();
    assert!(safety::checked(&file, true, false).is_err());
    assert!(path.exists());
}
#[test]
fn last_copy() {
    let f = Fixture::new();
    fs::write(f.path("1.txt"), b"same").unwrap();
    fs::write(f.path("2.txt"), b"same").unwrap();
    let app = Arc::new(App::default());
    let mut job = app.begin(12, None).unwrap();
    let index = Arc::new(
        scanner::mft::tests::fixture(f.path(""), &["1.txt".into(), "2.txt".into()], &[], &mut job)
            .unwrap(),
    );
    let found = crate::duplicates::find(index, 1, &mut job).unwrap();
    let ids: Vec<_> = found.groups[0].iter().map(|c| c.id).collect();
    *app.duplicates.lock().unwrap() = Some(Arc::new(found));
    assert!(plan(&app, 12, None, ids.clone(), false, &mut job).is_err());
    let mut preview = plan(&app, 12, None, vec![ids[0]], false, &mut job).unwrap();
    let selected = preview.items.pop().unwrap();
    let remaining = &selected.keep.as_ref().unwrap().path;
    fs::write(remaining, b"diff").unwrap();
    assert!(remove(&selected, false, &mut job).is_err());
    assert!(selected.file.path.exists());
}

#[test]
fn remove_one_verified_copy() {
    let f = Fixture::new();
    let keep = f.path("keep.bin");
    let duplicate = f.path("duplicate.bin");
    let data = vec![23; 1024 * 1024 + 5];
    fs::write(&keep, &data).unwrap();
    fs::write(&duplicate, &data).unwrap();
    let app = Arc::new(App::default());
    let mut job = app.begin(2, None).unwrap();
    let selected = Selection {
        file: inspect(duplicate.clone()).unwrap(),
        keep: Some(inspect(keep.clone()).unwrap()),
    };
    remove(&selected, false, &mut job).unwrap();
    assert!(!duplicate.exists());
    assert_eq!(fs::read(keep).unwrap(), data);
}
