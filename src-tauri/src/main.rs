#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod analysis;
mod cleanup;
mod commands;
mod duplicates;
mod scanner;
mod state;
mod storage;
#[cfg(test)]
mod tests;
mod treemap;
mod windows;

use commands::*;
use std::sync::Arc;
use tauri::Manager;
type Result<T> = std::result::Result<T, String>;

fn main() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|s| s == "--mft-worker") {
        if scanner::mft::worker(&args[1..]).is_err() {
            std::process::exit(1)
        }
        return;
    }
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|tauri| {
            let app = Arc::new(state::App::default());
            if let Ok(dir) = tauri.path().app_local_data_dir()
                && std::fs::create_dir_all(&dir).is_ok()
            {
                let _ = app.db.set(dir.join("mftree.db"));
                let _ = app.db();
            }
            tauri.manage(app);
            Ok(())
        })
        .on_window_event(|w, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                let app = w.state::<Arc<state::App>>().inner().clone();
                if app.stop(None) {
                    api.prevent_close();
                    let window = w.clone();
                    std::thread::spawn(move || {
                        while app.active.lock().unwrap().is_some() {
                            std::thread::sleep(std::time::Duration::from_millis(60))
                        }
                        let _ = window.close();
                    });
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            cleanup::analyze_cleanup,
            cleanup::get_cleanup_items,
            cleanup::prepare_removal,
            cleanup::execute_removal,
            cleanup::get_recycle_bin_info,
            cleanup::empty_recycle_bin,
            duplicates::find_duplicates,
            duplicates::get_duplicate_groups,
            storage::settings,
            storage::get_history,
            storage::delete_history,
            list_drives,
            choose_folder,
            start_scan,
            cancel_operation,
            get_treemap,
            get_file_tiles,
            get_directory,
            show_in_explorer
        ])
        .run(tauri::generate_context!())
        .expect("Не вдалося запустити MFTree");
}
