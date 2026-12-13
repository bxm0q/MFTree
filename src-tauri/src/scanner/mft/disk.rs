use super::record::*;
use crate::windows::files::handle;
use ::windows::Win32::System::{
    IO::DeviceIoControl,
    Ioctl::{
        FSCTL_GET_NTFS_FILE_RECORD, FSCTL_GET_NTFS_VOLUME_DATA, NTFS_FILE_RECORD_INPUT_BUFFER,
        NTFS_FILE_RECORD_OUTPUT_BUFFER, NTFS_VOLUME_DATA_BUFFER,
    },
};
use ::windows::{
    Win32::{
        Foundation::GENERIC_READ,
        Storage::FileSystem::{
            CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
        },
    },
    core::HSTRING,
};
use std::{
    collections::HashMap,
    fs::File,
    io::{self, Write},
    os::windows::io::FromRawHandle,
};

pub struct Geometry {
    pub record: usize,
    pub length: u64,
}
pub fn open(drive: char, serial: u32) -> io::Result<(File, Geometry)> {
    if !drive.is_ascii_uppercase() {
        return Err(BAD.into());
    }
    let path = HSTRING::from(format!(r"\\.\{drive}:"));
    let raw = unsafe {
        CreateFileW(
            &path,
            GENERIC_READ.0,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            None,
            OPEN_EXISTING,
            FILE_ATTRIBUTE_NORMAL,
            None,
        )
    }
    .map_err(|e| io::Error::from_raw_os_error(e.code().0 & 65535))?;
    let file = unsafe { File::from_raw_handle(raw.0) };
    let mut info = NTFS_VOLUME_DATA_BUFFER::default();
    let mut got = 0;
    unsafe {
        DeviceIoControl(
            handle(&file),
            FSCTL_GET_NTFS_VOLUME_DATA,
            None,
            0,
            Some((&raw mut info).cast()),
            size_of_val(&info) as u32,
            Some(&mut got),
            None,
        )
    }
    .map_err(|_| io::Error::last_os_error())?;
    if got as usize != size_of_val(&info)
        || info.VolumeSerialNumber as u32 != serial
        || info.MftStartLcn < 0
        || info.MftValidDataLength <= 0
        || info.TotalClusters <= 0
    {
        return Err(BAD.into());
    }
    Ok((
        file,
        Geometry {
            record: info.BytesPerFileRecordSegment as usize,
            length: info.MftValidDataLength as u64,
        },
    ))
}

pub trait Source {
    fn record(&mut self, index: u64, buf: &mut [u8]) -> io::Result<u64>;
}
pub struct Volume(pub File, pub u32);
impl Source for Volume {
    fn record(&mut self, index: u64, buf: &mut [u8]) -> io::Result<u64> {
        self.1 += 1;
        let input = NTFS_FILE_RECORD_INPUT_BUFFER {
            FileReferenceNumber: index as i64,
        };
        let mut received = 0;
        unsafe {
            DeviceIoControl(
                handle(&self.0),
                FSCTL_GET_NTFS_FILE_RECORD,
                Some((&raw const input).cast()),
                size_of_val(&input) as u32,
                Some(buf.as_mut_ptr().cast()),
                buf.len() as u32,
                Some(&mut received),
                None,
            )
        }
        .map_err(|e| io::Error::from_raw_os_error(e.code().0 & 65535))?;
        if received < 12 || dword(buf, 8)? > received - 12 {
            return Err(BAD.into());
        }
        Ok(quad(buf, 0)? & MASK)
    }
}
pub(super) fn emit(out: &mut impl Write, id: u64, meta: &Meta) -> io::Result<()> {
    if meta.names.is_empty() || meta.size.is_none() {
        return out.write_all(&[2]);
    }
    for (parent, name) in &meta.names {
        out.write_all(&[1])?;
        for v in [id, *parent, meta.size.unwrap_or(0), meta.modified] {
            out.write_all(&v.to_le_bytes())?
        }
        out.write_all(&meta.attrs.to_le_bytes())?;
        out.write_all(&[(name.len() / 2) as u8])?;
        out.write_all(name)?;
    }
    Ok(())
}

pub fn stream(disk: &mut impl Source, g: &Geometry, out: &mut impl Write) -> io::Result<()> {
    if !(512..=65536).contains(&g.record)
        || !g.record.is_power_of_two()
        || !g.length.is_multiple_of(g.record as u64)
        || g.length / g.record as u64 > u32::MAX as u64
    {
        return Err(BAD.into());
    }
    let mut buf = vec![0; size_of::<NTFS_FILE_RECORD_OUTPUT_BUFFER>() + g.record - 1];
    let mut split: HashMap<u64, Meta> = HashMap::new();
    let count = g.length / g.record as u64;
    // NTFS повертає найближчий зайнятий запис з номером не більшим за запитаний.
    // Рухаємося назад у межах блока, а блоки читаємо від початку таблиці.
    for first in (16..count).step_by(64) {
        let mut end = count.min(first + 64);
        while end > first {
            let index = disk.record(end - 1, &mut buf)?;
            if index < first {
                break;
            }
            if index >= end || dword(&buf, 8)? as usize != g.record {
                return Err(BAD.into());
            }
            end = index;
            let b = &mut buf[12..12 + g.record];
            if !b.starts_with(b"FILE") || word(b, 22)? & 1 == 0 {
                out.write_all(&[2])?;
                continue;
            }
            if fixup(b).is_err() {
                out.write_all(&[2])?;
                continue;
            }
            let id = index | ((word(b, 16)? as u64) << 48);
            let base = quad(b, 32)?;
            if base != 0 && base & MASK < 16 {
                continue;
            }
            if base != 0 || word(b, 18)? > 1 || has_list(b)? {
                if split.len() > 500000 {
                    return Err(BAD.into());
                }
                split
                    .entry(if base == 0 { id } else { base })
                    .or_default()
                    .collect(b)?;
            } else {
                let mut meta = Meta::default();
                meta.collect(b)?;
                emit(out, id, &meta)?;
            }
        }
        if (first - 16).is_multiple_of(2048) {
            out.write_all(&[3])?;
            out.flush()?;
        }
    }
    for (id, meta) in split {
        emit(out, id, &meta)?
    }
    out.write_all(&[0])?;
    out.flush()
}
fn has_list(b: &[u8]) -> io::Result<bool> {
    let mut found = false;
    attributes(b, |kind, _| {
        found |= kind == 0x20;
        Ok(())
    })?;
    Ok(found)
}
