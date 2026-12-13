use super::*;
use std::{
    fs,
    path::PathBuf,
    sync::atomic::{AtomicU32, Ordering},
};
static COUNTER: AtomicU32 = AtomicU32::new(0);
pub struct Fixture(PathBuf);
impl Fixture {
    pub fn new() -> Self {
        let dir = std::env::temp_dir().join(format!(
            "MFTree-Test-{}-{}-{}",
            std::process::id(),
            storage::now(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&dir).unwrap();
        fs::write(dir.join(".mftree-test"), b"fixture").unwrap();
        Self(dir)
    }
    pub fn path(&self, name: &str) -> PathBuf {
        assert_eq!(fs::read(self.0.join(".mftree-test")).unwrap(), b"fixture");
        let path = self.0.join(name);
        assert!(path.starts_with(&self.0) && !name.contains(".."));
        path
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        if self.0.parent() == Some(std::env::temp_dir().as_path())
            && self
                .0
                .file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with("MFTree-Test-")
            && fs::read(self.0.join(".mftree-test")).is_ok_and(|b| b == b"fixture")
        {
            fs::remove_dir_all(&self.0).unwrap()
        }
    }
}
#[test]
fn scan_query_duplicates() {
    let f = Fixture::new();
    fs::create_dir_all(f.path("Звіти/日本語")).unwrap();
    fs::create_dir(f.path("Temp")).unwrap();
    fs::create_dir(f.path("Temporary")).unwrap();
    fs::write(f.path("Temp/skip"), b"0000").unwrap();
    fs::write(f.path("Temporary/empty"), b"").unwrap();
    fs::write(f.path("Звіти/日本語/Звіт.txt"), b"abc").unwrap();
    fs::write(f.path("copy.txt"), b"abc").unwrap();
    fs::write(f.path("other.txt"), b"def").unwrap();
    fs::hard_link(f.path("copy.txt"), f.path("alias.txt")).unwrap();
    let app = Arc::new(state::App::default());
    let mut job = app.begin(1, None).unwrap();
    let index = Arc::new(
        scanner::mft::tests::fixture(
            f.0.clone(),
            &[
                "Temp",
                "Temp/skip",
                "Temporary",
                "Temporary/empty",
                "Звіти",
                "Звіти/日本語",
                "Звіти/日本語/Звіт.txt",
                "copy.txt",
                "other.txt",
                "alias.txt",
            ]
            .map(String::from),
            &[f.path("Temp").to_string_lossy().to_string()],
            &mut job,
        )
        .unwrap(),
    );
    assert_eq!(index.nodes[0].size, 19);
    assert_eq!(index.summary.dirs, 3);
    assert_eq!(index.summary.files, 6);
    let mut db = rusqlite::Connection::open_in_memory().unwrap();
    storage::init(&mut db).unwrap();
    storage::record_scan(&db, &index).unwrap();
    assert_eq!(storage::history(&db, 0).unwrap()[0].bytes, "19");
    let q = analysis::Query {
        text: "ЗВІТ.txt".into(),
        ..Default::default()
    };
    let page = index.page(q, 0, None).unwrap();
    assert_eq!(page.rows.len(), 1);
    assert_eq!(page.rows[0].name, "Звіт.txt");
    let q = analysis::Query {
        large: true,
        min: 3,
        ext: "txt".into(),
        sort: "name".into(),
        asc: true,
        ..Default::default()
    };
    assert_eq!(index.page(q, 1, None).unwrap().rows[0].name, "copy.txt");
    let found = duplicates::find(index, 1, &mut job).unwrap();
    assert_eq!(found.groups.len(), 1);
    assert_eq!(found.groups[0].len(), 2);
    assert!(found.groups[0].iter().any(|c| c.stamp.links == 2));
    app.stop(Some(1));
    assert!(scanner::mft::tests::fixture(f.0.clone(), &[], &[], &mut job).is_err());
}

#[test]
fn pagination_and_cancel() {
    let f = Fixture::new();
    let root = f.path("");
    for i in 0..2105 {
        fs::write(
            root.join(format!("item-{i:04}.txt")),
            if i == 0 {
                vec![]
            } else if i == 1 {
                vec![0; 1024]
            } else {
                vec![1; 3]
            },
        )
        .unwrap();
    }
    let app = Arc::new(state::App::default());
    let mut job = app.begin(8, None).unwrap();
    assert!(app.begin(9, None).is_err());
    let index = scanner::mft::tests::fixture(
        root,
        &(0..2105)
            .map(|i| format!("item-{i:04}.txt"))
            .collect::<Vec<_>>(),
        &[],
        &mut job,
    )
    .unwrap();
    let q = analysis::Query {
        text: "item".into(),
        sort: "name".into(),
        asc: true,
        ..Default::default()
    };
    let mut names = Vec::new();
    for offset in (0..2105).step_by(250) {
        let p = index.page(q.clone(), offset, None).unwrap();
        names.extend(p.rows.into_iter().map(|r| r.name));
    }
    assert_eq!(names.len(), 2105);
    let mut unique = std::collections::HashSet::new();
    let tree = index.treemap(0).unwrap();
    assert_eq!(tree.tiles.len(), 2105);
    assert_eq!(tree.tiles[0].size, "1024");
    assert_eq!(tree.extensions[0].count, 2105);
    for start in (0..2105).step_by(310) {
        let page = index.file_tiles(0, start, 310, None).unwrap();
        assert_eq!(page.total, 2106);
        for row in page.rows {
            assert!(unique.insert(row.id));
        }
    }
    assert_eq!(unique.len(), 2106);
    let last = index.file_tiles(0, usize::MAX, 310, None).unwrap();
    assert_eq!(last.rows.last().unwrap().size, "0");
    assert_eq!(
        index
            .file_tiles(0, 0, 310, Some(last.rows[0].id))
            .unwrap()
            .offset,
        last.offset
    );
    assert!(names.windows(2).all(|v| v[0] < v[1]));
    assert!(!app.stop(Some(7)));
    assert!(app.stop(Some(8)));
    assert!(duplicates::find(Arc::new(index), 1, &mut job).is_err());
    drop(job);
    assert!(app.begin(9, None).is_ok());
}
