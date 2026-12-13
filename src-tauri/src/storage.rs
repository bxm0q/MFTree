use crate::{
    Result,
    commands::{Shared, work},
    scanner::Index,
    state::App,
};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Serialize, Deserialize, Debug, PartialEq)]
pub struct Settings {
    pub theme: String,
    pub language: String,
    pub size_units: String,
    pub duplicate_min_bytes: i64,
    pub confirm_rescan: bool,
    pub confirm_history_clear: bool,
    pub exclusions: Vec<String>,
}
pub fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64
}
fn error(_: rusqlite::Error) -> String {
    "Не вдалося прочитати чи записати базу MFTree. Перевірте доступ і вільне місце.".into()
}
pub fn init(db: &mut Connection) -> rusqlite::Result<()> {
    db.execute_batch("PRAGMA foreign_keys=ON;")?;
    let version: i64 = db.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    if version < 2 {
        let tx = db.transaction()?;
        if version == 0 {
            tx.execute_batch(include_str!("../migrations/001_initial.sql"))?;
        }
        tx.execute_batch(include_str!("../migrations/002_language.sql"))?;
        tx.commit()?;
    } else if version != 2 {
        return Err(rusqlite::Error::InvalidQuery);
    }
    Ok(())
}
impl App {
    pub fn db(&self) -> Result<Connection> {
        let mut connection =
            Connection::open(self.db.get().ok_or("Сховище недоступне")?).map_err(error)?;
        init(&mut connection).map_err(error)?;
        Ok(connection)
    }
}
pub fn read(db: &Connection) -> Result<Settings> {
    let mut config=db.query_row("SELECT theme,size_units,duplicate_min_bytes,confirm_rescan,confirm_history_clear,language FROM settings WHERE id=1",[],|r|Ok(Settings{
        theme:r.get(0)?,size_units:r.get(1)?,duplicate_min_bytes:r.get(2)?,confirm_rescan:r.get(3)?,confirm_history_clear:r.get(4)?,language:r.get(5)?,exclusions:Vec::new()
    })).map_err(error)?;
    let mut stmt = db
        .prepare("SELECT path FROM scan_exclusions ORDER BY id")
        .map_err(error)?;
    config.exclusions = stmt
        .query_map([], |r| r.get(0))
        .map_err(error)?
        .collect::<rusqlite::Result<_>>()
        .map_err(error)?;
    Ok(config)
}
fn save(db: &mut Connection, s: Option<Settings>) -> Result<Settings> {
    let tx = db.transaction().map_err(error)?;
    tx.execute("DELETE FROM scan_exclusions", [])
        .map_err(error)?;
    if let Some(s) = s {
        if !matches!(s.language.as_str(), "ru" | "en" | "uk" | "pl")
            || !matches!(s.theme.as_str(), "light" | "dark" | "system")
            || !matches!(s.size_units.as_str(), "decimal" | "binary")
            || !(0..=1 << 50).contains(&s.duplicate_min_bytes)
        {
            return Err("Некоректне значення налаштувань".into());
        }
        tx.execute("UPDATE settings SET theme=?,size_units=?,duplicate_min_bytes=?,confirm_rescan=?,confirm_history_clear=?,language=?,updated_at=unixepoch() WHERE id=1",
        params![s.theme,s.size_units,s.duplicate_min_bytes,s.confirm_rescan,s.confirm_history_clear,s.language]).map_err(error)?;
        for p in s.exclusions {
            if !std::path::Path::new(&p).is_absolute() {
                return Err("Некоректний шлях".into());
            }
            tx.execute("INSERT OR IGNORE INTO scan_exclusions(path) VALUES(?)", [p])
                .map_err(error)?;
        }
    } else {
        tx.execute_batch("DELETE FROM settings; INSERT INTO settings(id) VALUES(1);")
            .map_err(error)?
    }
    tx.commit().map_err(error)?;
    read(db)
}
#[tauri::command]
pub async fn settings(state: Shared<'_>, value: Option<Settings>, reset: bool) -> Result<Settings> {
    let app = state.inner().clone();
    work(move || {
        let mut db = app.db()?;
        if reset || value.is_some() {
            save(&mut db, value)
        } else {
            read(&db)
        }
    })
    .await
}
pub fn record_scan(db: &Connection, index: &Index) -> Result<i64> {
    let p = &index.summary;
    let end = now();
    db.execute("INSERT INTO scan_history(root_path,serial,started_at,finished_at,duration_ms,file_count,directory_count,total_bytes,skipped_count,status) VALUES(?,?,?,?,?,?,?,?,?,?)",
        params![index.root.to_string_lossy(),index.serial,end-p.elapsed as i64,end,p.elapsed as i64,p.files,p.dirs,i64::try_from(index.nodes[0].size).map_err(|_|"Завеликий обсяг")?,p.skipped,if p.skipped==0{"completed"}else{"partial"}]).map_err(error)?;
    Ok(db.last_insert_rowid())
}
pub fn last(db: &Connection, d: &crate::windows::Drive) -> Option<i64> {
    db.query_row("SELECT finished_at FROM scan_history WHERE root_path=? AND serial=? ORDER BY finished_at DESC LIMIT 1",params![d.root,d.serial],|r|r.get(0)).optional().ok().flatten()
}
#[derive(Serialize)]
pub struct Entry {
    pub id: i64,
    pub operation: String,
    pub root: String,
    pub date: i64,
    pub duration: i64,
    pub files: u32,
    pub failed: u32,
    pub bytes: String,
    pub freed: Option<String>,
    pub status: String,
    pub serial: Option<u32>,
}
pub fn record_cleanup(db: &Connection, e: &Entry, scan_id: Option<i64>) -> Result<()> {
    db.execute("INSERT INTO cleanup_history(scan_id,performed_at,operation,root_path,file_count,failed_count,processed_bytes,freed_bytes,status,duration_ms) VALUES((SELECT id FROM scan_history WHERE id=?),?,?,?,?,?,?,?,?,?)",
 params![scan_id,e.date,e.operation,e.root,e.files,e.failed,e.bytes,e.freed,e.status,e.duration]).map_err(error)?;
    Ok(())
}
pub fn history(db: &Connection, offset: u32) -> Result<Vec<Entry>> {
    let mut stmt=db.prepare("SELECT id,'scan',root_path,finished_at AS date,duration_ms,file_count,skipped_count,total_bytes,NULL,status,serial FROM scan_history UNION ALL
 SELECT id,operation,root_path,performed_at,duration_ms,file_count,failed_count,processed_bytes,freed_bytes,status,NULL FROM cleanup_history ORDER BY date DESC,id DESC LIMIT 51 OFFSET ?").map_err(error)?;
    stmt.query_map([offset], |r| {
        Ok(Entry {
            id: r.get(0)?,
            operation: r.get(1)?,
            root: r.get(2)?,
            date: r.get(3)?,
            duration: r.get(4)?,
            files: r.get(5)?,
            failed: r.get(6)?,
            bytes: r.get::<_, i64>(7)?.to_string(),
            freed: r.get::<_, Option<i64>>(8)?.map(|v| v.to_string()),
            status: r.get(9)?,
            serial: r.get(10)?,
        })
    })
    .map_err(error)?
    .collect::<rusqlite::Result<_>>()
    .map_err(error)
}
#[tauri::command]
pub async fn get_history(state: Shared<'_>, offset: u32) -> Result<Vec<Entry>> {
    let app = state.inner().clone();
    work(move || {
        let items = history(&app.db()?, offset)?;
        let mut allowed = app.allowed.lock().unwrap();
        for e in &items {
            if e.operation == "scan" && !allowed.contains(&e.root) {
                allowed.push(e.root.clone())
            }
        }
        Ok(items)
    })
    .await
}
#[tauri::command]
pub async fn delete_history(state: Shared<'_>, id: Option<i64>, scan: bool) -> Result<()> {
    let app = state.inner().clone();
    work(move || {
        let mut db = app.db()?;
        if let Some(id) = id {
            db.execute(
                if scan {
                    "DELETE FROM scan_history WHERE id=?"
                } else {
                    "DELETE FROM cleanup_history WHERE id=?"
                },
                [id],
            )
            .map_err(error)?;
        } else {
            let tx = db.transaction().map_err(error)?;
            tx.execute_batch("DELETE FROM cleanup_history; DELETE FROM scan_history;")
                .map_err(error)?;
            tx.commit().map_err(error)?;
        }
        Ok(())
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn settings_round_trip() {
        let mut db = Connection::open_in_memory().unwrap();
        init(&mut db).unwrap();
        let defaults = read(&db).unwrap();
        let mut s = read(&db).unwrap();
        s.theme = "light".into();
        s.exclusions.push(r"D:\Temp".into());
        save(&mut db, Some(s)).unwrap();
        init(&mut db).unwrap();
        assert_eq!(read(&db).unwrap().theme, "light");
        assert_eq!(read(&db).unwrap().exclusions.len(), 1);
        assert_eq!(save(&mut db, None).unwrap(), defaults);
    }
}
#[test]
fn migrate_language() {
    let mut db = Connection::open_in_memory().unwrap();
    db.execute_batch(include_str!("../migrations/001_initial.sql"))
        .unwrap();
    db.execute("UPDATE settings SET theme='system'", [])
        .unwrap();
    init(&mut db).unwrap();
    let mut s = read(&db).unwrap();
    assert_eq!(s.theme, "system");
    assert_eq!(s.language, "ru");
    s.language = "pl".into();
    save(&mut db, Some(s)).unwrap();
    init(&mut db).unwrap();
    let mut s = read(&db).unwrap();
    assert_eq!(s.language, "pl");
    s.language = "bad".into();
    assert!(save(&mut db, Some(s)).is_err());
    assert_eq!(read(&db).unwrap().language, "pl");
}
