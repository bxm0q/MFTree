use super::Candidate;
use crate::{
    Result,
    state::Job,
    windows::{self, files::*},
};
use ::windows::{
    Win32::{Storage::FileSystem::*, System::Com::CoTaskMemFree, UI::Shell::*},
    core::GUID,
};
use std::{
    ffi::OsString,
    fs::{File, OpenOptions},
    io::Read,
    os::windows::ffi::OsStringExt,
    os::windows::fs::OpenOptionsExt,
    path::{Path, PathBuf},
};

pub fn known(id: &GUID) -> Result<PathBuf> {
    unsafe {
        let p = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None)
            .map_err(|_| "Системний шлях недоступний")?;
        let path = PathBuf::from(OsString::from_wide(p.as_wide()));
        CoTaskMemFree(Some(p.as_ptr().cast()));
        Ok(path)
    }
}
pub fn local() -> Result<PathBuf> {
    known(&FOLDERID_LocalAppData)
}
pub fn protected(path: &Path) -> Result<()> {
    let denied = "Захищений файл або розташування";
    let lower = path.to_str().ok_or(denied)?.to_lowercase();
    let p = Path::new(&lower);
    if p.components().count() < 4
        || lower.split('\\').any(|s| {
            if s.starts_with("ntuser.dat") || s.starts_with("usrclass.dat") {
                return true;
            }
            matches!(
                s,
                "windows"
                    | "windows.old"
                    | "winsxs"
                    | "system32"
                    | "syswow64"
                    | "program files"
                    | "program files (x86)"
                    | "drivers"
                    | "driverstore"
                    | "programdata"
                    | "windowsapps"
                    | "config.msi"
                    | "$windows.~bt"
                    | "system volume information"
                    | "$recycle.bin"
                    | "efi"
                    | "boot"
                    | "recovery"
                    | "bootmgr"
                    | "ntldr"
                    | "ntuser.dat"
                    | "pagefile.sys"
                    | "swapfile.sys"
                    | "hiberfil.sys"
                    | "mftree.db"
                    | "mftree.exe"
            )
        })
        || matches!(
            p.extension().and_then(|e| e.to_str()),
            Some("sys" | "efi" | "reg" | "hiv" | "drv" | "lnk" | "url" | "inf" | "cat")
        )
    {
        return Err(denied.into());
    }
    let exe = std::env::current_exe().map_err(|_| denied)?;
    for folder in [
        known(&FOLDERID_Windows)?,
        known(&FOLDERID_ProgramFiles)?,
        known(&FOLDERID_ProgramFilesX86)?,
        known(&FOLDERID_ProgramData)?,
        local()?.join("com.mftree.desktop"),
        exe,
    ] {
        if p.starts_with(folder.to_string_lossy().to_lowercase()) {
            return Err(denied.into());
        }
    }
    Ok(())
}
fn no_extra_streams(file: &File) -> Result<()> {
    let mut info = vec![0u64; 8192];
    unsafe {
        GetFileInformationByHandleEx(
            handle(file),
            FileStreamInfo,
            info.as_mut_ptr().cast(),
            (info.len() * 8) as u32,
        )
        .map_err(|_| "Не вдалося перевірити потоки NTFS")?;
        let first = &*info.as_ptr().cast::<FILE_STREAM_INFO>();
        // StreamName — змінне поле у буфері Win32. Допускаємо лише безіменний потік ::$DATA.
        let name = info
            .as_ptr()
            .byte_add(std::mem::offset_of!(FILE_STREAM_INFO, StreamName))
            .cast::<u16>();
        if first.NextEntryOffset != 0
            || first.StreamNameLength != 14
            || !std::slice::from_raw_parts(name, 7)
                .iter()
                .copied()
                .eq("::$DATA".encode_utf16())
        {
            return Err("Додаткові потоки NTFS. Файл захищено".into());
        }
    }
    Ok(())
}
pub fn lock_parents(path: &Path) -> Result<Vec<File>> {
    let mut guards = Vec::new();
    for parent in path.ancestors().skip(1) {
        if parent.parent().is_none() {
            break;
        }
        let guard = OpenOptions::new()
            .access_mode(FILE_READ_ATTRIBUTES.0)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS.0 | FILE_FLAG_OPEN_REPARSE_POINT.0)
            .share_mode(FILE_SHARE_READ.0 | FILE_SHARE_WRITE.0)
            .open(parent)
            .map_err(|_| "Не вдалося зафіксувати розташування")?;
        if actual(&guard)? != parent {
            return Err("Шлях змінився".into());
        }
        guards.push(guard);
    }
    windows::check_path(path)?;
    Ok(guards)
}
pub fn checked(c: &Candidate, delete: bool, bin: bool) -> Result<File> {
    let path = &c.path;
    let drive = windows::volume(path)?;
    if drive.fs != "NTFS" || !drive.fixed {
        return Err("Видалення доступне лише на локальному NTFS".into());
    }
    windows::check_path(path)?;
    protected(path)?;
    let mut options = OpenOptions::new();
    options
        .read(true)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT.0)
        .share_mode(if bin { 5 } else { 1 });
    if delete && !bin {
        options.access_mode(0x80000000 | DELETE.0);
    }
    let file = options
        .open(path)
        .map_err(|_| "Файл зайнятий або немає дозволу")?;
    let current = stamp(&file)?;
    if current != c.stamp
        || current.links != 1
        || current.attrs & (1 | 4 | windows::SKIP) != 0
        || current.key.0 != drive.serial
    {
        return Err("Файл змінено, захищено або він має жорсткі посилання".into());
    }
    let real = actual(&file)?;
    if real != *path {
        return Err("Розташування файлу змінилося".into());
    }
    protected(&real)?;
    no_extra_streams(&file)?;
    if bin {
        windows::recycle_bin::query(&drive.root)?;
    }
    Ok(file)
}
pub fn validate_keep(target: &mut File, keep: &Candidate, job: &mut Job) -> Result<File> {
    windows::check_path(&keep.path)?;
    let mut file = read(&keep.path)?;
    if stamp(&file)? != keep.stamp
        || actual(&file)? != keep.path
        || stamp(target)?.key == keep.stamp.key
    {
        return Err("Копія для збереження змінилася".into());
    }
    let mut a = vec![0; 1024 * 1024];
    let mut b = vec![0; 1024 * 1024];
    loop {
        job.check()?;
        let n = target.read(&mut a).map_err(|_| "Помилка порівняння")?;
        if n == 0 {
            break;
        }
        file.read_exact(&mut b[..n])
            .map_err(|_| "Помилка порівняння")?;
        if a[..n] != b[..n] {
            return Err("Вміст файлів різний".into());
        }
    }
    if stamp(&file)? != keep.stamp {
        return Err("Копія змінилася".into());
    }
    Ok(file)
}
pub fn permanent(file: &File) -> Result<()> {
    let disposition = FILE_DISPOSITION_INFO { DeleteFile: 1 };
    unsafe {
        SetFileInformationByHandle(
            handle(file),
            FileDispositionInfo,
            (&raw const disposition).cast(),
            size_of::<FILE_DISPOSITION_INFO>() as u32,
        )
    }
    .map_err(|_| "Не вдалося видалити файл".into())
}
