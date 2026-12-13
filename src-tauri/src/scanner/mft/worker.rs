use super::disk;
use crate::{
    Result,
    state::Job,
    windows::{self, files::handle},
};
use ::windows::{
    Win32::{
        Foundation::*,
        Storage::FileSystem::*,
        System::{Pipes::*, Threading::*},
        UI::Shell::*,
    },
    core::{HSTRING, PCWSTR, PWSTR, w},
};
use std::{
    ffi::OsString,
    fs::{File, OpenOptions},
    io::{BufWriter, Read, Write},
    os::windows::{ffi::OsStringExt, fs::OpenOptionsExt, io::FromRawHandle},
    path::PathBuf,
    time::{Duration, Instant},
};

const ERROR: &str = "Не вдалося відкрити канал MFT";
fn name(pid: u32, key: u128) -> String {
    format!(r"\\.\pipe\MFTree-{pid}-{key:x}")
}
fn from_handle(h: HANDLE) -> Result<File> {
    if h.is_invalid() {
        return Err(ERROR.into());
    }
    Ok(unsafe { File::from_raw_handle(h.0) })
}
fn verify_server(pipe: &File, pid: u32) -> Result<()> {
    let mut actual = 0;
    unsafe { GetNamedPipeServerProcessId(handle(pipe), &mut actual) }.map_err(|_| ERROR)?;
    if actual != pid {
        return Err(ERROR.into());
    }
    let process = from_handle(
        unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }.map_err(|_| ERROR)?,
    )?;
    let mut path = vec![0u16; 32768];
    let mut len = path.len() as u32;
    unsafe {
        QueryFullProcessImageNameW(
            handle(&process),
            PROCESS_NAME_WIN32,
            PWSTR(path.as_mut_ptr()),
            &mut len,
        )
    }
    .map_err(|_| ERROR)?;
    let parent = PathBuf::from(OsString::from_wide(&path[..len as usize]));
    let exe = std::env::current_exe().map_err(|_| ERROR)?;
    if parent.canonicalize().map_err(|_| ERROR)? != exe.canonicalize().map_err(|_| ERROR)? {
        return Err(ERROR.into());
    }
    Ok(())
}

fn client(pid: u32, key: u128) -> Result<File> {
    // Чекаємо, доки сервер звірить PID, навіть якщо том одразу поверне помилку.
    let mut pipe = OpenOptions::new()
        .read(true)
        .write(true)
        .security_qos_flags(SECURITY_IDENTIFICATION.0)
        .open(name(pid, key))
        .map_err(|_| ERROR)?;
    verify_server(&pipe, pid)?;
    let mut ready = [0];
    pipe.read_exact(&mut ready).map_err(|_| ERROR)?;
    if ready != [1] {
        return Err(ERROR.into());
    }
    Ok(pipe)
}

pub fn worker(args: &[String]) -> Result<()> {
    let [letter, pid, key, serial] = args else {
        return Err(ERROR.into());
    };
    let pid = pid.parse::<u32>().map_err(|_| ERROR)?;
    let key = key.parse::<u128>().map_err(|_| ERROR)?;
    let serial = serial.parse::<u32>().map_err(|_| ERROR)?;
    if letter.len() != 1 || !letter.as_bytes()[0].is_ascii_uppercase() {
        return Err(ERROR.into());
    }
    let pipe = client(pid, key)?;
    let root = PathBuf::from(format!("{letter}:\\"));
    let drive = windows::volume(&root)?;
    if drive.fs != "NTFS" || drive.serial != serial {
        return Err(ERROR.into());
    }
    let mut out = BufWriter::with_capacity(512 * 1024, pipe);
    let mut phase = 1;
    let mut reads = 0u32;
    let result = disk::open(letter.as_bytes()[0] as char, serial).and_then(|(raw, g)| {
        phase = 2;
        let mut volume = disk::Volume(raw, 0);
        let res = disk::stream(&mut volume, &g, &mut out);
        reads = volume.1;
        res
    });
    if let Err(e) = result {
        let _ = out.write_all(&[4, phase]);
        let _ = out.write_all(&e.raw_os_error().unwrap_or(0).to_le_bytes());
        let _ = out.write_all(&reads.to_le_bytes());
        let _ = out.flush();
        return Err(ERROR.into());
    }
    Ok(())
}

pub fn launch(drive: &windows::Drive, job: &mut Job) -> Result<File> {
    let letter = drive.root.as_bytes()[0] as char;
    if !letter.is_ascii_uppercase() || drive.fs != "NTFS" {
        return Err(ERROR.into());
    }
    let pid = std::process::id();
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let pipe = server(pid, nonce)?;
    let exe = std::env::current_exe().map_err(|_| ERROR)?;
    let app = HSTRING::from(exe.as_os_str());
    let params = HSTRING::from(format!(
        "--mft-worker {letter} {pid} {nonce} {}",
        drive.serial
    ));
    let mut info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI,
        lpFile: PCWSTR(app.as_ptr()),
        lpParameters: PCWSTR(params.as_ptr()),
        lpVerb: w!("runas"),
        nShow: 0,
        ..Default::default()
    };
    job.update("Очікування дозволу Windows", 0);
    windows::shell(|| unsafe {
        ShellExecuteExW(&mut info).map_err(|_| "Windows не надала доступ до MFT".into())
    })?;
    let child = from_handle(info.hProcess)?;
    connect(pipe, handle(&child), job)
}
fn connect(mut pipe: File, child: HANDLE, job: &mut Job) -> Result<File> {
    let since = Instant::now();
    loop {
        job.check()?;
        let result = unsafe { ConnectNamedPipe(handle(&pipe), None) };
        if result.is_err_and(|e| e.code() == ERROR_PIPE_CONNECTED.to_hresult()) {
            break;
        }
        if since.elapsed() > Duration::from_secs(20)
            || unsafe { WaitForSingleObject(child, 10) } != WAIT_TIMEOUT
        {
            return Err(ERROR.into());
        }
    }
    let mut client = 0;
    unsafe {
        GetNamedPipeClientProcessId(handle(&pipe), &mut client).map_err(|_| ERROR)?;
        // Дескриптор від ShellExecuteEx може дозволяти лише очікування.
        let process = from_handle(
            OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, client).map_err(|_| ERROR)?,
        )?;
        if client == 0 || !CompareObjectHandles(child, handle(&process)).as_bool() {
            return Err(format!("{ERROR} — PID"));
        }
        SetNamedPipeHandleState(handle(&pipe), Some(&PIPE_WAIT), None, None).map_err(|_| ERROR)?;
    }
    pipe.write_all(&[1]).map_err(|_| ERROR)?;
    job.reset();
    Ok(pipe)
}
fn server(pid: u32, nonce: u128) -> Result<File> {
    from_handle(unsafe {
        CreateNamedPipeW(
            &HSTRING::from(name(pid, nonce)),
            PIPE_ACCESS_DUPLEX | FILE_FLAG_FIRST_PIPE_INSTANCE,
            PIPE_REJECT_REMOTE_CLIENTS | PIPE_NOWAIT,
            1,
            512,
            1024 * 1024,
            0,
            None,
        )
    })
}

#[test]
fn metadata_channel() {
    use std::{process::Command, sync::Arc};
    if let Ok(var) = std::env::var("MFTREE_TEST_PIPE_PID") {
        let pid = var.parse().unwrap();
        let mut pipe = client(pid, 42).unwrap();
        assert!(verify_server(&pipe, pid + 1).is_err());
        pipe.write_all(b"MFT").unwrap();
        return;
    }
    let pid = std::process::id();
    let pipe = server(pid, 42).unwrap();
    let mut child = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "scanner::mft::worker::metadata_channel"])
        .env("MFTREE_TEST_PIPE_PID", pid.to_string())
        .spawn()
        .unwrap();
    let app = Arc::new(crate::state::App::default());
    let mut job = app.begin(1, None).unwrap();
    let limited =
        from_handle(unsafe { OpenProcess(PROCESS_SYNCHRONIZE, false, child.id()) }.unwrap())
            .unwrap();
    let mut pipe = connect(pipe, handle(&limited), &mut job).unwrap();
    let mut b = [0; 3];
    pipe.read_exact(&mut b).unwrap();
    assert!(child.wait().unwrap().success());
    assert_eq!(&b, b"MFT");
}
