use crate::Result;
use ::windows::{
    Win32::{
        Storage::FileSystem::*,
        System::{Com::*, SystemInformation::*},
        UI::{Shell::*, WindowsAndMessaging::SW_SHOWNORMAL},
    },
    core::{HSTRING, w},
};
use std::{
    fs,
    os::windows::fs::MetadataExt,
    path::{Path, PathBuf},
};

pub mod files;
pub mod recycle_bin;
pub const SKIP: u32 = 0x400 | 0x1000 | 0x40000 | 0x400000;
#[derive(serde::Serialize)]
pub struct Drive {
    pub root: String,
    pub label: String,
    pub fs: String,
    pub total: String,
    pub free: String,
    pub serial: u32,
    pub last: Option<i64>,
    pub fixed: bool,
}

pub fn volume(path: &Path) -> Result<Drive> {
    let text = path.to_str().ok_or("Некоректний шлях")?;
    let bytes = text.as_bytes();
    if bytes.len() < 3
        || !bytes[0].is_ascii_alphabetic()
        || &bytes[1..3] != b":\\"
        || text[3..].contains([':', '/', '\0'])
        || text[3..].split('\\').any(|s| s.ends_with(['.', ' ']))
    {
        return Err("Виберіть локальний диск або папку".into());
    }
    let root = text[..3].to_ascii_uppercase();
    let key = HSTRING::from(&root);
    let (mut total, mut free, mut serial) = (0, 0, 0);
    let mut label = [0; 261];
    let mut fs = [0; 64];
    let kind = unsafe { GetDriveTypeW(&key) };
    if !matches!(kind, 2 | 3) {
        return Err("Непідтримуваний або від’єднаний диск".into());
    }
    unsafe {
        GetVolumeInformationW(
            &key,
            Some(&mut label),
            Some(&mut serial),
            None,
            None,
            Some(&mut fs),
        )
        .map_err(|_| "Не вдалося прочитати дані тому")?;
        GetDiskFreeSpaceExW(&key, Some(&mut free), Some(&mut total), None)
            .map_err(|_| "Диск недоступний")?;
    }
    let string =
        |a: &[u16]| String::from_utf16_lossy(a.split(|c| *c == 0).next().unwrap_or_default());
    let fs = string(&fs);
    if !matches!(fs.as_str(), "NTFS" | "FAT32" | "exFAT") {
        return Err("Файлова система не підтримується".into());
    }
    Ok(Drive {
        label: string(&label),
        root,
        fs,
        serial,
        total: total.to_string(),
        free: free.to_string(),
        last: None,
        fixed: kind == 3,
    })
}

pub fn drives() -> Vec<Drive> {
    let mask = unsafe { GetLogicalDrives() };
    (0..26)
        .filter(|i| mask & (1 << i) != 0)
        .filter_map(|i| volume(Path::new(&format!("{}:\\", (b'A' + i) as char))).ok())
        .collect()
}

pub fn check_path(path: &Path) -> Result<()> {
    let mut part = PathBuf::new();
    for component in path.components() {
        part.push(component);
        if !part.is_absolute() {
            continue;
        }
        let attrs = fs::symlink_metadata(&part)
            .map_err(|_| "Шлях недоступний")?
            .file_attributes();
        if attrs & SKIP != 0 {
            return Err("Посилання або автономний файл пропущено".into());
        }
    }
    Ok(())
}

pub fn memory_limit() -> usize {
    let mut info = MEMORYSTATUSEX {
        dwLength: size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    if unsafe { GlobalMemoryStatusEx(&mut info) }.is_err() {
        return 256 << 20;
    }
    (info.ullTotalPhys as usize / 4).min(1 << 30)
}

pub fn shell<T>(f: impl FnOnce() -> Result<T>) -> Result<T> {
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED)
            .ok()
            .map_err(|_| "Не вдалося запустити службу оболонки")?;
    }
    let result = f();
    unsafe { CoUninitialize() }
    result
}

pub fn show(path: &Path, open: bool) -> Result<()> {
    check_path(path)?;
    let p = HSTRING::from(path.as_os_str());
    shell(|| unsafe {
        if open {
            let ext = path
                .extension()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_lowercase();
            if !matches!(
                ext.as_str(),
                "txt"
                    | "png"
                    | "jpg"
                    | "jpeg"
                    | "bmp"
                    | "gif"
                    | "webp"
                    | "pdf"
                    | "mp4"
                    | "mkv"
                    | "mp3"
                    | "wav"
                    | "avi"
                    | "flac"
                    | "webm"
            ) || !path.is_file()
            {
                return Err("Цей тип файлу можна відкрити через Провідник".into());
            }
            if ShellExecuteW(None, w!("open"), &p, None, None, SW_SHOWNORMAL).0 as isize <= 32 {
                return Err("Не вдалося відкрити файл".into());
            }
        } else {
            let mut pidl = std::ptr::null_mut();
            SHParseDisplayName(&p, None, &mut pidl, 0, None)
                .map_err(|_| "Провідник не підтримує цей шлях")?;
            let result = SHOpenFolderAndSelectItems(pidl, None, 0);
            CoTaskMemFree(Some(pidl.cast()));
            result.map_err(|_| "Не вдалося відкрити розташування")?;
        }
        Ok(())
    })
}
