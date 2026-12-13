pub mod mft;
use crate::{
    Result,
    analysis::Cache,
    state::{Job, Progress},
    windows,
};
use std::{
    ffi::OsString,
    path::{Path, PathBuf},
    sync::Mutex,
};

pub struct Node {
    pub name: OsString,
    pub parent: u32,
    pub size: u64,
    pub modified: u64,
    pub attrs: u32,
    pub files: u32,
    pub dirs: u32,
    pub first: u32,
    pub end: u32,
}
impl Node {
    pub fn dir(&self) -> bool {
        self.attrs & 16 != 0
    }
    pub fn extension(&self) -> String {
        Path::new(&self.name)
            .extension()
            .unwrap_or_default()
            .to_string_lossy()
            .to_lowercase()
    }
}
pub struct Index {
    pub history: Option<i64>,
    pub id: u32,
    pub root: PathBuf,
    pub nodes: Vec<Node>,
    pub serial: u32,
    pub summary: Progress,
    pub cache: Mutex<Option<Cache>>,
    pub map_cache: Mutex<Option<Cache>>,
}
impl Index {
    pub fn path(&self, mut id: u32) -> PathBuf {
        let mut parts = Vec::new();
        while id != 0 {
            let n = &self.nodes[id as usize];
            parts.push(&n.name);
            id = n.parent
        }
        let mut path = self.root.clone();
        for name in parts.into_iter().rev() {
            path.push(name)
        }
        path
    }
    pub fn node(&self, id: u32) -> Result<&Node> {
        self.nodes.get(id as usize).ok_or("Об’єкт відсутній".into())
    }
    pub fn verify(&self) -> Result<()> {
        if windows::volume(&self.root)?.serial != self.serial {
            return Err("Накопичувач змінено".into());
        }
        Ok(())
    }
}
fn excluded(path: &Path, exclusions: &[PathBuf]) -> bool {
    exclusions.iter().any(|e| path.starts_with(e))
}
pub fn scan(
    root: PathBuf,
    drive: &windows::Drive,
    exclusions: &[String],
    job: &mut Job,
) -> Result<Index> {
    if drive.fs != "NTFS" {
        return Err("Для сканування MFT потрібен диск NTFS".into());
    }
    windows::check_path(&root)?;
    if exclusions
        .iter()
        .any(|p| Path::new(&root.to_string_lossy().to_lowercase()).starts_with(p.to_lowercase()))
    {
        return Err("Папку додано до винятків".into());
    }
    mft::scan(root, drive, exclusions, job)
}

fn finish(mut index: Index, job: &mut Job, bytes: u64) -> Result<Index> {
    job.update("Підрахунок розмірів", bytes);
    for i in (1..index.nodes.len()).rev() {
        if i % 4096 == 0 {
            job.check()?
        }
        let (before, current) = index.nodes.split_at_mut(i);
        let n = &current[0];
        let p = &mut before[n.parent as usize];
        p.size = p.size.checked_add(n.size).ok_or("Завеликий обсяг даних")?;
        p.files += n.files + u32::from(!n.dir());
        p.dirs += n.dirs + u32::from(n.dir());
    }
    index.verify()?;
    job.check()?;
    job.progress.files = index.nodes[0].files;
    job.progress.dirs = index.nodes[0].dirs;
    job.update("Сканування завершено", index.nodes[0].size);
    index.summary = job.progress.clone();
    Ok(index)
}
