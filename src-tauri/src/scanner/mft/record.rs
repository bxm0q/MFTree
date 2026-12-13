use std::io::{self, ErrorKind};

pub const BAD: ErrorKind = ErrorKind::InvalidData;
pub const MASK: u64 = (1 << 48) - 1;
pub fn num<const N: usize>(b: &[u8], at: usize) -> io::Result<[u8; N]> {
    b.get(at..at + N)
        .ok_or(BAD)?
        .try_into()
        .map_err(|_| BAD.into())
}
pub fn word(b: &[u8], at: usize) -> io::Result<usize> {
    Ok(u16::from_le_bytes(num(b, at)?) as usize)
}
pub fn dword(b: &[u8], at: usize) -> io::Result<u32> {
    Ok(u32::from_le_bytes(num(b, at)?))
}
pub fn quad(b: &[u8], at: usize) -> io::Result<u64> {
    Ok(u64::from_le_bytes(num(b, at)?))
}

// NTFS може повернути вже відновлені кінці секторів. Збігу одного маркера недостатньо.
pub fn fixup(b: &mut [u8]) -> io::Result<()> {
    if !b.starts_with(b"FILE") {
        return Err(BAD.into());
    }
    let offset = word(b, 4)?;
    let count = word(b, 6)?;
    if count != b.len() / 512 + 1 || offset < 42 || offset + count * 2 > 510 {
        return Err(BAD.into());
    }
    let tag = num::<2>(b, offset)?;
    if !(1..count).all(|i| b[i * 512 - 2..i * 512] == tag) {
        return Ok(());
    }
    for i in 1..count {
        let tail = i * 512 - 2;
        let original = num::<2>(b, offset + i * 2)?;
        b[tail..tail + 2].copy_from_slice(&original);
    }
    Ok(())
}
pub fn attributes(b: &[u8], mut visit: impl FnMut(u32, &[u8]) -> io::Result<()>) -> io::Result<()> {
    let mut off = word(b, 20)?;
    let b = b.get(..dword(b, 24)? as usize).ok_or(BAD)?;
    if off < 42 {
        return Err(BAD.into());
    }
    loop {
        let kind = dword(b, off)?;
        if kind == u32::MAX {
            return Ok(());
        }
        let len = dword(b, off + 4)? as usize;
        if len < 24 || !len.is_multiple_of(8) {
            return Err(BAD.into());
        }
        let a = b.get(off..off + len).ok_or(BAD)?;
        visit(kind, a)?;
        off += len;
    }
}
pub fn resident(a: &[u8]) -> io::Result<&[u8]> {
    let start = word(a, 20)?;
    let len = dword(a, 16)? as usize;
    if a[8] != 0 || start < 24 {
        return Err(BAD.into());
    }
    a.get(start..start + len).ok_or(BAD.into())
}

#[derive(Default)]
pub struct Meta {
    pub attrs: u32,
    pub modified: u64,
    pub size: Option<u64>,
    pub names: Vec<(u64, Vec<u8>)>,
}
impl Meta {
    pub fn collect(&mut self, b: &[u8]) -> io::Result<()> {
        attributes(b, |kind, a| {
            match kind {
                0x10 => {
                    let v = resident(a)?;
                    self.modified = quad(v, 8)?;
                    self.attrs = dword(v, 32)?;
                }
                0x30 => {
                    let v = resident(a)?;
                    let n = *v.get(64).ok_or(BAD)? as usize;
                    if *v.get(65).ok_or(BAD)? != 2 && n != 0 {
                        let name = v.get(66..66 + 2 * n).ok_or(BAD)?;
                        if !valid_name(name) {
                            return Err(BAD.into());
                        }
                        self.names.push((quad(v, 0)?, name.to_vec()));
                    }
                }
                0x80 if a[9] == 0 => {
                    if a[8] == 0 {
                        self.size = Some(resident(a)?.len() as u64)
                    } else if quad(a, 16)? == 0 {
                        self.size = Some(quad(a, 48)?)
                    }
                }
                _ => (),
            }
            Ok(())
        })?;
        if word(b, 22)? & 2 != 0 {
            self.attrs |= 16;
            self.size = Some(0)
        }
        Ok(())
    }
}
pub fn valid_name(name: &[u8]) -> bool {
    !name.is_empty()
        && name.len() <= 510
        && name.len().is_multiple_of(2)
        && name != b".\0"
        && name != b".\0.\0"
        && name
            .as_chunks::<2>()
            .0
            .iter()
            .all(|c| !matches!(u16::from_le_bytes([c[0], c[1]]), 0 | 47 | 58 | 92))
}
