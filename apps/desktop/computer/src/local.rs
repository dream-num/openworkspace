//! A workspace on this computer (docs/decisions/0154): the project publishes everything it needs in one archive, and the
//! client fetches it, starts it, ends it and takes it away again. It is for the person at this computer alone: it
//! listens nowhere else, and it runs only while the client does.
//!
//! It lies apart from what the client itself keeps, which goes with the client: `program` is replaced by a newer one,
//! and `data` is the person's.

use crate::update::{KEY, is_signed, is_whole};
use ows_client::{Address, CallError, Client, disk::room, named_folder};
use semver::Version;
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File},
    io::{self, BufRead, BufReader, Read, Write},
    net::TcpListener,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    thread,
    time::{Duration, Instant},
};

/// Where the project publishes its releases, followed by `/v<version>/<name>`; several places, apart by a space, are
/// asked in turn. Whoever builds a client of their own names theirs with it, as they do with the key.
pub(crate) const DOWNLOADS: &str = match option_env!("OWS_DOWNLOADS") {
    Some(places) => places,
    None => "https://github.com/dream-num/openworkspace/releases/download",
};
/// `LOCAL_MANIFEST` and `LOCAL_SIGNATURE` of the contract.
const MANIFEST: &str = "local.json";
const SIGNATURE: &str = "local.json.sig";
const PRODUCT: &str = "open-workspace-local";

/// The first port that is tried, and how many. 3010 is left to a workspace that somebody runs by themselves.
const PORT: u16 = 3480;
const PORTS: u16 = 40;
/// Room that has to stay free for what the person makes in it.
const SPARE: u64 = 300 << 20;
/// How long it has to end by itself: it closes its database.
const ENDS: Duration = Duration::from_secs(10);

/// `LocalManifest` of the contract.
#[derive(Deserialize)]
struct Manifest {
    product: String,
    version: Version,
    packages: Vec<Package>,
}
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
struct Package {
    name: String,
    system: String,
    arch: String,
    size: u64,
    unpacked: u64,
    sha256: String,
}

/// The workspace that can be had for this computer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Offer {
    pub version: Version,
    /// What is fetched, in bytes.
    pub size: u64,
    /// What it takes once it is there.
    pub unpacked: u64,
    package: Package,
    /// The place whose description it was.
    place: String,
}

#[cfg(feature = "testing")]
impl Offer {
    /// One that nobody can fetch, for the pictures.
    pub fn pretended(size: u64, unpacked: u64) -> Self {
        let package = Package {
            name: String::new(),
            system: String::new(),
            arch: String::new(),
            size,
            unpacked,
            sha256: String::new(),
        };
        Self {
            version: Version::new(1, 0, 0),
            size,
            unpacked,
            package,
            place: String::new(),
        }
    }
}

#[derive(Debug)]
pub enum Failed {
    /// Where the project publishes it could not be asked, or broke off. What came is kept.
    Call(CallError),
    /// There is none for this version of the client and this computer.
    Missing,
    /// What arrived is not what was signed.
    Altered,
    /// The disk has too little room. `needs` says how much it takes, in bytes.
    Full { needs: u64 },
    /// It could not be put in its place, or did not start.
    Computer(io::Error),
    /// It cannot read what is there: a newer one wrote it, or another one has it open.
    Data,
    /// It started and ended again. The text is its own, for whoever helps.
    Ended(String),
    /// The person wanted no more of it.
    Stopped,
}
impl From<CallError> for Failed {
    fn from(error: CallError) -> Self {
        Self::Call(error)
    }
}
impl From<io::Error> for Failed {
    fn from(error: io::Error) -> Self {
        Self::Computer(error)
    }
}

/// What is known of the one that is here.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub struct Here {
    pub version: Version,
    /// Its address stays the same from start to start as long as nobody else takes the port.
    #[serde(default)]
    port: Option<u16>,
    /// Whether the sample company was asked for and is not in it yet.
    #[serde(default)]
    sample: bool,
    /// Only archives installed by a client that understands the account handoff support --accounts.
    #[serde(default)]
    accounts: bool,
}

/// What it takes of the disk, in bytes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Held {
    pub program: u64,
    pub data: u64,
}

/// Whether this build of the client can have one: it knows whose signature is good.
pub fn offered() -> bool {
    KEY.is_some()
}

/// Its folder on this computer. Tests have one of their own.
#[derive(Clone, Debug)]
pub struct Local {
    root: PathBuf,
}

impl Local {
    pub fn of_this_computer() -> Self {
        let base = if cfg!(target_os = "macos") {
            crate::home().map(|home| home.join("Library/Application Support"))
        } else if cfg!(windows) {
            named_folder("LOCALAPPDATA")
        } else {
            named_folder("XDG_DATA_HOME")
                .or_else(|| crate::home().map(|home| home.join(".local/share")))
        };
        // Not in the client's own folder, which an installer takes away with the client. The installer for Windows
        // knows this name (package/windows.nsi).
        Self::at(
            base.unwrap_or_else(std::env::temp_dir)
                .join("Open Workspace Local"),
        )
    }
    pub fn at(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    /// Its folder, which nobody else at this computer reads.
    fn make_root(&self) -> io::Result<()> {
        let mut folder = fs::DirBuilder::new();
        folder.recursive(true);
        #[cfg(unix)]
        std::os::unix::fs::DirBuilderExt::mode(&mut folder, 0o700);
        folder.create(&self.root)
    }
    fn program(&self) -> PathBuf {
        self.root.join("program")
    }
    fn data(&self) -> PathBuf {
        self.root.join("data")
    }
    fn team_marker(&self) -> PathBuf {
        self.data().join("team").join("team-access.json")
    }
    /// A shared host can outlive the window, including while this workspace is signed out.
    pub fn sharing(&self) -> bool {
        self.team_marker().is_file()
    }
    fn in_use(&self) -> bool {
        self.sharing() || self.data().join("local-host.json").is_file()
    }
    fn about(&self) -> PathBuf {
        self.root.join("local.json")
    }
    fn part(&self) -> PathBuf {
        self.root.join("download.part")
    }

    /// The one that is here and can be started.
    pub fn here(&self) -> Option<Here> {
        let about = fs::read_to_string(self.about()).ok()?;
        let here = serde_json::from_str(&about).ok()?;
        self.program().join("start.mjs").is_file().then_some(here)
    }
    /// Whether the person's own work of an earlier one is still here.
    pub fn has_data(&self) -> bool {
        fs::read_dir(self.data()).is_ok_and(|mut inside| inside.next().is_some())
    }
    fn note(&self, here: &Here) -> io::Result<()> {
        let text = serde_json::to_string(here).expect("plain data");
        crate::write_own(&self.about(), &text)
    }

    /// What it takes of the disk. It looks at every file, so it is asked off the main thread.
    pub fn held(&self) -> Held {
        Held {
            program: weight(&self.program()) + weight(&self.part()),
            data: weight(&self.data()),
        }
    }

    /// Takes it off this computer: the program, and with `data` everything the person made in it. It must not run.
    pub fn remove(&self, data: bool) -> io::Result<()> {
        if self.in_use() {
            return Err(io::ErrorKind::ResourceBusy.into());
        }
        if data {
            return gone(fs::remove_dir_all(&self.root));
        }
        gone(fs::remove_file(self.about()))?;
        gone(fs::remove_file(self.part()))?;
        gone(fs::remove_dir_all(self.program()))
    }

    /// What can be had for this version of the client. Nothing of it is fetched yet.
    pub fn offer(&self, client: &Client) -> Result<Offer, Failed> {
        self.offer_of(client, DOWNLOADS, KEY.ok_or(Failed::Missing)?)
    }
    fn offer_of(&self, client: &Client, places: &str, key: &str) -> Result<Offer, Failed> {
        let mut last = Failed::Missing;
        for place in places.split_whitespace() {
            let place = format!("{place}/v{}", ows_client::VERSION);
            let read = |name: &str| client.published(&format!("{place}/{name}"));
            let read = read(MANIFEST).and_then(|text| Ok((text, read(SIGNATURE)?)));
            match read {
                Ok((Some(manifest), Some(signature))) => {
                    if !is_signed(&manifest, &signature, key) {
                        return Err(Failed::Altered);
                    }
                    return fitting(&manifest, place);
                }
                Ok(_) => {}
                Err(error) => last = error.into(),
            }
        }
        Err(last)
    }

    /// Fetches it, going on where an earlier try was left. `progress` hears how much is there and answers whether to go
    /// on.
    pub fn fetch(
        &self,
        client: &Client,
        offer: &Offer,
        mut progress: impl FnMut(u64) -> bool,
    ) -> Result<(), Failed> {
        self.make_root()?;
        let (package, part) = (&offer.package, self.part());
        let had = part
            .metadata()
            .map_or(0, |about| about.len().min(offer.size));
        let needs = offer.size - had + offer.unpacked + SPARE;
        if room(&self.root).is_some_and(|(_, free)| free < needs) {
            return Err(Failed::Full { needs });
        }
        let at = format!("{}/{}", offer.place, package.name);
        let (mut tries, mut most) = (0, had);
        loop {
            let before = most;
            let fetched = client.fetch_on(&at, &part, package.size, |had| {
                most = most.max(had);
                progress(had)
            });
            match fetched {
                Ok(true) => break,
                Ok(false) => return Err(Failed::Stopped),
                // The way may only have broken for a moment.
                Err(CallError::Offline) if tries < 4 => {
                    tries = if most > before { 1 } else { tries + 1 };
                    thread::sleep(Duration::from_secs(1 << tries));
                }
                Err(error) => return Err(error.into()),
            }
        }
        if !is_whole(&part, package.size, &package.sha256) {
            fs::remove_file(&part)?;
            return Err(Failed::Altered);
        }
        Ok(())
    }

    /// Puts what was fetched in its place. The person's work stays. `progress` hears how much of `offer.size` is done.
    pub fn install(
        &self,
        offer: &Offer,
        sample: bool,
        progress: impl FnMut(u64) -> bool,
    ) -> Result<(), Failed> {
        let new = self.root.join("program.new");
        if self.in_use() {
            return Err(Failed::Data);
        }
        gone(fs::remove_dir_all(&new))?;
        fs::create_dir_all(&new)?;
        if let Err(error) = unpack(&self.part(), &new, progress) {
            let _ = fs::remove_dir_all(&new);
            return Err(error);
        }
        // A person who began before keeps what they have, and gets no sample into it.
        let sample = match self.here() {
            Some(here) => here.sample,
            None => sample && !self.has_data(),
        };
        let port = self.here().and_then(|here| here.port);
        gone(fs::remove_dir_all(self.program()))?;
        fs::rename(&new, self.program())?;
        fs::remove_file(self.part())?;
        self.note(&Here {
            version: offer.version.clone(),
            port,
            sample,
            accounts: !sample,
        })?;
        Ok(())
    }

    /// Starts it and waits until it answers. `said` hears that the sample company is being made, which takes a while,
    /// and answers whether to go on.
    pub fn start(
        &self,
        language: &str,
        zone: &str,
        mut said: impl FnMut(Step) -> bool,
    ) -> Result<Running, Failed> {
        let mut here = self.here().ok_or(Failed::Missing)?;
        fs::create_dir_all(self.data())?;
        // Ask the launcher to rejoin a background host before looking for another free port.
        let shared = here.port.filter(|_| here.accounts && self.sharing());
        for port in shared
            .into_iter()
            .chain(ports(here.port).filter(|port| Some(*port) != shared))
        {
            match self.start_at(port, &here, language, zone, &mut said) {
                Err(Failed::Computer(error)) if error.kind() == io::ErrorKind::AddrInUse => {}
                Ok(running) => {
                    if here.port != Some(port) || here.sample {
                        (here.port, here.sample) = (Some(port), false);
                        self.note(&here)?;
                    }
                    return Ok(running);
                }
                Err(error) => return Err(error),
            }
        }
        Err(Failed::Computer(io::ErrorKind::AddrInUse.into()))
    }

    fn start_at(
        &self,
        port: u16,
        here: &Here,
        language: &str,
        zone: &str,
        said: &mut impl FnMut(Step) -> bool,
    ) -> Result<Running, Failed> {
        let node = if cfg!(windows) { "node.exe" } else { "node" };
        let mut command = Command::new(self.program().join("runtime").join(node));
        command
            .arg(self.program().join("start.mjs"))
            .arg("--data")
            .arg(self.data())
            .args(["--port", &port.to_string()])
            .args(["--language", language, "--time-zone", zone])
            .args(here.sample.then_some("--sample"))
            .args(here.accounts.then_some("--accounts"))
            .current_dir(self.program())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        // What somebody set for a workspace or a Node.js of their own is not meant for this one.
        for (name, _) in std::env::vars_os() {
            let name = name.to_string_lossy();
            if name.starts_with("WORKSPACE_") || name.starts_with("NODE_") {
                command.env_remove(&*name);
            }
        }
        #[cfg(windows)]
        std::os::windows::process::CommandExt::creation_flags(
            &mut command,
            windows_sys::Win32::System::Threading::CREATE_NO_WINDOW,
        );
        let mut child = command.spawn()?;
        let says = BufReader::new(child.stdout.take().expect("it was asked for"));
        let mut running = Running {
            child,
            team_marker: self.team_marker(),
            address: None,
            access: Access::Personal,
        };
        for line in says.lines() {
            let line = line?;
            // Something the program says beside is no sign.
            let Ok(sign) = serde_json::from_str::<Sign>(&line) else {
                continue;
            };
            match sign {
                Sign {
                    ready: Some(ready), ..
                } => {
                    let address = Address::parse(&ready.address)
                        .ok()
                        .filter(Address::is_this_computer);
                    let address = address.ok_or(Failed::Altered)?;
                    if address.to_string() != format!("http://127.0.0.1:{port}") {
                        return Err(Failed::Altered);
                    }
                    running.access = ready.access()?;
                    running.address = Some(address);
                    return Ok(running);
                }
                Sign {
                    failed: Some(why),
                    detail,
                    ..
                } => {
                    return Err(match why.as_str() {
                        "port" => io::Error::from(io::ErrorKind::AddrInUse).into(),
                        "data" => Failed::Data,
                        _ => Failed::Ended(detail.unwrap_or_default()),
                    });
                }
                Sign {
                    step: Some(step), ..
                } => {
                    let step = if step == "sample" {
                        Step::Sample
                    } else {
                        Step::Starting
                    };
                    if !said(step) {
                        return Err(Failed::Stopped);
                    }
                }
                _ => {}
            }
        }
        Err(Failed::Ended(String::new()))
    }
}

/// `LocalSign` of the contract.
#[derive(Deserialize)]
struct Sign {
    step: Option<String>,
    ready: Option<Ready>,
    failed: Option<String>,
    detail: Option<String>,
}
#[derive(Deserialize)]
struct Ready {
    address: String,
    #[serde(default)]
    accounts: bool,
    setup: Option<String>,
}

impl Ready {
    fn access(self) -> Result<Access, Failed> {
        match (self.accounts, self.setup) {
            (false, None) => Ok(Access::Personal),
            (true, None) => Ok(Access::SignIn),
            (true, Some(token))
                if (20..=100).contains(&token.len())
                    && token
                        .bytes()
                        .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_')) =>
            {
                Ok(Access::Setup(token))
            }
            _ => Err(Failed::Altered),
        }
    }
}

/// Private startup information. The setup link must never reach a log or a saved workspace.
#[derive(Clone, Default)]
pub enum Access {
    #[default]
    Personal,
    SignIn,
    Setup(String),
}

impl std::fmt::Debug for Access {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Personal => "Personal",
            Self::SignIn => "SignIn",
            Self::Setup(_) => "Setup",
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Starting,
    Sample,
}

/// The launcher owns the accounts host's lifetime after the administrator opts into team access.
#[derive(Debug)]
pub struct Running {
    child: Child,
    team_marker: PathBuf,
    address: Option<Address>,
    pub access: Access,
}

impl Running {
    pub fn address(&self) -> &Address {
        self.address.as_ref().expect("it is given once it is known")
    }
    /// Whether it ended by itself.
    pub fn has_ended(&mut self) -> bool {
        !matches!(self.child.try_wait(), Ok(None))
    }
}

impl Drop for Running {
    /// It may take a while, so this is done off the main thread.
    fn drop(&mut self) {
        drop(self.child.stdin.take());
        if !matches!(self.access, Access::Personal) && self.team_marker.is_file() {
            // The launcher either keeps serving the team or detaches from an existing host.
            return;
        }
        let until = Instant::now() + ENDS;
        while Instant::now() < until {
            if self.has_ended() {
                return;
            }
            thread::sleep(Duration::from_millis(50));
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn fitting(manifest: &str, place: String) -> Result<Offer, Failed> {
    let manifest: Manifest = serde_json::from_str(manifest).map_err(|_| Failed::Altered)?;
    if manifest.product != PRODUCT || manifest.version.to_string() != ows_client::VERSION {
        return Err(Failed::Altered);
    }
    let fits = |package: &Package| {
        package.system == ows_client::SYSTEM && package.arch == std::env::consts::ARCH
    };
    let package = manifest
        .packages
        .into_iter()
        .find(fits)
        .ok_or(Failed::Missing)?;
    if package.name.contains(['/', '\\']) || package.name.starts_with('.') {
        return Err(Failed::Altered);
    }
    Ok(Offer {
        version: manifest.version,
        size: package.size,
        unpacked: package.unpacked,
        package,
        place,
    })
}

/// The ports to try: the one it had, and then those nobody listens at.
fn ports(had: Option<u16>) -> impl Iterator<Item = u16> {
    let free = |port: &u16| TcpListener::bind(("127.0.0.1", *port)).is_ok();
    let others = (PORT..PORT + PORTS).filter(move |port| Some(*port) != had);
    had.into_iter().chain(others).filter(free)
}

/// Unpacks an archive with the program each of the systems brings for it, which gets the archive from here: so it can be
/// said how far it is.
fn unpack(archive: &Path, to: &Path, mut progress: impl FnMut(u64) -> bool) -> Result<(), Failed> {
    let program = if cfg!(windows) {
        let system = named_folder("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
        system.join(r"System32\tar.exe")
    } else {
        "tar".into()
    };
    let mut command = Command::new(program);
    // Windows tar can lose non-ASCII characters in a -C argument. Let the OS set the working directory.
    command
        .current_dir(to)
        .args(["-xzf", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(
        &mut command,
        windows_sys::Win32::System::Threading::CREATE_NO_WINDOW,
    );
    let mut child = command.spawn()?;
    let mut into = child.stdin.take().expect("it was asked for");
    let (mut from, mut part, mut done) = (File::open(archive)?, vec![0; 256 * 1024], 0);
    let fed = loop {
        if !progress(done) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(Failed::Stopped);
        }
        match from.read(&mut part) {
            Ok(0) => break Ok(()),
            Ok(read) => {
                if let Err(error) = into.write_all(&part[..read]) {
                    break Err(error);
                }
                done += read as u64;
            }
            Err(error) => break Err(error),
        }
    };
    drop(into);
    let ended = child.wait_with_output()?;
    if ended.status.success() {
        fed?;
        return Ok(());
    }
    let said = String::from_utf8_lossy(&ended.stderr);
    let said = said.lines().next().unwrap_or_default();
    Err(Failed::Computer(io::Error::other(format!("tar: {said}"))))
}

/// What was not there is gone as well.
fn gone(removed: io::Result<()>) -> io::Result<()> {
    match removed {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        removed => removed,
    }
}

fn weight(at: &Path) -> u64 {
    let Ok(about) = at.symlink_metadata() else {
        return 0;
    };
    if !about.is_dir() {
        return about.len();
    }
    let inside = fs::read_dir(at).into_iter().flatten().flatten();
    inside.map(|one| weight(&one.path())).sum()
}

#[cfg(test)]
#[path = "local_test.rs"]
mod tests;
