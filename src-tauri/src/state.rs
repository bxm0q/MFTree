use crate::{Result, scanner::Index};
use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::Instant,
};
use tauri::ipc::Channel;

#[derive(Clone, serde::Serialize, Default)]
pub struct Progress {
    pub id: u32,
    pub stage: String,
    pub files: u32,
    pub dirs: u32,
    pub skipped: u32,
    pub invalid: u32,
    pub unlinked: u32,
    pub elapsed: u64,
    pub bytes: String,
}

#[derive(Default)]
pub struct App {
    pub db: std::sync::OnceLock<std::path::PathBuf>,
    pub duplicates: Mutex<Option<Arc<crate::duplicates::Groups>>>,
    pub cleanup: Mutex<Option<Arc<crate::cleanup::Cleanup>>>,
    pub preview: Mutex<Option<crate::cleanup::Preview>>,
    pub active: Mutex<Option<(u32, Arc<AtomicBool>)>>,
    pub scan: Mutex<Option<Arc<Index>>>,
    pub allowed: Mutex<Vec<String>>,
}
impl App {
    pub fn index(&self, id: u32) -> Result<Arc<Index>> {
        self.scan
            .lock()
            .unwrap()
            .as_ref()
            .filter(|s| s.id == id)
            .cloned()
            .ok_or("Результати застаріли. Повторіть сканування".into())
    }
    pub fn stop(&self, id: Option<u32>) -> bool {
        if let Some((current, cancel)) = &*self.active.lock().unwrap()
            && id.is_none_or(|v| v == *current)
        {
            cancel.store(true, Ordering::Relaxed);
            return true;
        }
        false
    }
    pub fn begin(self: &Arc<Self>, id: u32, ch: Option<Channel<Progress>>) -> Result<Job> {
        let mut slot = self.active.lock().unwrap();
        if slot.is_some() {
            return Err("Зачекайте на завершення поточної операції".into());
        }
        let flag = Arc::new(AtomicBool::new(false));
        *slot = Some((id, flag.clone()));
        Ok(Job {
            owner: self.clone(),
            flag,
            ch,
            started: Instant::now(),
            last: 0,
            progress: Progress {
                id,
                bytes: "0".into(),
                ..Default::default()
            },
        })
    }
}
pub struct Job {
    owner: Arc<App>,
    flag: Arc<AtomicBool>,
    ch: Option<Channel<Progress>>,
    started: Instant,
    last: u64,
    pub progress: Progress,
}
impl Drop for Job {
    fn drop(&mut self) {
        *self.owner.active.lock().unwrap() = None
    }
}
impl Job {
    pub fn reset(&mut self) {
        self.progress = Progress {
            id: self.progress.id,
            ..Default::default()
        };
        self.started = Instant::now();
        self.last = 0;
    }
    pub fn check(&self) -> Result<()> {
        if self.flag.load(Ordering::Relaxed) {
            Err("Операцію скасовано".into())
        } else {
            Ok(())
        }
    }
    pub fn update(&mut self, stage: &str, bytes: u64) {
        let elapsed = self.started.elapsed().as_millis() as u64;
        if self.progress.stage != stage || elapsed >= self.last + 180 {
            self.last = elapsed;
            self.progress.stage = stage.into();
            self.progress.elapsed = elapsed;
            self.progress.bytes = bytes.to_string();
            if let Some(ch) = &self.ch {
                let _ = ch.send(self.progress.clone());
            }
        }
    }
}
