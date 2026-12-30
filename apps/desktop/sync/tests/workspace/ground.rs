//! The people, their computers and the place in Drive, for the tests against a real workspace.

use ows_client::{
    Address, Api, Client,
    api::{Answer, CallError},
    live::{Live, listen},
};
use ows_sync::{
    disk::Disk,
    drive::Drive,
    files::{Files, Source},
    known::Choice,
    nearby::{Offer, Tickets},
    remote::{Arriving, Entry, GoOn, Id, Remote, Sending, To},
    report::{State, Why},
    run::{Setting, Sync},
    sums::Blocks,
    testing::desk::words,
};
use serde_json::{Value, json};
use std::{
    fs,
    io::{self, Write},
    ops::Range,
    path::PathBuf,
    sync::{
        Arc, Mutex, Weak,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};

/// Drive over a line that is as slow as the test says, which notes where each transfer began.
pub struct Line {
    drive: Drive,
    pub pause: AtomicU64,
    /// Nothing gets through.
    pub cut: AtomicBool,
    pub began: Mutex<Vec<(&'static str, u64)>>,
    /// How many bytes of files Drive sent.
    came: AtomicU64,
}
/// Counts what goes by.
struct Counted<'a>(&'a mut dyn Write, &'a AtomicU64);
impl Write for Counted<'_> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let much = self.0.write(bytes)?;
        self.1.fetch_add(much as u64, Ordering::Relaxed);
        Ok(much)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.0.flush()
    }
}
impl Line {
    pub fn new(api: &Api) -> Arc<Self> {
        Arc::new(Self {
            drive: Drive::new(api.clone()),
            pause: AtomicU64::new(0),
            cut: AtomicBool::new(false),
            began: Mutex::default(),
            came: AtomicU64::new(0),
        })
    }
    pub fn wait(&self) {
        std::thread::sleep(Duration::from_millis(self.pause.load(Ordering::Relaxed)));
    }
    fn reach(&self) -> Answer<()> {
        if self.cut.load(Ordering::Relaxed) {
            Err(CallError::Offline)
        } else {
            Ok(())
        }
    }
    /// How many bytes of files came from Drive since this was asked last.
    pub fn came(&self) -> u64 {
        self.came.swap(0, Ordering::Relaxed)
    }
    /// How many transfers began in this direction.
    pub fn count(&self, way: &str) -> usize {
        let began = self.began.lock().unwrap();
        began.iter().filter(|(one, _)| *one == way).count()
    }
    /// The first byte of the last transfer in this direction.
    pub fn began(&self, way: &str) -> Option<u64> {
        let began = self.began.lock().unwrap();
        began
            .iter()
            .rev()
            .find(|(one, _)| *one == way)
            .map(|(_, from)| *from)
    }
}
impl Remote for Line {
    fn address(&self) -> String {
        self.drive.address()
    }
    fn list(&self) -> Answer<Vec<Entry>> {
        self.reach()?;
        self.drive.list()
    }
    fn one(&self, id: &str) -> Answer<Option<Entry>> {
        self.reach()?;
        self.drive.one(id)
    }
    fn hash(&self, id: &str, revision: i64) -> Answer<Option<String>> {
        self.reach()?;
        self.drive.hash(id, revision)
    }
    fn revision_of(&self, id: &str, sha256: &str) -> Answer<Option<i64>> {
        self.reach()?;
        self.drive.revision_of(id, sha256)
    }
    fn follows(&self, id: &str, revision: i64, seen: i64) -> Answer<bool> {
        self.reach()?;
        self.drive.follows(id, revision, seen)
    }
    fn fetch(
        &self,
        id: &str,
        from: u64,
        begin: &mut dyn FnMut(Arriving) -> bool,
        out: &mut dyn Write,
        go_on: GoOn,
    ) -> Answer<bool> {
        self.reach()?;
        self.began.lock().unwrap().push(("down", from));
        let go_on = &mut |had| {
            self.wait();
            go_on(had)
        };
        let out = &mut Counted(out, &self.came);
        self.drive.fetch(id, from, begin, out, go_on)
    }
    fn part(
        &self,
        id: &str,
        revision: i64,
        range: Range<u64>,
        out: &mut dyn Write,
        go_on: GoOn,
    ) -> Answer<bool> {
        self.reach()?;
        self.began.lock().unwrap().push(("part", range.start));
        let go_on = &mut |had| {
            self.wait();
            go_on(had)
        };
        let out = &mut Counted(out, &self.came);
        self.drive.part(id, revision, range, out, go_on)
    }
    fn blocks(&self, id: &str, revision: i64) -> Answer<Option<Blocks>> {
        self.reach()?;
        self.drive.blocks(id, revision)
    }
    fn nearby_allowed(&self) -> Answer<bool> {
        self.reach()?;
        self.drive.nearby_allowed()
    }
    fn nearby_offer(&self, computer: &str, address: &str) -> Answer<Option<Offer>> {
        self.reach()?;
        self.drive.nearby_offer(computer, address)
    }
    fn nearby_leave(&self, computer: &str, address: &str) {
        self.drive.nearby_leave(computer, address);
    }
    fn nearby_ask(
        &self,
        id: &str,
        revision: i64,
        computer: &str,
        address: &str,
    ) -> Answer<Option<Tickets>> {
        self.reach()?;
        self.drive.nearby_ask(id, revision, computer, address)
    }
    fn send_begin(&self, to: &To, size: u64, sha256: &str) -> Answer<Sending> {
        self.reach()?;
        self.drive.send_begin(to, size, sha256)
    }
    fn send_again(&self, upload: &str) -> Answer<Sending> {
        self.reach()?;
        self.drive.send_again(upload)
    }
    fn send(
        &self,
        sending: &mut Sending,
        from: &mut dyn Source,
        until: u64,
        go_on: GoOn,
    ) -> Answer<bool> {
        self.reach()?;
        self.began.lock().unwrap().push(("up", sending.offset));
        let go_on = &mut |had| {
            self.wait();
            go_on(had)
        };
        self.drive.send(sending, from, until, go_on)
    }
    fn send_same(
        &self,
        sending: &mut Sending,
        from: u64,
        much: u64,
        revision: i64,
    ) -> Answer<bool> {
        self.wait();
        let taken = self.drive.send_same(sending, from, much, revision);
        if taken == Ok(true) {
            self.began.lock().unwrap().push(("same", much));
        }
        taken
    }
    fn send_end(&self, upload: &str) {
        self.drive.send_end(upload);
    }
    fn make_folder(&self, folder: &str, name: &str) -> Answer<Entry> {
        self.reach()?;
        self.drive.make_folder(folder, name)
    }
    fn shift(&self, id: &str, name: Option<&str>, folder: Option<&str>) -> Answer<Entry> {
        self.reach()?;
        self.drive.shift(id, name, folder)
    }
    fn trash(&self, id: &str) -> Answer<()> {
        self.reach()?;
        self.drive.trash(id)
    }
}

pub struct Person {
    pub api: Api,
    pub cookie: String,
    pub user: String,
    pub drive: Drive,
}
impl Person {
    pub fn new(address: &str, cookie: Option<&str>) -> Self {
        let read = |cookie| {
            fs::read_to_string(cookie)
                .expect("a session")
                .trim()
                .to_owned()
        };
        let cookie = cookie.map(read).unwrap_or_default();
        let at = Address::parse(address).expect("an address").unencrypted();
        let api = Api::with_cookie(&Client::default(), at, &cookie, "en-US");
        let session: Value = api.get("/workspace-api/session").expect("a workspace");
        Self {
            user: session["principal"]["user"]["id"]
                .as_str()
                .expect("signed in")
                .to_owned(),
            drive: Drive::new(api.clone()),
            cookie,
            api,
        }
    }
    pub fn call(&self, capability: &str, input: Value) -> Value {
        self.api
            .call_value(capability, &input)
            .unwrap_or_else(|error| panic!("{capability}: {error:?}"))
    }
    /// Sends a file as another program would, with nothing of the engine.
    pub fn send(&self, to: &To, bytes: &[u8]) -> Id {
        use sha2::Digest as _;
        let hash: String = sha2::Sha256::digest(bytes)
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        let mut sending = self
            .drive
            .send_begin(to, bytes.len() as u64, &hash)
            .unwrap();
        let mut from = std::io::Cursor::new(bytes.to_vec());
        while !sending.finished {
            self.drive
                .send(&mut sending, &mut from, bytes.len() as u64, &mut |_| true)
                .unwrap();
        }
        sending.file
    }
    pub fn bytes(&self, id: &str) -> Vec<u8> {
        let mut bytes = vec![];
        self.drive
            .fetch(id, 0, &mut |_| true, &mut bytes, &mut |_| true)
            .unwrap();
        bytes
    }
}

/// The place in Drive that the test works in.
pub struct Ground<'a> {
    pub owner: &'a Person,
    pub address: String,
    pub id: Id,
}
impl<'a> Ground<'a> {
    /// A shared drive of its own for the owner and one more, who may put files into it.
    pub fn make(address: &str, owner: &'a Person, other: &Person) -> (Self, String) {
        static MADE: AtomicU64 = AtomicU64::new(0);
        let now = std::time::SystemTime::UNIX_EPOCH.elapsed().unwrap();
        let number = MADE.fetch_add(1, Ordering::Relaxed);
        let name = format!("Sync {} {number}", now.as_secs());
        let made = owner.call("drive.drive.create", json!({ "name": name }));
        let ground = Self {
            owner,
            address: address.to_owned(),
            id: made["id"].as_str().expect("a shared drive").to_owned(),
        };
        ground.member("add", other, Some("contentManager"));
        (ground, name)
    }
    pub fn member(&self, what: &str, who: &Person, role: Option<&str>) {
        let mut input = json!({ "id": self.id, "userId": who.user });
        if let Some(role) = role {
            input["role"] = role.into();
        }
        self.owner
            .call(&format!("drive.drive.member.{what}"), input);
    }
    pub fn named(&self, name: &str) -> To {
        To::New {
            folder: self.id.clone(),
            name: name.into(),
        }
    }
    pub fn list(&self) -> Vec<Entry> {
        let all = self.owner.drive.list().unwrap();
        let mut inside = vec![self.id.clone()];
        let mut found: Vec<Entry> = vec![];
        while let Some(folder) = inside.pop() {
            for entry in all
                .iter()
                .filter(|entry| entry.parent.as_ref() == Some(&folder))
            {
                inside.push(entry.id.clone());
                found.push(entry.clone());
            }
        }
        found
    }
    pub fn find(&self, name: &str) -> Option<Entry> {
        self.list()
            .into_iter()
            .find(|entry| entry.name == name && !entry.trashed)
    }
}
impl Drop for Ground<'_> {
    fn drop(&mut self) {
        let _ = self.owner.drive.trash(&self.id);
        let gone = ureq::delete(format!("{}/workspace-api/files/{}", self.address, self.id))
            .header("Cookie", &self.owner.cookie)
            .header("Origin", &self.address)
            .call();
        println!("deleted for good: {:?}", gone.map(|answer| answer.status()));
    }
}

/// One person's computer: a folder of the test's own, which is gone when it ends.
pub struct Computer {
    pub place: PathBuf,
    pub line: Arc<Line>,
    pub api: Api,
    pub synced: String,
}
impl Computer {
    pub fn new(name: &str, person: &Person, synced: &str) -> Self {
        let place =
            std::env::temp_dir().join(format!("ows-workspace-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&place);
        fs::create_dir_all(&place).unwrap();
        Self {
            place,
            line: Line::new(&person.api),
            api: person.api.clone(),
            synced: synced.to_owned(),
        }
    }
    pub fn setting(&self) -> Setting {
        Setting {
            files: Arc::new(Disk::with_trash(self.place.join("trash"))),
            remote: self.line.clone(),
            data: self.place.join("data"),
            words: words(),
        }
    }
    /// With the live channel, as the client has it.
    pub fn listen(&self, sync: Sync) -> Running {
        let sync = Arc::new(sync);
        RUNNING.lock().unwrap().push(Arc::downgrade(&sync));
        let heard = Arc::downgrade(&sync);
        let channel = listen(self.api.clone(), move |live| {
            let Some(heard) = heard.upgrade() else {
                return false;
            };
            match live {
                Live::Event(event) => heard.hear(&event),
                Live::Connected { resumed: false } | Live::Reset => heard.changed_there(None),
                _ => {}
            }
            true
        });
        Running {
            sync,
            _channel: channel,
        }
    }
    pub fn begin(&self, folder: &str) -> Running {
        self.merge(folder, false)
    }
    /// `merge` takes a folder that has files in it already.
    pub fn merge(&self, folder: &str, merge: bool) -> Running {
        let at = self.place.join("Open Workspace");
        let sync = self
            .setting()
            .begin(&at, &[folder.to_owned()], &[], Choice::Kept, merge, || {});
        self.listen(sync.unwrap())
    }
    pub fn open(&self) -> Running {
        self.listen(self.setting().open(|| {}).unwrap().unwrap())
    }
    pub fn at(&self, inner: &str) -> PathBuf {
        self.place
            .join("Open Workspace")
            .join(&self.synced)
            .join(inner)
    }
    pub fn read(&self, inner: &str) -> Option<String> {
        fs::read_to_string(self.at(inner)).ok()
    }
    pub fn write(&self, inner: &str, text: &str) {
        fs::write(self.at(inner), text).unwrap();
    }
    pub fn names(&self, inner: &str) -> Vec<String> {
        let names = fs::read_dir(self.at(inner)).into_iter().flatten().flatten();
        let mut names: Vec<_> = names
            .map(|one| one.file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }
}
impl Drop for Computer {
    fn drop(&mut self) {
        // The system forgets the folder that it was told of.
        let _ = Disk::default().give_up(&self.place.join("Open Workspace"));
        let _ = fs::remove_dir_all(&self.place);
    }
}

pub struct Running {
    pub sync: Arc<Sync>,
    _channel: ows_client::live::Channel,
}
impl Running {
    pub fn state(&self) -> State {
        self.sync.shown().status.state
    }
    pub fn whys(&self) -> Vec<Why> {
        let troubles = self.sync.shown().status.troubles;
        troubles.into_iter().map(|trouble| trouble.why).collect()
    }
}

pub fn env(name: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| panic!("{name} is not set"))
}

/// What is shown where something does not come.
pub static RUNNING: Mutex<Vec<Weak<Sync>>> = Mutex::new(vec![]);

/// How long something took from now on, looked at every 10 ms.
#[track_caller]
pub fn time(mut until: impl FnMut() -> bool) -> u128 {
    let start = Instant::now();
    while !until() {
        assert!(start.elapsed() < Duration::from_secs(60), "it never came");
        std::thread::sleep(Duration::from_millis(10));
    }
    start.elapsed().as_millis()
}

#[track_caller]
pub fn wait(what: &str, mut until: impl FnMut() -> bool) {
    let start = Instant::now();
    while !until() {
        if start.elapsed() > Duration::from_secs(60) {
            let running = RUNNING.lock().unwrap();
            let shown = running
                .iter()
                .filter_map(Weak::upgrade)
                .map(|sync| sync.shown());
            panic!("it never came: {what}\n{:#?}", shown.collect::<Vec<_>>());
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    println!("{:>6} ms  {what}", start.elapsed().as_millis());
}
