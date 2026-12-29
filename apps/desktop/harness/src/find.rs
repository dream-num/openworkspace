//! Where the programs are. A client that the system started does not have the folders of the person's terminal, so
//! their shell is asked, and the places where the installers of these programs put them are looked at as well.

use crate::{Kind, process, work::Ruling};
use std::{
    collections::HashSet,
    ffi::{OsStr, OsString},
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::Arc,
    time::Duration,
};

/// A program that was found, with its version. Where it lies stays inside this crate.
#[derive(Clone)]
pub struct Program {
    pub kind: Kind,
    pub version: String,
    pub(crate) path: PathBuf,
    pub(crate) around: Arc<Around>,
    /// Said before the arguments of every start. Only a pretended program has any.
    pub(crate) before: Vec<OsString>,
    /// What the file was when its version was asked for.
    pub(crate) stamp: Stamp,
    /// What an administrator said of this version.
    pub(crate) ruled: Option<bool>,
}

type Stamp = Option<(PathBuf, u64, Option<std::time::SystemTime>, i64)>;

/// What changes when a program is replaced by another version of itself. Installers often give files the time of
/// their making, so the system's own note of the last change is a part of it.
pub(crate) fn stamp(path: &Path) -> Stamp {
    let real = fs::canonicalize(path).ok()?;
    let about = real.metadata().ok()?;
    #[cfg(unix)]
    let changed = std::os::unix::fs::MetadataExt::ctime(&about);
    #[cfg(not(unix))]
    let changed = 0;
    Some((real, about.len(), about.modified().ok(), changed))
}

/// Nothing says where it lies, also where it is written out for a report.
impl std::fmt::Debug for Program {
    fn fmt(&self, to: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(to, "{} {}", self.kind.name(), self.version)
    }
}

impl Program {
    /// Whether this client was tried with its version.
    pub fn tried(&self) -> bool {
        self.kind.knows(&self.version)
    }
    /// Whether it has to be updated before it can work here.
    pub fn is_old(&self) -> bool {
        self.kind.is_past(&self.version)
    }
    /// Under what an administrator says of versions now.
    pub fn under(mut self, rulings: &[Ruling]) -> Self {
        self.ruled = Ruling::on(rulings, self.kind, &self.version);
        self
    }
    /// Whether its version may do more than read. An administrator's word stands above what this client was tried with.
    pub fn trusted(&self) -> bool {
        self.ruled.unwrap_or_else(|| self.tried())
    }
    pub fn stopped(&self) -> bool {
        self.ruled == Some(false)
    }

    /// Whether it is still the file whose version is known. These programs update themselves.
    pub fn stands(&self) -> bool {
        self.stamp.is_some() && self.stamp == stamp(&self.path)
    }
}

/// What a program is given of the person's surroundings. One that is held to less gets where programs are, and where
/// the person told these programs to keep their sign-in. A key in a variable is left out for it.
#[derive(Default)]
pub(crate) struct Around {
    pub path: Vec<PathBuf>,
    pub said: Vec<(&'static str, OsString)>,
    /// Everything that a terminal of theirs has around it, keys as well, for a program that runs as it does there. It is
    /// given to nothing else and never written out. Empty where the shell did not say it.
    pub whole: Vec<(OsString, OsString)>,
}
impl Around {
    pub fn agent(&self) -> Option<&OsString> {
        let mut said = self.said.iter();
        said.find_map(|(name, value)| (*name == AGENT).then_some(value))
    }

    /// One variable of the person's terminal.
    fn has(&mut self, name: OsString, value: OsString) {
        if is_named(&name, "PATH") {
            self.path = std::env::split_paths(&value).collect();
        }
        if let Some(name) = ASKED.iter().find(|asked| is_named(&name, asked)) {
            self.said.retain(|(known, _)| known != name);
            self.said.push((name, value.clone()));
        }
        self.whole.push((name, value));
    }
}
/// Windows writes a name as somebody once did: its own `PATH` is `Path`.
fn is_named(name: &OsStr, asked: &str) -> bool {
    if cfg!(windows) {
        name.eq_ignore_ascii_case(asked)
    } else {
        name == asked
    }
}

/// Variables of the person's shell that a program needs to find its own sign-in, or the way out of their network.
const ASKED: &[&str] = &[
    "CODEX_HOME",
    "CLAUDE_CONFIG_DIR",
    "HTTPS_PROXY",
    "HTTP_PROXY",
    "ALL_PROXY",
    "NO_PROXY",
    "SSL_CERT_FILE",
    "NODE_EXTRA_CA_CERTS",
    AGENT,
];
/// Where the keys of SSH are signed with. A program hears of it only for a command outside of its sandbox.
pub(crate) const AGENT: &str = "SSH_AUTH_SOCK";
const MARK: &str = "<<open-workspace>>";

/// The programs of these kinds on this computer, each in its newest version. It starts the person's shell and each
/// program once, so it is asked only after a person asked for it, and for what they connected.
pub fn look(kinds: &[Kind]) -> Vec<Program> {
    let around = Arc::new(around());
    let places = places(&around.path);
    std::thread::scope(|scope| {
        let looks: Vec<_> = kinds
            .iter()
            .map(|kind| scope.spawn(|| newest(*kind, &places, &around)))
            .collect();
        let found = looks.into_iter().filter_map(|look| look.join().ok());
        found.flatten().collect()
    })
}

pub(crate) fn newest(kind: Kind, places: &[PathBuf], around: &Arc<Around>) -> Option<Program> {
    let mut seen = HashSet::new();
    let found = places
        .iter()
        .flat_map(|place| files(place, kind.command()))
        .filter(|path| seen.insert(fs::canonicalize(path).unwrap_or_else(|_| path.clone())));
    let mut best: Option<Program> = None;
    for path in found {
        let Some(version) = version(kind, &path, around) else {
            continue;
        };
        if best
            .as_ref()
            .is_none_or(|best| order(&version) > order(&best.version))
        {
            best = Some(Program {
                kind,
                version,
                stamp: stamp(&path),
                path,
                around: around.clone(),
                before: vec![],
                ruled: None,
            });
        }
    }
    best
}

fn files(place: &Path, command: &str) -> Vec<PathBuf> {
    let names: &[&str] = if cfg!(windows) {
        &[".exe", ".cmd"]
    } else {
        &[""]
    };
    names
        .iter()
        .map(|end| place.join(format!("{command}{end}")))
        .filter(|path| process::starts(path))
        .collect()
}

/// How long a program may take to say its version. The first start after an installation is the slow one: Windows looks
/// through a file of 300 MB for viruses, and some unpack themselves. On a busy computer goose was seen to take 10
/// seconds, Copilot 34, Antigravity 39 and Cursor 54. One that is ended before begins again each time and is never found.
const FIRST_START: Duration = Duration::from_secs(90);

fn version(kind: Kind, path: &Path, around: &Around) -> Option<String> {
    let mut command = process::command(path, around);
    command.arg("--version");
    let said = process::answer(command, FIRST_START)?;
    is_of(kind, &said).then(|| numbered(&said)).flatten()
}
/// Whether an answer is of this program. An older one that runs a command on many computers is called `dsh` as well, and
/// says its name beside the version.
fn is_of(kind: Kind, said: &str) -> bool {
    kind != Kind::DeepSeek || said.split_whitespace().count() == 1
}
/// The version in what a program says of itself. Copilot ends a sentence with it.
fn numbered(said: &str) -> Option<String> {
    said.split_whitespace()
        .map(|word| word.trim_start_matches('v').trim_end_matches(['.', ',']))
        .find(|word| word.contains('.') && word.starts_with(|first: char| first.is_ascii_digit()))
        .map(|word| word.chars().take(40).collect())
}

pub(crate) fn order(version: &str) -> Vec<u64> {
    let numbers = version.split(['.', '-', '+']);
    numbers.map_while(|part| part.parse().ok()).collect()
}

fn around() -> Around {
    let mut around = Around {
        path: std::env::var_os("PATH")
            .map(|path| std::env::split_paths(&path).collect())
            .unwrap_or_default(),
        said: ASKED
            .iter()
            .filter_map(|name| Some((*name, std::env::var_os(name)?)))
            .collect(),
        whole: vec![],
    };
    if !cfg!(windows)
        && let Some(shell) = std::env::var_os("SHELL")
    {
        // As a terminal starts it. Some people's files wait for a terminal then: they are asked the quieter way.
        let said = ["-ilc", "-lc"].iter().find_map(|how| {
            let mut command = Command::new(&shell);
            command.arg(how).arg(says_all());
            let said = process::answer(command, Duration::from_secs(10))?;
            said.contains(MARK).then_some(said)
        });
        if let Some(said) = said {
            read_shell(&said, &mut around);
        }
    }
    #[cfg(windows)]
    {
        // This client has what was set when it was started, which may be days ago. A program that was installed since
        // is only where a terminal looks that is opened now.
        let before = std::mem::take(&mut around.path);
        for (name, value) in process::terminal_now() {
            around.has(name, value);
        }
        let more = before
            .into_iter()
            .filter(|place| !around.path.contains(place));
        let more: Vec<_> = more.collect();
        around.path.extend(more);
    }
    around.path.retain(|place| place.is_absolute());
    around
}

/// Has a shell of any kind say its variables. A value may have several lines, and what the person's own files print
/// comes before, so a mark stands before the first and after each.
fn says_all() -> String {
    format!(
        "awk 'BEGIN {{ mark = \"\\n{MARK}\\n\"; printf \"%s\", mark; for (name in ENVIRON) printf \"%s=%s%s\", name, ENVIRON[name], mark }}'"
    )
}

/// What a shell has only for itself.
const SHELLS: &[&str] = &["_", "PWD", "OLDPWD", "SHLVL"];

fn read_shell(said: &str, around: &mut Around) {
    let mark = format!("\n{MARK}\n");
    let mut all = said.split(&mark);
    all.next();
    for one in all {
        let Some((name, value)) = one.split_once('=') else {
            continue;
        };
        if name.is_empty() || value.is_empty() || SHELLS.contains(&name) {
            continue;
        }
        around.has(name.into(), value.into());
    }
}

pub(crate) fn home() -> Option<PathBuf> {
    let name = if cfg!(windows) { "USERPROFILE" } else { "HOME" };
    let home = PathBuf::from(std::env::var_os(name)?);
    home.is_absolute().then_some(home)
}

/// What builds and tests of a project need from the person's home, which is closed to a program otherwise: compilers,
/// runtimes and the packages they fetched. None of these holds a sign-in, which is why some are named in parts.
const TOOLS: &[&str] = &[
    ".cargo/bin",
    ".cargo/registry",
    ".cargo/git",
    ".rustup",
    ".nvm",
    ".volta",
    ".bun",
    ".deno",
    ".pyenv",
    ".rbenv",
    ".asdf",
    ".sdkman",
    "go/bin",
    "go/pkg",
    ".m2/repository",
    ".gradle/caches",
    ".gradle/wrapper",
    ".local/share/fnm",
    ".local/share/mise",
    ".local/share/pnpm",
    ".local/share/uv",
    "Library/pnpm",
    "AppData/Local/pnpm",
    "AppData/Local/Programs/Python",
    "AppData/Roaming/npm",
];

/// Those of them that are here.
pub(crate) fn tools(home: &Path) -> Vec<PathBuf> {
    let tools = TOOLS.iter().map(|name| home.join(name));
    tools.filter(|tool| tool.is_dir()).collect()
}

/// Where installers put a program, after what the person's terminal looks through.
fn places(path: &[PathBuf]) -> Vec<PathBuf> {
    let mut places = path.to_vec();
    let mut under = |root: Option<PathBuf>, names: &[&str]| {
        if let Some(root) = root {
            places.extend(names.iter().map(|name| root.join(name)));
        }
    };
    if cfg!(windows) {
        let folder = |name: &str| std::env::var_os(name).map(PathBuf::from);
        under(home(), &[r".local\bin", r".bun\bin", r"scoop\shims"]);
        under(folder("APPDATA"), &["npm"]);
        under(
            folder("LOCALAPPDATA"),
            &[
                "pnpm",
                r"Microsoft\WindowsApps",
                r"Microsoft\WinGet\Links",
                // The app of DeepSeek Harness brings the command along, and puts it on the PATH only when it is asked to.
                r"Programs\DeepSeek Harness\resources\runtime\cli\bin",
            ],
        );
        return places;
    }
    under(
        home(),
        &[
            ".local/bin",
            ".claude/local",
            ".npm-global/bin",
            ".volta/bin",
            ".bun/bin",
            ".asdf/shims",
            ".local/share/mise/shims",
            ".local/share/pnpm",
            "Library/pnpm",
        ],
    );
    places.extend(["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin"].map(PathBuf::from));
    if cfg!(target_os = "macos") {
        // As on Windows.
        let inside = "Applications/DeepSeek Harness.app/Contents/Resources/runtime/cli/bin";
        places.push(Path::new("/").join(inside));
        places.extend(home().map(|home| home.join(inside)));
    }
    // Homebrew on Linux, which has a user of its own.
    places.push(Path::new("/home").join("linuxbrew/.linuxbrew/bin"));
    // What manages versions of Node.js has a folder for each, and puts one on the PATH of a terminal only.
    for (root, end) in [
        (".nvm/versions/node", "bin"),
        (".local/share/fnm/node-versions", "installation/bin"),
    ] {
        let versions = home().and_then(|home| fs::read_dir(home.join(root)).ok());
        places.extend(
            versions
                .into_iter()
                .flatten()
                .flatten()
                .map(|entry| entry.path().join(end)),
        );
    }
    places
}

/// Whether a folder can be given to a program: one that exists, and neither the person's whole home nor what holds it.
pub fn folder_fits(folder: &Path) -> bool {
    let Ok(folder) = fs::canonicalize(folder) else {
        return false;
    };
    let home = home().and_then(|home| fs::canonicalize(home).ok());
    folder.is_dir()
        && folder.parent().is_some()
        && home.is_none_or(|home| !home.starts_with(&folder))
}

/// What this computer is called in its network, for a name that the person may change.
pub fn computer() -> Option<String> {
    #[cfg(unix)]
    let name = {
        let mut name = [0u8; 256];
        // One byte is left for the zero at the end.
        let told = unsafe { libc::gethostname(name.as_mut_ptr().cast(), name.len() - 1) };
        let end = name.iter().position(|byte| *byte == 0)?;
        (told == 0).then(|| String::from_utf8_lossy(&name[..end]).into_owned())
    };
    #[cfg(not(unix))]
    let name = std::env::var("COMPUTERNAME").ok();
    called(&name?)
}
/// Without the domain, which the network adds and nobody calls it by.
fn called(name: &str) -> Option<String> {
    let first = name.split('.').next()?.trim();
    let is_said = !first.is_empty() && first != "localhost" && !first.contains(char::is_control);
    is_said.then(|| first.chars().take(80).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_version_is_the_number_and_nothing_after_it() {
        for (said, version) in [
            (
                "GitHub Copilot CLI 1.0.129.\nRun 'copilot update'.",
                "1.0.129",
            ),
            ("kiro-cli 3.14.0", "3.14.0"),
            ("v2.1.337 (Claude Code)", "2.1.337"),
            ("2026.12.23-045d656", "2026.12.23-045d656"),
        ] {
            assert_eq!(numbered(said).as_deref(), Some(version));
        }
        assert_eq!(numbered("no number"), None);
    }

    #[test]
    fn another_program_of_the_same_name_is_none() {
        assert!(is_of(Kind::DeepSeek, "0.2.2-rc.3\n"));
        assert!(!is_of(
            Kind::DeepSeek,
            "Distributed Shell / Dancer's shell version 0.25.10"
        ));
        assert!(is_of(Kind::Codex, "codex-cli 0.172.0\n"));
    }

    #[test]
    fn a_computer_is_called_by_its_first_name() {
        assert_eq!(called("Study.local").as_deref(), Some("Study"));
        assert_eq!(called("line-4.plant.example").as_deref(), Some("line-4"));
        assert_eq!(called("localhost"), None);
        assert_eq!(called(""), None);
    }

    #[test]
    fn what_a_shell_prints_before_its_answer_is_left_out() {
        let mut around = Around::default();
        let path = std::env::join_paths(["/one", "/two"]).unwrap();
        let path = path.to_str().unwrap();
        let said = [
            "Welcome!\nHOME=/nowhere".to_owned(),
            format!("PATH={path}"),
            "CODEX_HOME=/elsewhere".into(),
            "THEIRS=one\ntwo=2".into(),
            "PWD=/one".into(),
            "NOTHING=".into(),
            String::new(),
        ];
        read_shell(&said.join(&format!("\n{MARK}\n")), &mut around);
        assert_eq!(around.path, [PathBuf::from("/one"), PathBuf::from("/two")]);
        assert_eq!(around.said, [("CODEX_HOME", "/elsewhere".into())]);
        let names: Vec<_> = around.whole.iter().map(|(name, _)| name).collect();
        assert_eq!(names, ["PATH", "CODEX_HOME", "THEIRS"]);
        assert_eq!(around.whole[2].1, "one\ntwo=2");

        read_shell("nothing of ours", &mut around);
        assert_eq!(around.path.len(), 2);
    }

    #[cfg(unix)]
    #[test]
    fn a_shell_says_all_it_has_around_it() {
        let mut command = Command::new("/bin/sh");
        command
            .args(["-c", &says_all()])
            .env("THEIRS", "one\n\"two\"");
        let said = process::answer(command, Duration::from_secs(10)).unwrap();
        let mut around = Around::default();
        read_shell(&said, &mut around);
        let theirs = ("THEIRS".into(), "one\n\"two\"".into());
        assert!(around.whole.contains(&theirs) && !around.path.is_empty());
    }

    #[test]
    fn versions_are_compared_by_their_numbers() {
        assert!(order("2.1.337") > order("1.0.44"));
        assert!(order("0.172.0") > order("0.99.9"));
        assert!(order("1.10.0") > order("1.9.0-beta.2"));
    }

    #[test]
    fn a_home_is_never_given_to_a_program() {
        let home = home().unwrap();
        assert!(!folder_fits(&home));
        assert!(!folder_fits(home.parent().unwrap()));
        assert!(!folder_fits(Path::new("/")));
        assert!(!folder_fits(&home.join("there is no such folder")));
        let folder = tempfile::tempdir().unwrap();
        assert!(folder_fits(folder.path()));
    }
}
