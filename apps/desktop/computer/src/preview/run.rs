use super::{Helper, Stage};
use crate::update;
use ows_client::random;
use std::{
    fs::{self, File},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

const MEMORY: usize = 1536 << 20;
const OUTPUT: u64 = 256 << 20;

struct Temporary(PathBuf);
impl Drop for Temporary {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub(super) fn path(root: &Path, helper: &Helper) -> PathBuf {
    let suffix = if cfg!(windows) { ".exe" } else { "" };
    root.join("office-preview")
        .join(format!("{}{}", helper.executable_sha256, suffix))
}

pub(super) fn verified(exe: &Path, helper: &Helper) -> Result<bool, Stage> {
    match fs::symlink_metadata(exe) {
        Ok(meta)
            if meta.is_file()
                && update::is_whole(exe, helper.executable_size, &helper.executable_sha256) =>
        {
            Ok(true)
        }
        Ok(_) => {
            let _ = fs::remove_file(exe);
            Err(Stage::Invalid)
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(_) => Err(Stage::Failed),
    }
}

/// Publish an executable only after checking the exact bytes on disk. The caller
/// serializes installations and never replaces a running version in place.
pub(super) fn install(root: &Path, helper: &Helper, packed: &[u8]) -> Result<(), Stage> {
    let exe = path(root, helper);
    let base = root.join("office-preview");
    let builder = fs::DirBuilder::new();
    #[cfg(unix)]
    let builder = {
        let mut builder = builder;
        std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
        builder
    };
    if !base.exists() {
        builder.create(&base).map_err(|_| Stage::Failed)?;
    }
    if !fs::symlink_metadata(&base).is_ok_and(|entry| entry.is_dir()) {
        return Err(Stage::Invalid);
    }
    let dir = base.join(random::<16>());
    builder.create(&dir).map_err(|_| Stage::Failed)?;
    let dir = Temporary(dir);
    let file = dir.0.join("part");
    let mut out = File::create_new(&file).map_err(|_| Stage::Failed)?;
    let mut decoder =
        brotli_decompressor::Decompressor::new(packed, 64 * 1024).take(helper.executable_size + 1);
    if io::copy(&mut decoder, &mut out).map_err(|_| Stage::Invalid)? != helper.executable_size {
        return Err(Stage::Invalid);
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        out.set_permissions(fs::Permissions::from_mode(0o500))
            .map_err(|_| Stage::Failed)?;
    }
    drop(out);
    if !verified(&file, helper)? {
        return Err(Stage::Invalid);
    }
    fs::rename(file, exe).map_err(|_| Stage::Failed)
}

pub(super) fn read(
    exe: &Path,
    helper: &Helper,
    extension: &str,
    input: &[u8],
    stopped: impl Fn() -> bool,
) -> Result<Vec<u8>, Stage> {
    if stopped() {
        return Err(Stage::Stopped);
    }
    if !verified(exe, helper)? {
        return Err(Stage::Invalid);
    }
    let mut command = Command::new(exe);
    command
        .env_clear()
        .current_dir(exe.parent().ok_or(Stage::Failed)?)
        .arg(extension)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        // SAFETY: only async-signal-safe system calls run between fork and exec.
        unsafe {
            command.pre_exec(|| {
                #[cfg(not(target_os = "macos"))]
                let cap = libc::rlimit {
                    rlim_cur: MEMORY as _,
                    rlim_max: MEMORY as _,
                };
                let none = libc::rlimit {
                    rlim_cur: 0,
                    rlim_max: 0,
                };
                #[cfg(not(target_os = "macos"))]
                if libc::setrlimit(libc::RLIMIT_AS, &cap) != 0 {
                    return Err(io::Error::last_os_error());
                }
                if libc::setrlimit(libc::RLIMIT_CORE, &none) != 0 {
                    return Err(io::Error::last_os_error());
                }
                Ok(())
            });
        }
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(windows_sys::Win32::System::Threading::CREATE_NO_WINDOW);
    }
    let mut child = command.spawn().map_err(|_| Stage::Failed)?;
    #[cfg(windows)]
    let _job = windows::limit(&mut child)?;
    let mut stdin = child.stdin.take().expect("piped");
    let stdout = child.stdout.take().expect("piped");
    let started = Instant::now();
    thread::scope(|scope| {
        // Writing can block if the importer exits early or hangs. The monitor
        // must be able to kill it in both cases.
        let writer = scope.spawn(move || stdin.write_all(input));
        let reader = scope.spawn(move || {
            let mut bytes = Vec::new();
            stdout
                .take(OUTPUT + 1)
                .read_to_end(&mut bytes)
                .map(|_| bytes)
        });
        let status = loop {
            #[cfg(target_os = "macos")]
            let over_limit = resident_memory(child.id()) > MEMORY as u64;
            #[cfg(not(target_os = "macos"))]
            let over_limit = false;
            let end = if over_limit {
                Some(Stage::TooLarge)
            } else if stopped() {
                Some(Stage::Stopped)
            } else if started.elapsed() >= Duration::from_secs(60) {
                Some(Stage::Timeout)
            } else {
                match child.try_wait() {
                    Ok(Some(status)) => break status,
                    Ok(None) => None,
                    Err(_) => Some(Stage::Failed),
                }
            };
            if let Some(reason) = end {
                let _ = child.kill();
                let _ = child.wait();
                return Err(reason);
            }
            thread::sleep(Duration::from_millis(40));
        };
        let bytes = reader
            .join()
            .map_err(|_| Stage::Failed)?
            .map_err(|_| Stage::Failed)?;
        if bytes.len() as u64 > OUTPUT {
            return Err(Stage::TooLarge);
        }
        match status.code() {
            Some(0)
                if bytes.starts_with(b"UWIR\x01\0\0\0")
                    && writer.join().is_ok_and(|r| r.is_ok()) =>
            {
                Ok(bytes)
            }
            Some(3) => Err(Stage::TooLarge),
            Some(8) => Err(Stage::Password),
            _ => Err(Stage::Broken),
        }
    })
}

// Darwin does not enforce RLIMIT_AS or RLIMIT_DATA. Sample the child on each
// cancellation tick so a large document can still be stopped.
#[cfg(target_os = "macos")]
fn resident_memory(pid: u32) -> u64 {
    let mut info = std::mem::MaybeUninit::<libc::proc_taskinfo>::uninit();
    let size = size_of::<libc::proc_taskinfo>() as i32;
    // SAFETY: read the structure only when the kernel has populated all of it.
    unsafe {
        if libc::proc_pidinfo(
            pid as i32,
            libc::PROC_PIDTASKINFO,
            0,
            info.as_mut_ptr().cast(),
            size,
        ) == size
        {
            info.assume_init().pti_resident_size
        } else {
            0
        }
    }
}

#[cfg(windows)]
mod windows {
    use super::{MEMORY, Stage};
    use std::{os::windows::io::AsRawHandle, process::Child, ptr};
    use windows_sys::Win32::{
        Foundation::{CloseHandle, HANDLE},
        System::JobObjects::*,
    };
    pub(super) struct Job(HANDLE);
    impl Drop for Job {
        fn drop(&mut self) {
            // SAFETY: this job handle is owned by this guard alone.
            unsafe {
                CloseHandle(self.0);
            }
        }
    }
    pub(super) fn limit(child: &mut Child) -> Result<Job, Stage> {
        // SAFETY: the job, process and limits are live for the calls and the handle is closed on every exit.
        unsafe {
            let mut limits: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
            limits.BasicLimitInformation.LimitFlags =
                JOB_OBJECT_LIMIT_PROCESS_MEMORY | JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            limits.ProcessMemoryLimit = MEMORY;
            let job = Job(CreateJobObjectW(ptr::null(), ptr::null()));
            if job.0.is_null()
                || SetInformationJobObject(
                    job.0,
                    JobObjectExtendedLimitInformation,
                    ptr::from_ref(&limits).cast(),
                    std::mem::size_of_val(&limits) as u32,
                ) == 0
                || AssignProcessToJobObject(job.0, child.as_raw_handle()) == 0
            {
                let _ = child.kill();
                let _ = child.wait();
                return Err(Stage::Failed);
            }
            Ok(job)
        }
    }
}
