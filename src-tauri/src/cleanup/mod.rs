pub(crate) mod safety;
#[cfg(test)]
mod tests;
use crate::{
    Result,
    commands::{Shared, work},
    scanner,
    state::{App, Job, Progress},
    storage::{self, Entry},
    windows::{
        self,
        files::*,
        recycle_bin::{self, Bin},
    },
};
use serde::Serialize;
use std::{
    collections::HashSet,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::Instant,
};
use tauri::ipc::Channel;

#[derive(Clone)]
pub struct Candidate {
    path: PathBuf,
    stamp: Stamp,
}
pub struct Selection {
    file: Candidate,
    keep: Option<Candidate>,
}
pub struct Preview {
    token: String,
    items: Vec<Selection>,
    bin: bool,
    scan: Option<i64>,
    root: String,
    created: Instant,
}
pub struct Cleanup {
    pub id: u32,
    items: Vec<Vec<Candidate>>,
    root: String,
}
#[derive(Serialize)]
pub struct Category {
    count: usize,
    bytes: String,
}
#[derive(Serialize)]
pub struct Analysis {
    id: u32,
    manual: bool,
    root: String,
    categories: Vec<Category>,
    skipped: u32,
}
#[derive(Serialize)]
pub struct CleanRow {
    id: usize,
    path: String,
    size: String,
    modified: Option<u64>,
}
#[derive(Serialize)]
pub struct Review {
    token: String,
    paths: Vec<String>,
    bytes: String,
    bin: bool,
}
#[derive(Serialize)]
pub struct Report {
    pub entry: Entry,
    errors: Vec<String>,
    saved: bool,
}

fn inspect(path: PathBuf) -> Result<Candidate> {
    windows::check_path(&path)?;
    let f = read(&path)?;
    let stamp = stamp(&f)?;
    if actual(&f)? != path || stamp.links != 1 || stamp.attrs & 5 != 0 {
        return Err("Захищений файл".into());
    }
    Ok(Candidate { path, stamp })
}

#[tauri::command]
pub async fn analyze_cleanup(
    state: Shared<'_>,
    id: u32,
    folder: Option<String>,
    channel: Channel<Progress>,
) -> Result<Analysis> {
    let app = state.inner().clone();
    let mut job = app.begin(id, Some(channel))?;
    work(move || {
        *app.preview.lock().unwrap() = None;
        *app.cleanup.lock().unwrap() = None;
        let local = safety::local()?;
        let temp = local.join("Temp");
        let manual = folder.is_some();
        let roots = if let Some(p) = folder {
            if !app.allowed.lock().unwrap().contains(&p) || Path::new(&p).parent().is_none() {
                return Err("Оберіть окрему папку".into());
            }
            vec![(PathBuf::from(p), 3)]
        } else {
            vec![(temp.clone(), 0), (local.join("CrashDumps"), 2)]
        };
        let root = if manual { roots[0].0.clone() } else { local };
        let mut items = vec![Vec::new(); 4];
        let config = storage::read(&app.db()?)?;
        let mut allocated = 0;
        let mut memory = 0;
        let budget = windows::memory_limit() / 2;
        let mut skipped = 0;
        let drive = windows::volume(&root)?;
        let index = scanner::scan(root.clone(), &drive, &config.exclusions, &mut job)?;
        for (dir, kind) in roots {
            let mut stack = if manual {
                vec![0]
            } else {
                let base = &index.nodes[0];
                (base.first..base.end)
                    .filter(|&i| {
                        let n = &index.nodes[i as usize];
                        n.dir() && n.name.eq_ignore_ascii_case(dir.file_name().unwrap())
                    })
                    .collect()
            };
            while let Some(i) = stack.pop() {
                let n = &index.nodes[i as usize];
                job.check()?;
                if n.dir() {
                    stack.extend(n.first..n.end);
                    continue;
                }
                let path = index.path(i);
                let cat = if kind == 0 {
                    let Some(date) = crate::analysis::modified(n.modified) else {
                        continue;
                    };
                    if date.saturating_add(7 * 86400000) > storage::now() as u64 {
                        continue;
                    }
                    if path.starts_with(temp.join("Diagnostics"))
                        || path.starts_with(temp.join("VSFeedback"))
                    {
                        1
                    } else {
                        0
                    }
                } else if kind == 2 {
                    if n.extension() != "dmp" {
                        continue;
                    }
                    2
                } else {
                    3
                };
                job.update("Перевірка файлів", allocated);
                if safety::protected(&path).is_err() {
                    skipped += 1;
                    continue;
                }
                match inspect(path) {
                    Ok(c) if c.stamp.modified == n.modified && c.stamp.size == n.size => {
                        memory += size_of::<Candidate>() + c.path.capacity() + 32;
                        if memory > budget || items[cat].len() >= 250000 {
                            return Err("Забагато файлів. Виберіть меншу папку".into());
                        }
                        allocated += n.size;
                        items[cat].push(c)
                    }
                    _ => skipped += 1,
                }
            }
        }
        let root = root.to_string_lossy().into_owned();
        let result = Analysis {
            id,
            manual,
            root: root.clone(),
            skipped: skipped + job.progress.skipped,
            categories: items
                .iter()
                .map(|v| Category {
                    count: v.len(),
                    bytes: v.iter().map(|c| c.stamp.size).sum::<u64>().to_string(),
                })
                .collect(),
        };
        *app.cleanup.lock().unwrap() = Some(Arc::new(Cleanup { id, items, root }));
        Ok(result)
    })
    .await
}
#[tauri::command]
pub fn get_cleanup_items(
    state: Shared<'_>,
    id: u32,
    category: usize,
    offset: usize,
) -> Result<Vec<CleanRow>> {
    let data = state
        .cleanup
        .lock()
        .unwrap()
        .clone()
        .filter(|d| d.id == id)
        .ok_or("Повторіть аналіз")?;
    let items = data.items.get(category).ok_or("Немає категорії")?;
    Ok(items
        .iter()
        .enumerate()
        .skip(offset)
        .take(100)
        .map(|(id, c)| CleanRow {
            id,
            path: c.path.to_string_lossy().into_owned(),
            size: c.stamp.size.to_string(),
            modified: crate::analysis::modified(c.stamp.modified),
        })
        .collect())
}

fn plan(
    app: &App,
    source: u32,
    category: Option<usize>,
    ids: Vec<u32>,
    bin: bool,
    job: &mut Job,
) -> Result<Preview> {
    let count = ids.len();
    let wanted: HashSet<_> = ids.into_iter().collect();
    if count == 0 || count > 250 || wanted.len() != count {
        return Err("Виберіть від 1 до 250 різних файлів".into());
    }
    let mut items = Vec::new();
    let mut scan = None;
    let root;
    if let Some(cat) = category {
        let data = app
            .cleanup
            .lock()
            .unwrap()
            .clone()
            .filter(|d| d.id == source)
            .ok_or("Повторіть аналіз очищення")?;
        root = data.root.clone();
        let list = data.items.get(cat).ok_or("Невідома категорія")?;
        for id in wanted {
            items.push(Selection {
                file: list.get(id as usize).ok_or("Файл не знайдено")?.clone(),
                keep: None,
            })
        }
    } else {
        let data = app
            .duplicates
            .lock()
            .unwrap()
            .clone()
            .filter(|d| d.id == source)
            .ok_or("Повторіть пошук дублікатів")?;
        root = data.scan.root.to_string_lossy().into_owned();
        scan = data.scan.history;
        for g in &data.groups {
            job.check()?;
            let candidate = |c: &crate::duplicates::CopyInfo| Candidate {
                path: data.scan.path(c.id),
                stamp: c.stamp.clone(),
            };
            let remain = g
                .iter()
                .find(|c| !wanted.contains(&c.id))
                .ok_or("Залиште щонайменше одну копію")?;
            for c in g.iter().filter(|c| wanted.contains(&c.id)) {
                items.push(Selection {
                    file: candidate(c),
                    keep: Some(candidate(remain)),
                })
            }
        }
    }
    if items.len() != count {
        return Err("Вибір застарів".into());
    }
    for item in &items {
        job.check()?;
        safety::checked(&item.file, false, bin)
            .map_err(|e| format!("{e} — {}", item.file.path.display()))?;
        if let Some(keep) = &item.keep {
            windows::check_path(&keep.path)?;
            if stamp(&read(&keep.path)?)? != keep.stamp {
                return Err("Копію для збереження змінено".into());
            }
        }
    }
    static NEXT: AtomicU64 = AtomicU64::new(1);
    Ok(Preview {
        token: format!(
            "{}-{}",
            storage::now(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ),
        items,
        bin,
        scan,
        root,
        created: Instant::now(),
    })
}
#[tauri::command]
pub async fn prepare_removal(
    state: Shared<'_>,
    source: u32,
    category: Option<usize>,
    ids: Vec<u32>,
    bin: bool,
) -> Result<Review> {
    let app = state.inner().clone();
    let mut job = app.begin(0, None)?;
    work(move || {
        *app.preview.lock().unwrap() = None;
        let p = plan(&app, source, category, ids, bin, &mut job)?;
        let r = Review {
            token: p.token.clone(),
            bin,
            bytes: p
                .items
                .iter()
                .map(|s| s.file.stamp.size)
                .sum::<u64>()
                .to_string(),
            paths: p
                .items
                .iter()
                .map(|s| s.file.path.to_string_lossy().into_owned())
                .collect(),
        };
        *app.preview.lock().unwrap() = Some(p);
        Ok(r)
    })
    .await
}
fn remove(item: &Selection, bin: bool, job: &mut Job) -> Result<()> {
    let _parents = safety::lock_parents(&item.file.path)?;
    let mut target = safety::checked(&item.file, true, bin)?;
    let _keep = if let Some(c) = &item.keep {
        Some(safety::validate_keep(&mut target, c, job)?)
    } else {
        None
    };
    job.check()?;
    if stamp(&target)? != item.file.stamp || actual(&target)? != item.file.path {
        return Err("Файл змінився".into());
    }
    if bin {
        windows::check_path(&item.file.path)?;
        recycle_bin::recycle(&item.file.path)
    } else {
        safety::permanent(&target)
    }
}
fn measure(path: &str) -> Option<i64> {
    windows::volume(Path::new(path)).ok()?.free.parse().ok()
}
fn invalidate(app: &App) {
    *app.scan.lock().unwrap() = None;
    *app.duplicates.lock().unwrap() = None;
    *app.cleanup.lock().unwrap() = None;
    *app.preview.lock().unwrap() = None;
}
#[tauri::command]
pub async fn execute_removal(
    state: Shared<'_>,
    token: String,
    id: u32,
    channel: Channel<Progress>,
) -> Result<Report> {
    let app = state.inner().clone();
    let mut job = app.begin(id, Some(channel))?;
    let p = app
        .preview
        .lock()
        .unwrap()
        .take()
        .filter(|p| p.token == token && p.created.elapsed().as_secs() < 180)
        .ok_or("Підтвердьте вибір повторно")?;
    work(move || {
        let db = app.db()?;
        let start = Instant::now();
        let before = measure(&p.root);
        let mut errors = Vec::new();
        let mut bytes = 0;
        let mut files = 0;
        for s in &p.items {
            if job.check().is_err() {
                errors.push("Операцію скасовано".into());
                break;
            }
            job.update("Обробка файлів", bytes);
            match remove(s, p.bin, &mut job) {
                Ok(()) => {
                    bytes += s.file.stamp.size;
                    files += 1;
                    job.progress.files = files
                }
                Err(e) => errors.push(format!("{} — {e}", s.file.path.display())),
            }
        }
        let freed = if p.bin || files == 0 {
            None
        } else {
            before
                .zip(measure(&p.root))
                .map(|(a, b)| (b - a).to_string())
        };
        let entry = Entry {
            id: 0,
            operation: if p.bin { "recycle" } else { "delete" }.into(),
            root: p.root,
            files,
            failed: p.items.len() as u32 - files,
            status: if errors.is_empty() {
                "completed"
            } else {
                "partial"
            }
            .into(),
            date: storage::now(),
            duration: start.elapsed().as_millis() as i64,
            bytes: bytes.to_string(),
            freed,
            serial: None,
        };
        let saved = storage::record_cleanup(&db, &entry, p.scan).is_ok();
        invalidate(&app);
        Ok(Report {
            entry,
            errors,
            saved,
        })
    })
    .await
}
#[tauri::command]
pub async fn get_recycle_bin_info(root: String) -> Result<Bin> {
    work(move || recycle_bin::query(&root)).await
}
#[tauri::command]
pub async fn empty_recycle_bin(state: Shared<'_>, bin: Bin) -> Result<Report> {
    let app = state.inner().clone();
    let guard = app.begin(0, None)?;
    work(move || {
        let _job = guard;
        let db = app.db()?;
        let start = Instant::now();
        let before = measure(&bin.root);
        windows::shell(|| recycle_bin::empty(&bin))?;
        let freed = before
            .zip(measure(&bin.root))
            .map(|(a, b)| (b - a).to_string());
        let entry = Entry {
            id: 0,
            operation: "empty".into(),
            root: bin.root,
            files: bin.items,
            failed: 0,
            status: "completed".into(),
            date: storage::now(),
            duration: start.elapsed().as_millis() as i64,
            bytes: bin.bytes,
            freed,
            serial: None,
        };
        let saved = storage::record_cleanup(&db, &entry, None).is_ok();
        invalidate(&app);
        Ok(Report {
            entry,
            errors: vec![],
            saved,
        })
    })
    .await
}
