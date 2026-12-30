//! Starting a program with little around it, and ending it with everything it started.

use crate::find::{AGENT, Around};
use std::{
    ffi::OsString,
    io::{self, Read},
    path::Path,
    process::{Child, Command, Stdio},
    sync::mpsc,
    time::{Duration, Instant},
};

/// What of this client's own surroundings a program gets. None of these names a key or a sign-in.
const KEPT: &[&str] = if cfg!(windows) {
    &[
        "USERPROFILE",
        "HOMEDRIVE",
        "HOMEPATH",
        "USERNAME",
        "APPDATA",
        "LOCALAPPDATA",
        "PROGRAMDATA",
        "PROGRAMFILES",
        "PROGRAMFILES(X86)",
        "SYSTEMROOT",
        "SYSTEMDRIVE",
        "WINDIR",
        "COMSPEC",
        "PATHEXT",
        "TEMP",
        "TMP",
        "OS",
        "NUMBER_OF_PROCESSORS",
        "PROCESSOR_ARCHITECTURE",
    ]
} else {
    &[
        "HOME",
        "USER",
        "LOGNAME",
        "SHELL",
        "TMPDIR",
        "LANG",
        "LC_ALL",
        "LC_CTYPE",
        // Where the keyring of a Linux desktop is reached, in which these programs keep their sign-in.
        "DBUS_SESSION_BUS_ADDRESS",
        "XDG_RUNTIME_DIR",
        "XDG_CONFIG_HOME",
        "XDG_DATA_HOME",
    ]
};

pub const NO_FILE: &str = if cfg!(windows) { "NUL" } else { "/dev/null" };

/// For a program that is held to less: with the person's PATH and nothing else that this client happens to have.
pub fn command(program: &Path, around: &Around) -> Command {
    let mut command = Command::new(program);
    command.env_clear();
    for name in KEPT {
        if let Some(value) = std::env::var_os(name) {
            command.env(name, value);
        }
    }
    let said = around.said.iter().filter(|(name, _)| *name != AGENT);
    command.envs(said.map(|(name, value)| (name, value)));
    // A program written in JavaScript asks for `node`, which lies beside it.
    let beside = program.parent().into_iter().map(Path::to_owned);
    if let Ok(path) = std::env::join_paths(beside.chain(around.path.iter().cloned())) {
        command.env("PATH", path);
    }
    // The person's own configuration of Git lies in the home that is closed, and Git ends when it cannot read it.
    command.env("GIT_CONFIG_GLOBAL", NO_FILE);
    // Nobody is there who could type a name or a password: Git says that they are missing instead of waiting.
    command.env("GIT_TERMINAL_PROMPT", "0");
    let said = around.said.iter().find(|(name, _)| *name == "NO_PROXY");
    command.env("NO_PROXY", here_too(said.map(|(_, said)| said)));
    quiet(&mut command);
    command
}

/// The program as the person's own terminal would start it, with all that is around them there.
pub fn terminal(program: &Path, around: &Around) -> Command {
    let mut command = Command::new(program);
    if !around.whole.is_empty() {
        command.env_clear();
        command.envs(around.whole.iter().map(|(name, value)| (name, value)));
        // What the system gives to a program with a window and not to a shell, as the way to the person's keyring.
        for name in KEPT {
            if let Some(value) = std::env::var_os(name)
                && !around.whole.iter().any(|(known, _)| known == *name)
            {
                command.env(name, value);
            }
        }
    }
    // One that lies where the terminal does not look finds what it runs on beside it.
    let beside = program.parent().map(Path::to_owned);
    let beside = beside.filter(|beside| !around.path.contains(beside));
    if let Ok(path) = std::env::join_paths(beside.into_iter().chain(around.path.iter().cloned())) {
        command.env("PATH", path);
    }
    // It would take itself for one that another Claude Code started.
    command.env_remove("CLAUDECODE");
    command.env("GIT_TERMINAL_PROMPT", "0");
    for name in ["NO_PROXY", "no_proxy"] {
        let said = around.whole.iter().find(|(known, _)| known == name);
        let said = said.map(|(_, value)| value.clone());
        let said = said.or_else(|| std::env::var_os(name).filter(|_| around.whole.is_empty()));
        if said.is_some() || name == "NO_PROXY" {
            command.env(name, here_too(said.as_ref()));
        }
    }
    quiet(&mut command);
    command
}

/// The workspace's tools are on this computer: no proxy is asked for them.
fn here_too(said: Option<&OsString>) -> OsString {
    let mut here = OsString::from("127.0.0.1,localhost");
    if let Some(said) = said.filter(|said| !said.is_empty()) {
        here.push(",");
        here.push(said);
    }
    here
}

/// For a program that may ask for commands outside of its sandbox: those are to know who the person is, as in their own
/// terminal. What runs in the sandbox reaches neither the network nor the keys.
pub fn signs(command: &mut Command, around: &Around) {
    command.env_remove("GIT_CONFIG_GLOBAL");
    if let Some(agent) = around.agent() {
        command.env(AGENT, agent);
    }
}

#[cfg(unix)]
pub fn starts(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    path.metadata()
        .is_ok_and(|about| about.is_file() && about.permissions().mode() & 0o111 != 0)
}
#[cfg(windows)]
pub fn starts(path: &Path) -> bool {
    path.is_file()
}

/// The same as `quiet`, and away from the terminal that this client may have been started in: a shell that is asked as in
/// a terminal would take that for its own, and be stopped.
fn alone(command: &mut Command) {
    #[cfg(unix)]
    unsafe {
        std::os::unix::process::CommandExt::pre_exec(command, || {
            libc::setsid();
            Ok(())
        });
    }
    #[cfg(windows)]
    quiet(command);
}

/// Its own group, which is ended as one, and no window.
#[cfg(unix)]
fn quiet(command: &mut Command) {
    std::os::unix::process::CommandExt::process_group(command, 0);
}
#[cfg(windows)]
fn quiet(command: &mut Command) {
    std::os::windows::process::CommandExt::creation_flags(
        command,
        windows_sys::Win32::System::Threading::CREATE_NO_WINDOW,
    );
}

#[cfg(windows)]
pub use windows::terminal_now;

/// A program that runs. It and what it started end with this value.
pub struct Tree {
    pub child: Child,
    #[cfg(unix)]
    watch: Option<unix::Watch>,
    #[cfg(windows)]
    job: windows::Job,
    ended: bool,
}

impl Tree {
    /// One whose processes are noted from its beginning. What let go of it, or stayed when it fell over, ends as well.
    pub fn watched(command: Command) -> io::Result<Self> {
        #[cfg(unix)]
        {
            let mut command = command;
            unix::adopts(&mut command);
            let mut tree = Self::start(command)?;
            tree.watch = Some(unix::Watch::of(&tree.child));
            Ok(tree)
        }
        // The job holds them all in any case.
        #[cfg(windows)]
        Self::start(command)
    }

    pub fn start(mut command: Command) -> io::Result<Self> {
        let child = command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        Ok(Self {
            #[cfg(unix)]
            watch: None,
            #[cfg(windows)]
            job: windows::Job::around(&child),
            child,
            ended: false,
        })
    }

    /// Whether the program itself has ended. What it started may still hold its output, which then has no end.
    pub fn is_gone(&mut self) -> bool {
        #[cfg(unix)]
        return unix::is_gone(&self.child);
        #[cfg(windows)]
        matches!(self.child.try_wait(), Ok(Some(_)) | Err(_))
    }

    /// Asks it to end, and ends it by force after a moment.
    pub fn end(&mut self) {
        if std::mem::replace(&mut self.ended, true) {
            return;
        }
        #[cfg(unix)]
        unix::end(&mut self.child, self.watch.take());
        #[cfg(windows)]
        self.job.end();
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Drop for Tree {
    fn drop(&mut self) {
        self.end();
    }
}

/// What a short command prints, if it ends well in time. What it prints is little: more than that is not read.
pub fn answer(mut command: Command, limit: Duration) -> Option<String> {
    alone(&mut command);
    let mut tree = Tree::start(command).ok()?;
    drop(tree.child.stdin.take());
    let mut from = tree.child.stdout.take()?.take(200_000);
    let (tell, heard) = mpsc::channel();
    std::thread::spawn(move || {
        let mut said = Vec::new();
        let _ = from.read_to_end(&mut said);
        let _ = tell.send(said);
    });
    let until = Instant::now() + limit;
    let said = heard.recv_timeout(limit).ok()?;
    while Instant::now() < until {
        if let Some(status) = tree.child.try_wait().ok()? {
            return status
                .success()
                .then(|| String::from_utf8_lossy(&said).into_owned());
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    None
}

#[cfg(unix)]
mod unix {
    use std::{
        process::Child,
        sync::{
            Arc, Mutex,
            atomic::{AtomicBool, Ordering},
        },
        thread::JoinHandle,
        time::{Duration, Instant},
    };

    /// The process and when it began: a number is given to another process later.
    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
    struct One {
        id: i32,
        began: u64,
    }
    struct About {
        one: One,
        parent: i32,
        group: i32,
    }

    /// How often all of them are looked up. It is less than a number takes to come round again.
    const PACE: Duration = Duration::from_millis(200);

    /// The processes of a program, noted while it runs. One that lets go of its parent belongs to the system from then
    /// on, and nothing tells any more whose it was.
    pub struct Watch {
        known: Arc<Mutex<Vec<One>>>,
        over: Arc<AtomicBool>,
        thread: Option<JoinHandle<()>>,
    }

    impl Watch {
        pub fn of(child: &Child) -> Self {
            let root = child.id() as i32;
            let known = Arc::new(Mutex::new(vec![]));
            let over = Arc::new(AtomicBool::new(false));
            let (notes, ends) = (known.clone(), over.clone());
            let thread = std::thread::spawn(move || {
                let mut births = Births::of(root);
                let mut last = None::<Instant>;
                while !ends.load(Ordering::Acquire) {
                    if last.is_none_or(|last| last.elapsed() >= PACE) {
                        last = Some(Instant::now());
                        let mut known = notes.lock().unwrap();
                        grow(root, &mut known, &everything());
                        known.iter().for_each(|one| births.follow(one.id));
                    }
                    // A shell that starts something and goes is there for a few milliseconds.
                    for parent in births.next(Duration::from_millis(50)) {
                        let new: Vec<About> =
                            children(parent).into_iter().filter_map(about).collect();
                        let mut known = notes.lock().unwrap();
                        for About { one, .. } in new {
                            if !known.contains(&one) {
                                known.push(one);
                                births.follow(one.id);
                            }
                        }
                    }
                }
            });
            Self {
                known,
                over,
                thread: Some(thread),
            }
        }

        fn end(mut self) -> Vec<One> {
            self.over.store(true, Ordering::Release);
            if let Some(thread) = self.thread.take() {
                let _ = thread.join();
            }
            std::mem::take(&mut *self.known.lock().unwrap())
        }
    }

    /// Adds everything that comes from the program or from one that is known: what it started, and what is in the
    /// group that it led, also after it ended. One whose number is another's now is forgotten.
    fn grow(root: i32, known: &mut Vec<One>, all: &[About]) {
        let standing = |id: i32| all.iter().find(|about| about.one.id == id);
        known.retain(|one| match standing(one.id) {
            Some(about) => about.one == *one,
            None => all.iter().any(|about| about.group == one.id),
        });
        // The number of the program is its own until it is waited for.
        let mut from: Vec<(i32, bool)> = vec![(root, true)];
        from.extend(known.iter().map(|one| (one.id, standing(one.id).is_some())));
        while let Some((id, stands)) = from.pop() {
            for About { one, parent, group } in all {
                let is_new = one.id != root && !known.contains(one);
                if is_new && (stands && *parent == id || *group == id) {
                    known.push(*one);
                    from.push((one.id, true));
                }
            }
        }
    }

    /// Ends the program and everything that is known to come from it, first by asking and then by force.
    pub fn end(child: &mut Child, watch: Option<Watch>) {
        let root = child.id() as i32;
        let mut known = watch.map(Watch::end).unwrap_or_default();
        grow(root, &mut known, &everything());
        send(root, libc::SIGTERM);
        let ends = |known: &[One], signal| {
            for one in known.iter().filter(|one| stands(**one)) {
                send(one.id, signal);
            }
        };
        ends(&known, libc::SIGTERM);
        let until = Instant::now() + Duration::from_millis(1500);
        let mut waited = false;
        while Instant::now() < until {
            waited = waited || matches!(child.try_wait(), Ok(Some(_)) | Err(_));
            if waited && !known.iter().any(|one| stands(*one)) {
                return;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        if !waited {
            // What was started since is looked up once more, as long as the number of the program is its own.
            grow(root, &mut known, &everything());
            send(root, libc::SIGKILL);
        }
        ends(&known, libc::SIGKILL);
    }

    /// It is seen and not waited for, so that its number stays its own until [`end`].
    pub fn is_gone(child: &Child) -> bool {
        // SAFETY: the structure is numbers alone, and one of zeros says that nothing has happened.
        unsafe {
            let mut info: libc::siginfo_t = std::mem::zeroed();
            let how = libc::WEXITED | libc::WNOHANG | libc::WNOWAIT;
            libc::waitid(libc::P_PID, child.id(), &mut info, how) != 0 || info.si_signo != 0
        }
    }

    fn send(id: i32, signal: i32) {
        // SAFETY: `kill` takes any number. This one was just seen to be of a process that the program started, or is
        // of the program itself, which was not waited for.
        unsafe { libc::kill(id, signal) };
    }

    fn stands(one: One) -> bool {
        about(one.id).is_some_and(|about| about.one == one)
    }

    fn everything() -> Vec<About> {
        ids().into_iter().filter_map(about).collect()
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        const ROOT: i32 = 10;

        fn one(id: i32, began: u64) -> One {
            One { id, began }
        }
        fn all(them: &[(i32, u64, i32, i32)]) -> Vec<About> {
            let about = |(id, began, parent, group): &(i32, u64, i32, i32)| About {
                one: one(*id, *began),
                parent: *parent,
                group: *group,
            };
            them.iter().map(about).collect()
        }
        fn noted(before: &[One], them: &[(i32, u64, i32, i32)]) -> Vec<One> {
            let mut known = before.to_vec();
            grow(ROOT, &mut known, &all(them));
            known.sort_by_key(|one| one.id);
            known
        }

        #[test]
        fn what_comes_from_a_program_is_known_after_it_let_go() {
            let shell = (20, 2, ROOT, 20);
            let other = (99, 1, 1, 99);
            let before = noted(&[], &[(ROOT, 1, 5, ROOT), shell, (21, 3, 20, 20), other]);
            assert_eq!(before, [one(20, 2), one(21, 3)]);
            // The shell is gone, its child belongs to the system, and so does what that started in the same group.
            let after = noted(
                &before,
                &[(21, 3, 1, 20), (22, 4, 1, 20), (23, 5, 22, 23), other],
            );
            assert_eq!(after, [one(20, 2), one(21, 3), one(22, 4), one(23, 5)]);
            // The program fell over, and what was in its own group is there.
            assert_eq!(noted(&[], &[(24, 6, 1, ROOT), other]), [one(24, 6)]);
        }

        #[test]
        fn a_number_that_is_another_ones_now_is_none_of_the_program() {
            let before = [one(20, 2), one(21, 3)];
            // Somebody else has the number, with a child and a group of its own.
            let now = noted(&before, &[(20, 9, 1, 20), (30, 10, 20, 20), (21, 3, 1, 21)]);
            assert_eq!(now, [one(21, 3)]);
            // And one that is gone with its whole group is forgotten before that can be.
            assert_eq!(noted(&before, &[(21, 3, 1, 21)]), [one(21, 3)]);
        }
    }

    #[cfg(target_os = "macos")]
    pub use macos::adopts;
    #[cfg(target_os = "macos")]
    use macos::{Births, about, children, ids};
    #[cfg(target_os = "macos")]
    mod macos {
        use super::{About, One};
        use std::{process::Command, time::Duration};

        /// The numbers that the system fills into a list as long as it is said to be.
        fn listed(room: usize, list: impl Fn(*mut libc::c_void, i32) -> i32) -> Vec<i32> {
            let mut ids = vec![0i32; room];
            let filled = list(ids.as_mut_ptr().cast(), (room * size_of::<i32>()) as i32);
            ids.truncate(filled.max(0) as usize);
            ids
        }
        pub(super) fn ids() -> Vec<i32> {
            // SAFETY: the list is as long as it is said to be. Without one the system says how many there are.
            unsafe {
                let room = libc::proc_listallpids(std::ptr::null_mut(), 0).max(0) as usize + 64;
                listed(room, |to, bytes| libc::proc_listallpids(to, bytes))
            }
        }
        pub(super) fn children(parent: i32) -> Vec<i32> {
            // SAFETY: as above.
            listed(256, |to, bytes| unsafe {
                libc::proc_listchildpids(parent, to, bytes)
            })
        }

        pub(super) fn about(id: i32) -> Option<About> {
            // SAFETY: the structure is numbers alone, and the system fills it whole or says less.
            unsafe {
                let mut info: libc::proc_bsdinfo = std::mem::zeroed();
                let size = size_of::<libc::proc_bsdinfo>() as i32;
                let to = (&raw mut info).cast();
                let filled = libc::proc_pidinfo(id, libc::PROC_PIDTBSDINFO, 0, to, size);
                (filled == size && info.pbi_status != libc::SZOMB).then(|| About {
                    one: One {
                        id,
                        began: info.pbi_start_tvsec * 1_000_000 + info.pbi_start_tvusec,
                    },
                    parent: info.pbi_ppid as i32,
                    group: info.pbi_pgid as i32,
                })
            }
        }

        /// Here an orphan goes to the system at once.
        pub fn adopts(_: &mut Command) {}

        /// The system says when one of these processes starts another.
        pub struct Births(i32);

        impl Births {
            pub fn of(root: i32) -> Self {
                // SAFETY: it takes nothing, and what it answers is this value's own.
                let mut births = Self(unsafe { libc::kqueue() });
                births.follow(root);
                births
            }
            pub fn follow(&mut self, id: i32) {
                let event = libc::kevent {
                    ident: id as usize,
                    filter: libc::EVFILT_PROC,
                    flags: libc::EV_ADD | libc::EV_CLEAR,
                    fflags: libc::NOTE_FORK,
                    data: 0,
                    udata: std::ptr::null_mut(),
                };
                // SAFETY: one event goes in and none comes out. A process that is gone is refused.
                unsafe {
                    libc::kevent(self.0, &event, 1, std::ptr::null_mut(), 0, std::ptr::null())
                };
            }
            /// Those that started something, within this time.
            pub fn next(&mut self, wait: Duration) -> Vec<i32> {
                // SAFETY: the events are numbers alone, as many as is said, and the system says how many it filled.
                unsafe {
                    let mut events: [libc::kevent; 32] = std::mem::zeroed();
                    let wait = libc::timespec {
                        tv_sec: 0,
                        tv_nsec: wait.subsec_nanos().into(),
                    };
                    let to = events.as_mut_ptr();
                    let filled = libc::kevent(self.0, std::ptr::null(), 0, to, 32, &wait);
                    if filled < 0 {
                        std::thread::sleep(Duration::from_millis(20));
                    }
                    let events = events.iter().take(filled.max(0) as usize);
                    events.map(|event| event.ident as i32).collect()
                }
            }
        }
        impl Drop for Births {
            fn drop(&mut self) {
                // SAFETY: it is this value's own and is closed once.
                unsafe { libc::close(self.0) };
            }
        }
    }

    #[cfg(not(target_os = "macos"))]
    pub use linux::adopts;
    #[cfg(not(target_os = "macos"))]
    use linux::{Births, about, children, ids};
    #[cfg(not(target_os = "macos"))]
    mod linux {
        use super::{About, One};
        use std::{
            os::unix::process::CommandExt,
            process::Command,
            time::{Duration, Instant},
        };

        pub(super) fn ids() -> Vec<i32> {
            let entries = std::fs::read_dir("/proc").into_iter().flatten().flatten();
            entries
                .filter_map(|entry| entry.file_name().to_str()?.parse().ok())
                .collect()
        }
        /// Each thread has its own, and those that lost their parent are with one of the program's.
        pub(super) fn children(parent: i32) -> Vec<i32> {
            let threads = std::fs::read_dir(format!("/proc/{parent}/task"));
            let threads = threads.into_iter().flatten().flatten();
            let lists = threads
                .filter_map(|thread| std::fs::read_to_string(thread.path().join("children")).ok());
            lists
                .flat_map(|list| {
                    let ids = list
                        .split_whitespace()
                        .map(str::parse)
                        .filter_map(Result::ok);
                    ids.collect::<Vec<_>>()
                })
                .collect()
        }

        pub(super) fn about(id: i32) -> Option<About> {
            let line = std::fs::read_to_string(format!("/proc/{id}/stat")).ok()?;
            // The name stands in parentheses and may hold anything, also a parenthesis.
            let words: Vec<&str> = line.rsplit_once(") ")?.1.split(' ').collect();
            (words.first() != Some(&"Z")).then_some(())?;
            Some(About {
                one: One {
                    id,
                    began: words.get(19)?.parse().ok()?,
                },
                parent: words.get(1)?.parse().ok()?,
                group: words.get(2)?.parse().ok()?,
            })
        }

        /// What lets go of its parent goes to the program, and not to the system, for as long as the program runs.
        pub fn adopts(command: &mut Command) {
            // SAFETY: between the two it calls nothing but the system.
            unsafe {
                command.pre_exec(|| {
                    libc::prctl(libc::PR_SET_CHILD_SUBREAPER, 1 as libc::c_ulong);
                    Ok(())
                });
            }
        }

        /// The system does not say when one starts another, so each of them is asked every now and then.
        pub struct Births {
            ids: Vec<i32>,
            asked: Option<Instant>,
        }
        impl Births {
            pub fn of(root: i32) -> Self {
                Self {
                    ids: vec![root],
                    asked: None,
                }
            }
            pub fn follow(&mut self, id: i32) {
                if !self.ids.contains(&id) {
                    self.ids.push(id);
                }
            }
            pub fn next(&mut self, wait: Duration) -> Vec<i32> {
                // Many of them take longer to ask, and are asked less often for it.
                let took = self.asked.map_or(Duration::ZERO, |asked| asked.elapsed());
                std::thread::sleep((took * 10).clamp(Duration::from_millis(10), wait));
                self.ids.retain(|id| about(*id).is_some());
                self.asked = Some(Instant::now());
                self.ids.clone()
            }
        }
    }
}

#[cfg(windows)]
mod windows {
    use std::{
        ffi::OsString,
        os::windows::{ffi::OsStringExt, io::AsRawHandle},
        process::Child,
        ptr, slice,
    };
    use windows_sys::Win32::{
        Foundation::{CloseHandle, HANDLE},
        Security::{TOKEN_DUPLICATE, TOKEN_QUERY},
        System::{
            Environment::{CreateEnvironmentBlock, DestroyEnvironmentBlock},
            JobObjects::{
                AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
                JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation,
                SetInformationJobObject, TerminateJobObject,
            },
            Threading::{GetCurrentProcess, OpenProcessToken},
        },
    };

    /// What the system gives to a terminal of this person that is opened now. Nothing where it does not say it.
    pub fn terminal_now() -> Vec<(OsString, OsString)> {
        let mut said = vec![];
        // SAFETY: the block is read before it is given back. It is one text after the other, each with a zero at its
        // end, and an empty one after the last.
        unsafe {
            let (mut person, mut block) = (ptr::null_mut(), ptr::null_mut());
            if OpenProcessToken(
                GetCurrentProcess(),
                TOKEN_QUERY | TOKEN_DUPLICATE,
                &mut person,
            ) == 0
            {
                return said;
            }
            let is_there = CreateEnvironmentBlock(&mut block, person, 0) != 0;
            CloseHandle(person);
            if !is_there {
                return said;
            }
            let mut at: *const u16 = block.cast();
            while *at != 0 {
                let long = (0..).take_while(|next| *at.add(*next) != 0).count();
                let one = slice::from_raw_parts(at, long);
                at = at.add(long + 1);
                // The name of a drive's own folder begins with the sign itself.
                let ends = one.iter().skip(1).position(|unit| *unit == u16::from(b'='));
                if let Some(ends) = ends.filter(|_| one[0] != u16::from(b'=')) {
                    let (name, value) = (&one[..=ends], &one[ends + 2..]);
                    said.push((OsString::from_wide(name), OsString::from_wide(value)));
                }
            }
            DestroyEnvironmentBlock(block);
        }
        said
    }

    /// What holds a program and all it starts. Windows ends them with it, also when this client ends by force.
    pub struct Job(HANDLE);
    // SAFETY: the handle is of an object of the system, which any thread may use.
    unsafe impl Send for Job {}

    impl Job {
        pub fn around(child: &Child) -> Self {
            // SAFETY: the structure is numbers alone, of the size that is said, and the child has not been waited for.
            unsafe {
                let job = CreateJobObjectW(ptr::null(), ptr::null());
                let mut limits: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
                limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
                SetInformationJobObject(
                    job,
                    JobObjectExtendedLimitInformation,
                    (&raw const limits).cast(),
                    size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
                );
                AssignProcessToJobObject(job, child.as_raw_handle());
                Self(job)
            }
        }
        pub fn end(&self) {
            // SAFETY: the handle is this value's own.
            unsafe { TerminateJobObject(self.0, 1) };
        }
    }
    impl Drop for Job {
        fn drop(&mut self) {
            // SAFETY: as above, and it is closed once.
            unsafe { CloseHandle(self.0) };
        }
    }

    #[cfg(test)]
    mod tests {
        use super::super::*;

        #[test]
        fn a_terminal_that_is_opened_now_is_known() {
            let said = terminal_now();
            let of = |asked: &str| {
                let mut all = said.iter();
                all.find_map(|(name, value)| name.eq_ignore_ascii_case(asked).then_some(value))
            };
            assert!(std::path::Path::new(of("USERPROFILE").unwrap()).is_dir());
            let path: Vec<_> = std::env::split_paths(of("PATH").unwrap()).collect();
            let system = std::env::var_os("SYSTEMROOT").unwrap();
            assert!(path.iter().any(|place| place.starts_with(&system)));
            assert!(said.iter().all(|(name, _)| !name.is_empty()));
        }
    }
}
