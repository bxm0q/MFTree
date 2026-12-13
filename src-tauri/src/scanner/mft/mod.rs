mod disk;
mod record;
#[cfg(test)]
pub(crate) mod tests;
mod worker;
use super::{Index, Node};
use crate::{Result, state::Job, windows};
use std::{
    collections::HashMap,
    ffi::OsString,
    io::{BufReader, Read},
    os::windows::ffi::OsStringExt,
    path::PathBuf,
    sync::Mutex,
};
pub use worker::worker;

const INVALID: &str = "Не вдалося прочитати таблицю MFT";
const LIMIT: &str = "Недостатньо пам’яті для MFT";
struct Entry {
    reference: u64,
    name: OsString,
    size: u64,
    modified: u64,
    attrs: u32,
}
pub(super) fn scan(
    root: PathBuf,
    drive: &windows::Drive,
    exclusions: &[String],
    job: &mut Job,
) -> Result<Index> {
    let pipe = worker::launch(drive, job)?;
    let mut source = BufReader::with_capacity(512 * 1024, pipe);
    decode(&mut source, drive, root, exclusions, job)
}

fn bytes<const N: usize>(input: &mut impl Read) -> Result<[u8; N]> {
    let mut buf = [0; N];
    input.read_exact(&mut buf).map_err(|_| INVALID)?;
    Ok(buf)
}
fn decode(
    input: &mut impl Read,
    drive: &windows::Drive,
    root: PathBuf,
    exclusions: &[String],
    job: &mut Job,
) -> Result<Index> {
    let whole = root == std::path::Path::new(&drive.root);
    let exclude: Vec<_> = exclusions
        .iter()
        .map(|s| PathBuf::from(s.to_lowercase()))
        .collect();
    if super::excluded(
        &PathBuf::from(root.to_string_lossy().to_lowercase()),
        &exclude,
    ) {
        return Err("Папку додано до винятків".into());
    }
    let mut children: HashMap<u64, Vec<Entry>> = HashMap::new();
    let mut total = 0u64;
    let mut count = 0usize;
    let mut memory = 0;
    let limit = windows::memory_limit();
    let mut utf16 = [0u16; 255];
    let mut buf = [0; 510];
    job.update("Читання MFT", 0);
    loop {
        job.check()?;
        match bytes::<1>(input)?[0] {
            0 => break,
            1 => (),
            2 => {
                job.progress.invalid += 1;
                job.progress.skipped += 1;
                continue;
            }
            4 => {
                let step = bytes::<1>(input)?[0];
                let code = i32::from_le_bytes(bytes(input)?);
                let reads = u32::from_le_bytes(bytes(input)?);
                let phase = if step == 1 { "NTFS" } else { "MFT" };
                return Err(format!("{INVALID} — {phase} ({code}, #{reads})"));
            }
            3 => {
                job.update("Читання MFT", total);
                continue;
            }
            _ => return Err(INVALID.into()),
        }
        let reference = u64::from_le_bytes(bytes(input)?);
        let mut parent = u64::from_le_bytes(bytes(input)?);
        if parent & record::MASK == 5 {
            parent = 5
        }
        let size = u64::from_le_bytes(bytes(input)?);
        let modified = u64::from_le_bytes(bytes(input)?);
        let attrs = u32::from_le_bytes(bytes(input)?);
        let n = bytes::<1>(input)?[0] as usize;
        input.read_exact(&mut buf[..2 * n]).map_err(|_| INVALID)?;
        // У STANDARD_INFORMATION біт 0x40000 позначає розширені атрибути (EA).
        // RECALL_ON_OPEN стосується лише переліку файлів каталогу.
        if attrs & (windows::SKIP & !0x40000) != 0 || !record::valid_name(&buf[..2 * n]) {
            job.progress.skipped += 1;
            continue;
        }
        for (dst, c) in utf16[..n].iter_mut().zip(buf.as_chunks::<2>().0.iter()) {
            *dst = u16::from_le_bytes([c[0], c[1]])
        }
        let name = OsString::from_wide(&utf16[..n]);
        memory += name.capacity() + size_of::<Node>() + size_of::<Entry>() + 72;
        if memory > limit {
            return Err(LIMIT.into());
        }
        children.try_reserve(1).map_err(|_| LIMIT)?;
        let bucket = children.entry(parent).or_default();
        bucket.try_reserve(1).map_err(|_| LIMIT)?;
        bucket.push(Entry {
            reference,
            name,
            size,
            modified,
            attrs,
        });
        count += 1;
        if attrs & 16 == 0 {
            job.progress.files += 1;
            total = total.checked_add(size).ok_or(INVALID)?
        } else {
            job.progress.dirs += 1
        }
    }
    if count > 0 && !children.contains_key(&5) {
        return Err(INVALID.into());
    }
    job.update("Побудова дерева MFT", total);
    let mut start = 5;
    for component in root.components() {
        if let std::path::Component::Normal(name) = component {
            let entries = children.get(&start).ok_or("Не вдалося прочитати папку")?;
            let found = entries
                .iter()
                .filter(|v| v.attrs & 16 != 0)
                .find(|v| v.name == name)
                .or_else(|| {
                    let key = name.to_str()?.to_lowercase();
                    let mut matches = entries.iter().filter(|v| {
                        v.attrs & 16 != 0
                            && v.name.to_str().is_some_and(|s| s.to_lowercase() == key)
                    });
                    let first = matches.next()?;
                    matches.next().is_none().then_some(first)
                })
                .ok_or("Не вдалося прочитати папку")?;
            start = found.reference;
        }
    }
    let mut nodes = Vec::new();
    nodes
        .try_reserve_exact(if whole {
            count + 1
        } else {
            count.min(4096) + 1
        })
        .map_err(|_| LIMIT)?;
    nodes.push(Node {
        name: root.clone().into_os_string(),
        attrs: 16,
        parent: 0,
        size: 0,
        modified: 0,
        files: 0,
        dirs: 0,
        first: 0,
        end: 0,
    });
    let mut tree = Index {
        history: None,
        id: job.progress.id,
        serial: drive.serial,
        root,
        nodes,
        cache: Mutex::default(),
        map_cache: Mutex::default(),
        summary: Default::default(),
    };
    let mut pending = vec![(start, 0u32)];
    let mut excluded = 0;
    while let Some((reference, parent)) = pending.pop() {
        job.check()?;
        let Some(group) = children.remove(&reference) else {
            continue;
        };
        let first = tree.nodes.len() as u32;
        let path = if exclude.is_empty() {
            PathBuf::new()
        } else {
            tree.path(parent)
        };
        tree.nodes.try_reserve(group.len()).map_err(|_| LIMIT)?;
        for item in group {
            if tree.nodes.len().is_multiple_of(4096) {
                job.check()?;
            }
            if item.attrs & 16 != 0 {
                if !exclude.is_empty()
                    && super::excluded(
                        &PathBuf::from(path.join(&item.name).to_string_lossy().to_lowercase()),
                        &exclude,
                    )
                {
                    let mut ignored = vec![item.reference];
                    while let Some(r) = ignored.pop() {
                        job.check()?;
                        excluded += 1;
                        if let Some(entries) = children.remove(&r) {
                            ignored.extend(entries.into_iter().map(|e| e.reference))
                        }
                    }
                    continue;
                }
                pending.push((item.reference, tree.nodes.len() as u32));
            }
            tree.nodes.push(Node {
                parent,
                name: item.name,
                size: item.size,
                modified: item.modified,
                attrs: item.attrs,
                files: 0,
                dirs: 0,
                first: 0,
                end: 0,
            });
        }
        let end = tree.nodes.len() as u32;
        let folder = &mut tree.nodes[parent as usize];
        folder.first = first;
        folder.end = end;
    }
    if whole {
        job.progress.unlinked = (count + 1 - tree.nodes.len()).saturating_sub(excluded) as u32;
        job.progress.skipped += job.progress.unlinked;
    }
    drop(children);
    super::finish(tree, job, total)
}
