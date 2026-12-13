use crate::{
    Result,
    analysis::{Page, Query},
    scanner,
    state::{App, Progress},
    windows,
};
use std::{path::PathBuf, sync::Arc};
use tauri::{AppHandle, State, ipc::Channel};
use tauri_plugin_dialog::DialogExt;

pub type Shared<'a> = State<'a, Arc<App>>;
pub async fn work<T: Send + 'static>(f: impl FnOnce() -> Result<T> + Send + 'static) -> Result<T> {
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|_| "Завдання перервано")?
}
#[tauri::command]
pub async fn list_drives(state: Shared<'_>) -> Result<Vec<windows::Drive>> {
    let app = state.inner().clone();
    work(move || {
        let mut drives = windows::drives();
        if let Ok(db) = app.db() {
            for d in &mut drives {
                d.last = crate::storage::last(&db, d)
            }
        }
        Ok(drives)
    })
    .await
}

#[tauri::command]
pub async fn choose_folder(app: AppHandle, state: Shared<'_>) -> Result<Option<String>> {
    let db = state.inner().clone();
    let folder = work(move || {
        let config = crate::storage::read(&db.db()?)?;
        let title = match config.language.as_str() {
            "uk" => "Оберіть папку",
            "pl" => "Wybierz folder",
            "en" => "Choose a folder",
            _ => "Выберите папку",
        };
        let Some(file) = app.dialog().file().set_title(title).blocking_pick_folder() else {
            return Ok(None);
        };
        let path = file.into_path().map_err(|_| "Невідомий шлях")?;
        if windows::volume(&path)?.fs != "NTFS" {
            return Err("Для сканування MFT потрібен диск NTFS".into());
        }
        windows::check_path(&path)?;
        Ok(Some(
            path.to_str()
                .ok_or("Непідтримуване ім’я папки")?
                .to_string(),
        ))
    })
    .await?;
    if let Some(p) = &folder {
        state.allowed.lock().unwrap().push(p.clone())
    }
    Ok(folder)
}
#[derive(serde::Serialize)]
pub struct Summary {
    root: String,
    progress: Progress,
    saved: bool,
    serial: u32,
}
#[tauri::command]
pub async fn start_scan(
    state: Shared<'_>,
    id: u32,
    root: String,
    serial: Option<u32>,
    channel: Channel<Progress>,
) -> Result<Summary> {
    let app = state.inner().clone();
    let mut job = app.begin(id, Some(channel))?;
    work(move || {
        let path = PathBuf::from(&root);
        let drive = windows::volume(&path)?;
        if serial.is_some_and(|s| s != drive.serial) {
            return Err("Накопичувач змінено".into());
        }
        if drive.root != root && !app.allowed.lock().unwrap().contains(&root) {
            return Err("Виберіть папку в системному вікні".into());
        }
        *app.scan.lock().unwrap() = None;
        *app.duplicates.lock().unwrap() = None;
        *app.preview.lock().unwrap() = None;
        let db = app.db()?;
        let config = crate::storage::read(&db)?;
        let mut index = scanner::scan(path, &drive, &config.exclusions, &mut job)?;
        index.history = crate::storage::record_scan(&db, &index).ok();
        let saved = index.history.is_some();
        let progress = index.summary.clone();
        *app.scan.lock().unwrap() = Some(Arc::new(index));
        Ok(Summary {
            root,
            progress,
            saved,
            serial: drive.serial,
        })
    })
    .await
}
#[tauri::command]
pub fn cancel_operation(state: Shared<'_>, id: u32) {
    state.stop(Some(id));
}
#[tauri::command]
pub async fn get_treemap(state: Shared<'_>, id: u32, parent: u32) -> Result<crate::treemap::Tree> {
    let app = state.inner().clone();
    work(move || app.index(id)?.treemap(parent)).await
}
#[tauri::command]
pub async fn get_file_tiles(
    state: Shared<'_>,
    id: u32,
    parent: u32,
    offset: usize,
    limit: usize,
    focus: Option<u32>,
) -> Result<crate::analysis::MapPage> {
    let app = state.inner().clone();
    work(move || app.index(id)?.file_tiles(parent, offset, limit, focus)).await
}
#[tauri::command]
pub async fn get_directory(
    state: Shared<'_>,
    id: u32,
    query: Query,
    offset: usize,
    focus: Option<u32>,
) -> Result<Page> {
    let app = state.inner().clone();
    work(move || app.index(id)?.page(query, offset, focus)).await
}
#[tauri::command]
pub async fn show_in_explorer(state: Shared<'_>, id: u32, item: u32, open: bool) -> Result<()> {
    let index = state.index(id)?;
    work(move || {
        index.verify()?;
        index.node(item)?;
        windows::show(&index.path(item), open)
    })
    .await
}
