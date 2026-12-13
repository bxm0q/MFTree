use super::*;
use crate::state::App;
use std::sync::Arc;
struct Image(Vec<u8>);
impl disk::Source for Image {
    fn record(&mut self, index: u64, buf: &mut [u8]) -> std::io::Result<u64> {
        for id in (16..=index).rev() {
            let p = id as usize * 1024;
            let r = &self.0[p..p + 1024];
            if r[22] & 1 == 0 {
                continue;
            }
            put32(buf, 8, 1024);
            buf[12..1036].copy_from_slice(r);
            return Ok(id);
        }
        Ok(5)
    }
}

fn put(b: &mut [u8], p: usize, v: u16) {
    b[p..p + 2].copy_from_slice(&v.to_le_bytes())
}
fn put32(b: &mut [u8], p: usize, v: u32) {
    b[p..p + 4].copy_from_slice(&v.to_le_bytes())
}
fn put64(b: &mut [u8], p: usize, v: u64) {
    b[p..p + 8].copy_from_slice(&v.to_le_bytes())
}
fn attr(kind: u32, data: &[u8]) -> Vec<u8> {
    let n = (24 + data.len()).next_multiple_of(8);
    let mut b = vec![0; n];
    put32(&mut b, 0, kind);
    put32(&mut b, 4, n as u32);
    put32(&mut b, 16, data.len() as u32);
    put(&mut b, 20, 24);
    b[24..24 + data.len()].copy_from_slice(data);
    b
}
fn name(parent: u64, s: &str) -> Vec<u8> {
    let mut b = vec![0; 66];
    put64(&mut b, 0, parent);
    b[64] = s.encode_utf16().count() as u8;
    b[65] = 1;
    b.extend(s.encode_utf16().flat_map(u16::to_le_bytes));
    attr(0x30, &b)
}
fn record(flags: u16, attrs: &[Vec<u8>]) -> Vec<u8> {
    let mut b = vec![0; 1024];
    b[..4].copy_from_slice(b"FILE");
    put(&mut b, 4, 48);
    put(&mut b, 6, 3);
    put(&mut b, 16, 2);
    put(&mut b, 18, 1);
    put(&mut b, 20, 56);
    put(&mut b, 22, flags);
    let mut offset = 56;
    for a in attrs {
        b[offset..offset + a.len()].copy_from_slice(a);
        offset += a.len()
    }
    put32(&mut b, offset, u32::MAX);
    put32(&mut b, 24, offset as u32 + 8);
    put(&mut b, 48, 123);
    put(&mut b, 510, 123);
    put(&mut b, 1022, 123);
    b
}
fn mapping() -> Vec<u8> {
    let mut a = vec![0; 72];
    put32(&mut a, 0, 0x80);
    put32(&mut a, 4, 72);
    a[8] = 1;
    put64(&mut a, 24, 19);
    put(&mut a, 32, 64);
    put64(&mut a, 48, 20480);
    a[64..71].copy_from_slice(&[0x11, 16, 10, 0x11, 4, 247, 0]);
    a
}
#[test]
fn mft_to_tree() {
    let mut image = vec![0; 26 * 1024];
    let mut write = |i: usize, b: &[u8]| image[i * 1024..i * 1024 + 1024].copy_from_slice(b);

    let dir = 16 | (2u64 << 48);
    let mut info = [0u8; 72];
    put32(&mut info, 32, 0x40000);
    write(16, &record(3, &[attr(0x10, &info), name(5, "Звіти")]));
    write(17, &record(1, &[name(dir, "тест.txt"), attr(0x80, b"abc")]));
    write(18, &record(1, &[name(5, "large.bin"), mapping()]));
    write(19, &record(0, &[name(5, "deleted"), attr(0x80, b"omit")]));
    let geometry = disk::Geometry {
        record: 1024,
        length: 20480,
    };
    let mut wire = Vec::new();
    disk::stream(&mut Image(image), &geometry, &mut wire).unwrap();
    let drive = windows::volume(&std::env::temp_dir()).unwrap();
    let app = Arc::new(App::default());
    let mut job = app.begin(1, None).unwrap();
    let index = decode(
        &mut wire.as_slice(),
        &drive,
        PathBuf::from(&drive.root),
        &[],
        &mut job,
    )
    .unwrap();
    assert_eq!(index.summary.files, 2);
    assert_eq!(index.nodes[0].size, 20483);
    assert_eq!(index.nodes[3].size, 3);
    let tree = index.treemap(0).unwrap();
    assert_eq!(tree.tiles.len(), 3);
    let tile = tree.tiles.iter().find(|t| t.id == Some(3)).unwrap();
    assert_eq!(tile.parent, index.nodes[3].parent);
    assert_eq!(tile.ext.as_deref(), Some("txt"));
    assert_eq!(tree.extensions[0].size, "20480");
    assert!(index.path(3).ends_with(r"Звіти\тест.txt"));
    job.reset();
    let folder = PathBuf::from(&drive.root).join("Звіти");
    let sub = decode(&mut wire.as_slice(), &drive, folder.clone(), &[], &mut job).unwrap();
    assert_eq!(sub.summary.files, 1);
    assert_eq!(sub.summary.skipped, 0);
    assert_eq!(sub.path(1), folder.join("тест.txt"));
    job.reset();
    let exclude = format!("{}Звіти", drive.root);
    let index = decode(
        &mut wire.as_slice(),
        &drive,
        PathBuf::from(&drive.root),
        &[exclude],
        &mut job,
    )
    .unwrap();
    assert_eq!(index.summary.files, 1);
    assert_eq!(index.nodes[0].size, 20480);
    assert!(
        decode(
            &mut &wire[..wire.len() - 1],
            &drive,
            PathBuf::from(&drive.root),
            &[],
            &mut job
        )
        .is_err()
    );
}
#[test]
fn reject_non_ntfs_before_launch() {
    let root = std::env::temp_dir();
    let mut drive = windows::volume(&root).unwrap();
    let app = Arc::new(App::default());
    let mut job = app.begin(8, None).unwrap();
    for fs in ["exFAT", "FAT32"] {
        drive.fs = fs.into();
        let err = super::super::scan(root.clone(), &drive, &[], &mut job)
            .err()
            .unwrap();
        assert!(err.contains("NTFS"));
    }
}

#[test]
fn sector_tail_is_not_a_marker_by_itself() {
    let mut b = record(1, &[mapping()]);
    put(&mut b, 1022, 42);
    let copy = b.clone();
    record::fixup(&mut b).unwrap();
    assert_eq!(b, copy);
    put(&mut b, 1022, 123);
    put(&mut b, 50, 34);
    record::fixup(&mut b).unwrap();
    assert_eq!(record::word(&b, 510).unwrap(), 34);
}

#[test]
fn reject_bad_attributes() {
    let mut b = record(1, &[mapping()]);
    b[4] = 1;
    assert!(record::fixup(&mut b).is_err());

    let b = record(1, &[name(5, "..")]);
    assert!(record::Meta::default().collect(&b).is_err());
    for n in 0..b.len() {
        let mut part = b[..n].to_vec();
        let _ = record::fixup(&mut part);
        let _ = record::Meta::default().collect(&part);
    }
}
#[test]
fn hardlinks_and_stale_reference() {
    let mut image = vec![0; 26 * 1024];
    let mut write = |i: usize, b: &[u8]| image[i * 1024..i * 1024 + 1024].copy_from_slice(b);

    let mut alias = name(5, "SHORT~1");
    alias[24 + 65] = 2;
    let mut file = record(
        1,
        &[name(5, "one"), name(5, "two"), alias, attr(0x80, b"1234")],
    );
    put(&mut file, 18, 2);
    write(16, &file);
    write(17, &record(3, &[name(5, "folder")]));
    write(
        18,
        &record(1, &[name(17 | (1u64 << 48), "stale"), attr(0x80, b"old")]),
    );
    let geometry = disk::Geometry {
        record: 1024,
        length: 20480,
    };
    let mut wire = vec![];
    disk::stream(&mut Image(image), &geometry, &mut wire).unwrap();
    let drive = windows::volume(&std::env::temp_dir()).unwrap();
    let app = Arc::new(App::default());
    let mut job = app.begin(9, None).unwrap();
    let index = decode(
        &mut wire.as_slice(),
        &drive,
        PathBuf::from(&drive.root),
        &[],
        &mut job,
    )
    .unwrap();
    assert_eq!(index.summary.files, 2);
    assert_eq!(index.nodes[0].size, 8);
    assert_eq!(index.summary.skipped, 1);
    assert!(app.stop(Some(9)));
    assert!(
        decode(
            &mut wire.as_slice(),
            &drive,
            PathBuf::from(&drive.root),
            &[],
            &mut job
        )
        .is_err()
    );
}
#[test]
#[ignore = "Синтетичний образ MFT у пам’яті, без доступу до сирого тому"]
fn synthetic_benchmark() {
    let count = 100_000;
    let bytes = (count + 16) * 1024;
    let mut image = vec![0; bytes];
    for i in 0..count {
        let offset = (16 + i) * 1024;
        let r = record(
            1,
            &[name(5, &format!("file-{i:06}.txt")), attr(0x80, b"abc")],
        );
        image[offset..offset + 1024].copy_from_slice(&r);
    }
    let drive = windows::volume(&std::env::temp_dir()).unwrap();
    let geometry = disk::Geometry {
        record: 1024,
        length: bytes as u64,
    };
    let app = Arc::new(App::default());
    let mut job = app.begin(1, None).unwrap();
    let mut wire = Vec::new();
    let mut source = Image(image);
    let now = std::time::Instant::now();
    disk::stream(&mut source, &geometry, &mut wire).unwrap();
    let parsed = now.elapsed();
    let index = decode(
        &mut wire.as_slice(),
        &drive,
        PathBuf::from(&drive.root),
        &[],
        &mut job,
    )
    .unwrap();
    let elapsed = now.elapsed();
    assert_eq!(index.summary.files, count as u32);
    assert_eq!(index.nodes[0].size, 3 * count as u64);
    println!("records={count} parse={parsed:?} total={elapsed:?}");
    let tree = index.treemap(0).unwrap();
    assert!(tree.tiles.len() <= 24000);
    assert_eq!(tree.extensions[0].count, count as u32);
    assert_eq!(tree.tiles.iter().filter(|t| t.id.is_none()).count(), 1);
    let shown = tree
        .tiles
        .iter()
        .map(|t| t.size.parse::<u64>().unwrap())
        .sum::<u64>();
    assert_eq!(shown, index.nodes[0].size);
}
#[cfg(test)]
pub(crate) fn fixture(
    root: PathBuf,
    names: &[String],
    exclude: &[String],
    job: &mut Job,
) -> Result<Index> {
    use std::os::windows::{ffi::OsStrExt, fs::MetadataExt};
    let drive = windows::volume(&root)?;
    let mut wire = Vec::new();
    let mut dirs = HashMap::new();
    dirs.insert(PathBuf::from(&drive.root), 5u64);
    let mut paths: Vec<_> = root
        .ancestors()
        .filter(|p| p.file_name().is_some())
        .map(PathBuf::from)
        .collect();
    paths.reverse();
    paths.push(root.join(".mftree-test"));
    paths.extend(names.iter().map(|s| root.join(s)));
    for (i, path) in paths.into_iter().enumerate() {
        let id = i as u64 + 16;
        let parent = dirs[path.parent().unwrap()];
        let meta = path.metadata().unwrap();
        if meta.is_dir() {
            dirs.insert(path.clone(), id);
        }
        let name: Vec<_> = path
            .file_name()
            .unwrap()
            .encode_wide()
            .flat_map(u16::to_le_bytes)
            .collect();
        let data = record::Meta {
            attrs: meta.file_attributes(),
            modified: meta.last_write_time(),
            size: Some(if meta.is_dir() { 0 } else { meta.file_size() }),
            names: vec![(parent, name)],
        };
        disk::emit(&mut wire, id, &data).unwrap();
    }
    wire.push(0);
    decode(&mut wire.as_slice(), &drive, root, exclude, job)
}
