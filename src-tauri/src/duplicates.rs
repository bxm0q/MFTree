use crate::{
    Result,
    analysis::Row,
    commands::{Shared, work},
    scanner::Index,
    state::{Job, Progress},
    windows::{self, files::*},
};
use serde::Serialize;
use std::{
    collections::{HashMap, HashSet},
    fs::File,
    io::Read,
    sync::Arc,
};
use tauri::ipc::Channel;
#[derive(Clone)]
pub struct CopyInfo {
    pub id: u32,
    pub stamp: Stamp,
}
pub struct Groups {
    pub id: u32,
    pub groups: Vec<Vec<CopyInfo>>,
    pub scan: Arc<Index>,
}
#[derive(Serialize)]
pub struct Group {
    group: usize,
    count: usize,
    bytes: String,
    estimate: String,
    rows: Vec<(Row, u32)>,
}
#[derive(Serialize)]
pub struct Found {
    pub id: u32,
    pub count: usize,
    pub copies: usize,
    pub estimate: String,
    pub skipped: u32,
}

fn estimate(group: &[CopyInfo]) -> u64 {
    let deletable = group
        .iter()
        .filter(|c| c.stamp.links == 1)
        .count()
        .min(group.len() - 1);
    group[0].stamp.size * deletable as u64
}
pub fn hash(
    file: &mut File,
    buffer: &mut [u8],
    job: &mut Job,
    bytes: &mut u64,
) -> Result<blake3::Hash> {
    let mut hasher = blake3::Hasher::new();
    loop {
        job.check()?;
        let n = file.read(buffer).map_err(|_| "Помилка читання")?;
        if n == 0 {
            break;
        }
        hasher.update(&buffer[..n]);
        *bytes += n as u64;
        job.update("Хешування", *bytes)
    }
    Ok(hasher.finalize())
}
pub fn find(scan: Arc<Index>, min: u64, job: &mut Job) -> Result<Groups> {
    scan.verify()?;
    job.update("Групування за розміром", 0);
    let mut ids = Vec::new();
    ids.try_reserve_exact(scan.nodes.len())
        .map_err(|_| "Недостатньо пам’яті")?;
    for (id, n) in scan.nodes.iter().enumerate() {
        if id % 4096 == 0 {
            job.check()?
        }
        if !n.dir() && n.size >= min.max(1) {
            ids.push(id as u32)
        }
    }
    ids.sort_unstable_by_key(|id| scan.nodes[*id as usize].size);
    let mut groups = Vec::new();
    let mut bytes = 0;
    let mut buffer = vec![0; 1024 * 1024];
    for chunk in ids.chunk_by(|a, b| scan.nodes[*a as usize].size == scan.nodes[*b as usize].size) {
        job.check()?;
        if chunk.len() < 2 {
            continue;
        }
        let mut unique = HashSet::new();
        let mut hashes: HashMap<blake3::Hash, Vec<CopyInfo>> = HashMap::new();
        for &id in chunk {
            job.check()?;
            let n = scan.node(id)?;
            let path = scan.path(id);
            let result = (|| -> Result<()> {
                windows::check_path(&path)?;
                let mut file = read(&path)?;
                let before = stamp(&file)?;
                if before.size != n.size
                    || before.modified != n.modified
                    || before.key.0 != scan.serial
                {
                    return Err("Файл змінено".into());
                }
                if !unique.insert(before.key) {
                    return Ok(());
                }
                let digest = hash(&mut file, &mut buffer, job, &mut bytes)?;
                if stamp(&file)? != before {
                    return Err("Файл змінено".into());
                }
                hashes
                    .entry(digest)
                    .or_default()
                    .push(CopyInfo { id, stamp: before });
                job.progress.files += 1;
                Ok(())
            })();
            if result.is_err() {
                job.progress.skipped += 1
            }
        }
        groups.extend(hashes.into_values().filter(|g| g.len() > 1));
    }
    job.check()?;
    scan.verify()?;
    groups.sort_unstable_by_key(|g| std::cmp::Reverse(estimate(g)));
    Ok(Groups {
        id: job.progress.id,
        groups,
        scan,
    })
}
#[tauri::command]
pub async fn find_duplicates(
    state: Shared<'_>,
    id: u32,
    scan: u32,
    min: u64,
    channel: Channel<Progress>,
) -> Result<Found> {
    let app = state.inner().clone();
    let mut job = app.begin(id, Some(channel))?;
    let index = app.index(scan)?;
    work(move || {
        *app.duplicates.lock().unwrap() = None;
        *app.preview.lock().unwrap() = None;
        let data = find(index, min, &mut job)?;
        let result = Found {
            id,
            count: data.groups.len(),
            copies: data.groups.iter().map(|g| g.len() - 1).sum(),
            estimate: data
                .groups
                .iter()
                .map(|g| estimate(g))
                .sum::<u64>()
                .to_string(),
            skipped: job.progress.skipped,
        };
        *app.duplicates.lock().unwrap() = Some(Arc::new(data));
        Ok(result)
    })
    .await
}
#[tauri::command]
pub fn get_duplicate_groups(
    state: Shared<'_>,
    id: u32,
    offset: usize,
    group: Option<usize>,
) -> Result<Vec<Group>> {
    let data = state
        .duplicates
        .lock()
        .unwrap()
        .clone()
        .filter(|d| d.id == id)
        .ok_or("Повторіть пошук")?;
    let start = group.unwrap_or(offset);
    Ok(data
        .groups
        .iter()
        .enumerate()
        .skip(start)
        .take(if group.is_some() { 1 } else { 25 })
        .map(|(i, g)| Group {
            group: i,
            count: g.len(),
            bytes: g[0].stamp.size.to_string(),
            estimate: estimate(g).to_string(),
            rows: if group.is_some() {
                g.iter()
                    .skip(offset)
                    .take(100)
                    .map(|c| (data.scan.row(c.id), c.stamp.links))
                    .collect()
            } else {
                vec![]
            },
        })
        .collect())
}
