use crate::{
    Result,
    windows::{shell, volume},
};
use ::windows::{Win32::UI::Shell::*, core::HSTRING};
use std::path::Path;

#[derive(Clone, serde::Serialize, serde::Deserialize, PartialEq, Debug)]
pub struct Bin {
    pub root: String,
    pub serial: u32,
    pub items: u32,
    pub bytes: String,
}

pub fn query(root: &str) -> Result<Bin> {
    let drive = volume(Path::new(root))?;
    if root != drive.root || !drive.fixed || drive.fs != "NTFS" {
        return Err("Кошик недоступний для цього диска".into());
    }
    let mut info = SHQUERYRBINFO {
        cbSize: size_of::<SHQUERYRBINFO>() as u32,
        ..Default::default()
    };
    unsafe { SHQueryRecycleBinW(&HSTRING::from(root), &mut info) }
        .map_err(|_| "Кошик недоступний")?;
    Ok(Bin {
        root: root.into(),
        serial: drive.serial,
        items: info
            .i64NumItems
            .try_into()
            .map_err(|_| "Невідомий розмір кошика")?,
        bytes: info.i64Size.to_string(),
    })
}

pub fn empty(bin: &Bin) -> Result<()> {
    if bin.items == 0 || query(&bin.root)? != *bin {
        return Err("Вміст кошика змінився. Оновіть дані".into());
    }
    unsafe { SHEmptyRecycleBinW(None, &HSTRING::from(&bin.root), SHERB_NOSOUND) }
        .map_err(|_| "Кошик не очищено")?;
    if query(&bin.root)?.items != 0 {
        return Err("У кошику залишилися файли".into());
    }
    Ok(())
}

// RecycleItem має повернути об’єкт кошика. У разі відмови не викликаємо DeleteItem.
fn recycle_item(path: &Path) -> ::windows::core::Result<IShellItem> {
    unsafe {
        let source: IShellItem =
            SHCreateItemFromParsingName(&HSTRING::from(path.as_os_str()), None)?;
        let transfer: ITransferSource = source.GetParent()?.BindToHandler(None, &BHID_Transfer)?;
        let bin: IShellItem =
            SHGetKnownFolderItem(&FOLDERID_RecycleBinFolder, KF_FLAG_DEFAULT, None)?;
        transfer.RecycleItem(&source, &bin, 0)
    }
}
pub fn recycle(path: &Path) -> Result<()> {
    shell(|| {
        recycle_item(path)
            .map(|_| ())
            .map_err(|_| "Windows не підтвердила переміщення до кошика".into())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn recycle_restore() {
        let fixture = crate::tests::Fixture::new();
        let file = fixture.path("restore.txt");
        std::fs::write(&file, b"MFTree test").unwrap();
        let root = &file.to_str().unwrap()[..3];
        let _ = query(root).unwrap();
        shell(|| {
            use std::os::windows::fs::OpenOptionsExt;
            let _parents = crate::cleanup::safety::lock_parents(&file).unwrap();
            let guard = std::fs::OpenOptions::new()
                .read(true)
                .share_mode(5)
                .open(&file)
                .unwrap();
            let recycled = recycle_item(&file).unwrap();
            drop(guard);
            assert!(!file.exists());
            unsafe {
                let parent: IShellItem = SHCreateItemFromParsingName(
                    &HSTRING::from(file.parent().unwrap().as_os_str()),
                    None,
                )
                .unwrap();
                let op: IFileOperation = ::windows::Win32::System::Com::CoCreateInstance(
                    &FileOperation,
                    None,
                    ::windows::Win32::System::Com::CLSCTX_INPROC_SERVER,
                )
                .unwrap();
                op.SetOperationFlags(FOF_SILENT | FOF_NOERRORUI | FOFX_EARLYFAILURE)
                    .unwrap();
                op.MoveItem(&recycled, &parent, &HSTRING::from("restore.txt"), None)
                    .unwrap();
                op.PerformOperations().unwrap();
                assert!(!op.GetAnyOperationsAborted().unwrap().as_bool());
            }
            Ok(())
        })
        .unwrap();
        assert_eq!(std::fs::read(file).unwrap(), b"MFTree test");
    }
}
