use crate::Result;
use ::windows::Win32::{Foundation::HANDLE, Storage::FileSystem::*};
use std::{
    ffi::OsString,
    fs::{File, OpenOptions},
    os::windows::{
        ffi::OsStringExt,
        fs::{MetadataExt, OpenOptionsExt},
        io::AsRawHandle,
    },
    path::{Path, PathBuf},
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stamp {
    pub key: (u32, u64),
    pub links: u32,
    pub size: u64,
    pub modified: u64,
    pub created: u64,
    pub attrs: u32,
}
pub fn handle(file: &File) -> HANDLE {
    HANDLE(file.as_raw_handle())
}
pub fn stamp(file: &File) -> Result<Stamp> {
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    unsafe { GetFileInformationByHandle(handle(file), &mut info) }
        .map_err(|_| "Не вдалося визначити файл")?;
    let meta = file.metadata().map_err(|_| "Файл недоступний")?;
    let serial = info.dwVolumeSerialNumber;
    let id = (u64::from(info.nFileIndexHigh) << 32) | u64::from(info.nFileIndexLow);
    if id == 0 || meta.file_attributes() & super::SKIP != 0 || !meta.is_file() {
        return Err("Непідтримуваний файл".into());
    }
    Ok(Stamp {
        key: (serial, id),
        links: info.nNumberOfLinks,
        size: meta.len(),
        modified: meta.last_write_time(),
        created: meta.creation_time(),
        attrs: meta.file_attributes(),
    })
}
pub fn actual(file: &File) -> Result<PathBuf> {
    let mut buf = vec![0u16; 32768];
    let n = unsafe { GetFinalPathNameByHandleW(handle(file), &mut buf, VOLUME_NAME_DOS) } as usize;
    if n < 7 || n >= buf.len() || !buf.starts_with(&[92, 92, 63, 92]) {
        return Err("Невідоме розташування".into());
    }
    Ok(PathBuf::from(OsString::from_wide(&buf[4..n])))
}
pub fn read(path: &Path) -> Result<File> {
    OpenOptions::new()
        .read(true)
        .share_mode(1)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT.0)
        .open(path)
        .map_err(|_| "Файл недоступний або зайнятий".into())
}
