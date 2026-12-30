//! The client comes back by itself after an unexpected end, so that nobody is left in front of a window that is gone.
//! It says first what happened, and opens nothing before the person goes on: what ended it once may do so again.
//!
//! A failure of the client's own is told by the hook in `reports`. On macOS and Linux most ends come as a signal, also
//! those of the libraries the client brings and of failures in a call from the system, which nothing can take.

use std::sync::atomic::{AtomicBool, Ordering};

/// What a client is started with that comes back.
pub const AGAIN: &str = "--after-an-end";

/// A client that came back ends for good where it fails before the person went on.
static MAY: AtomicBool = AtomicBool::new(true);

/// This one came back, and the person has not gone on yet.
pub fn came_back() {
    MAY.store(false, Ordering::Relaxed);
}
/// The person works with it.
pub fn goes_on() {
    MAY.store(true, Ordering::Relaxed);
}

/// Makes ready what it takes, while everything is well: in the end there may be no memory left to ask for.
pub fn prepare() {
    #[cfg(unix)]
    unix::prepare();
}

/// Starts the client that takes the place of this one, and ends this one at once, without the system's own words about
/// a program that failed. It returns where there is to be none.
pub fn come_back() {
    if begin() {
        #[cfg(unix)]
        // SAFETY: It ends the process, and runs nothing of it any more.
        unsafe {
            libc::_exit(101)
        }
        #[cfg(windows)]
        // SAFETY: As above.
        unsafe {
            use windows_sys::Win32::System::Threading::{GetCurrentProcess, TerminateProcess};
            TerminateProcess(GetCurrentProcess(), 101);
        }
    }
}

fn begin() -> bool {
    // Two threads may fail at the same time.
    if !MAY.swap(false, Ordering::Relaxed) {
        return false;
    }
    #[cfg(unix)]
    return unix::begin();
    #[cfg(windows)]
    {
        use std::process::{Command, Stdio};
        std::env::current_exe().is_ok_and(|program| {
            Command::new(program)
                .arg(AGAIN)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .is_ok()
        })
    }
}

#[cfg(unix)]
mod unix {
    use super::AGAIN;
    use std::{
        ffi::{CStr, CString, c_char, c_int},
        mem::MaybeUninit,
        os::unix::ffi::OsStringExt,
        path::Path,
        ptr::null_mut,
        sync::{OnceLock, atomic::Ordering},
    };

    const ENDS: [c_int; 6] = [
        libc::SIGABRT,
        libc::SIGBUS,
        libc::SIGFPE,
        libc::SIGILL,
        libc::SIGSEGV,
        libc::SIGTRAP,
    ];
    const NOWHERE: &CStr = c"/dev/null";

    /// A call that needs nothing more but to be made. It stays for as long as the program runs.
    struct Ready {
        words: Vec<*mut c_char>,
        files: libc::posix_spawn_file_actions_t,
        look: libc::posix_spawnattr_t,
    }
    // SAFETY: Nothing in it changes once it is there.
    unsafe impl Send for Ready {}
    // SAFETY: As above.
    unsafe impl Sync for Ready {}
    static READY: OnceLock<Ready> = OnceLock::new();

    pub fn prepare() {
        let Some(words) = std::env::current_exe().ok().and_then(|at| words(&at)) else {
            return;
        };
        let words = words.into_iter().map(CString::into_raw);
        let words = words.chain([null_mut()]).collect();
        let mut files = MaybeUninit::uninit();
        let mut look = MaybeUninit::uninit();
        // SAFETY: Each writes what it is given room for, and what is used was written before.
        let ready = unsafe {
            let mut none = MaybeUninit::uninit();
            let mut well = libc::posix_spawn_file_actions_init(files.as_mut_ptr()) == 0
                && libc::posix_spawnattr_init(look.as_mut_ptr()) == 0
                && libc::sigemptyset(none.as_mut_ptr()) == 0;
            if !well {
                return;
            }
            for (at, how) in [
                (0, libc::O_RDONLY),
                (1, libc::O_WRONLY),
                (2, libc::O_WRONLY),
            ] {
                let to = files.as_mut_ptr();
                well &=
                    libc::posix_spawn_file_actions_addopen(to, at, NOWHERE.as_ptr(), how, 0) == 0;
            }
            // The signal that ends this one is held back meanwhile, and must not be in the next.
            well &= libc::posix_spawnattr_setsigmask(look.as_mut_ptr(), none.as_ptr()) == 0
                && libc::posix_spawnattr_setflags(
                    look.as_mut_ptr(),
                    libc::POSIX_SPAWN_SETSIGMASK as _,
                ) == 0;
            if !well {
                return;
            }
            Ready {
                words,
                files: files.assume_init(),
                look: look.assume_init(),
            }
        };
        if READY.set(ready).is_err() {
            return;
        }
        for signal in ENDS {
            // SAFETY: The handler makes only calls that a handler may make.
            unsafe {
                let mut to: libc::sigaction = std::mem::zeroed();
                to.sa_sigaction = ended as extern "C" fn(c_int) as usize;
                // A thread whose stack is full has another for this.
                to.sa_flags = libc::SA_ONSTACK;
                libc::sigemptyset(&mut to.sa_mask);
                libc::sigaction(signal, &to, null_mut());
            }
        }
    }

    /// What starts the client. On macOS the system does, once this one is gone: it opens an application that runs
    /// already no second time.
    fn words(program: &Path) -> Option<Vec<CString>> {
        let word = |path: &Path| CString::new(path.to_owned().into_os_string().into_vec()).ok();
        let is_app = |path: &&Path| path.extension().is_some_and(|extension| extension == "app");
        let app = program
            .ancestors()
            .find(is_app)
            .filter(|_| cfg!(target_os = "macos"));
        let again = CString::new(AGAIN).ok()?;
        let Some(app) = app else {
            return Some(vec![word(program)?, again]);
        };
        let script = c"while kill -0 \"$0\" 2> /dev/null; do sleep 0.1; done; exec open \"$1\" --args \"$2\"";
        Some(vec![
            c"/bin/sh".to_owned(),
            c"-c".to_owned(),
            script.to_owned(),
            CString::new(std::process::id().to_string()).ok()?,
            word(app)?,
            again,
        ])
    }

    /// It asks for no memory: another thread may have ended in the middle of that.
    pub fn begin() -> bool {
        let Some(ready) = READY.get() else {
            return false;
        };
        let mut process = 0;
        // SAFETY: Everything it reads was made ready and stays.
        unsafe {
            libc::posix_spawn(
                &mut process,
                ready.words[0],
                &ready.files,
                &ready.look,
                ready.words.as_ptr(),
                environment(),
            ) == 0
        }
    }

    #[cfg(target_os = "macos")]
    unsafe fn environment() -> *const *mut c_char {
        // SAFETY: The system keeps it for the program.
        unsafe { *libc::_NSGetEnviron() }
    }
    #[cfg(not(target_os = "macos"))]
    unsafe fn environment() -> *const *mut c_char {
        unsafe extern "C" {
            static environ: *const *mut c_char;
        }
        // SAFETY: As above.
        unsafe { environ }
    }

    extern "C" fn ended(signal: c_int) {
        let written = crate::reports::WRITTEN.load(Ordering::Relaxed);
        if written {
            super::come_back();
        } else {
            super::begin();
        }
        // The system keeps its own record of what the client could not write down, and ends it: it goes on where the
        // signal came from, which comes again.
        // SAFETY: A handler may make this call.
        unsafe { libc::signal(signal, libc::SIG_DFL) };
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn an_application_is_opened_by_the_system() {
            let said = |path: &str| {
                let words = words(Path::new(path)).unwrap().into_iter();
                words
                    .map(|word| word.into_string().unwrap())
                    .collect::<Vec<_>>()
            };
            assert_eq!(
                said("/opt/ows/open-workspace"),
                ["/opt/ows/open-workspace", AGAIN]
            );
            if cfg!(target_os = "macos") {
                let said = said("/Applications/Open Workspace.app/Contents/MacOS/open-workspace");
                assert_eq!(said[0], "/bin/sh");
                assert_eq!(said[4..], ["/Applications/Open Workspace.app", AGAIN]);
            }
        }
    }
}
