//! Files from computers nearby: colleagues in one office have the same files, and the way between two of their
//! computers is faster than the one to Drive. Off until the person turns it on, and until then nothing here listens,
//! connects or looks for a network.
//!
//! Drive is the judge. Whoever wants a file asks it for a ticket, which it gives for one version of one file, for a
//! minute, to somebody who may download it at that moment, and only for computers of people who may read it. The
//! ticket is sealed with a secret that Drive and the giving computer share, so the giver knows whom to believe without
//! asking anybody, and the key of the exchange follows from it: what is not from the one side or the other cannot be
//! opened. On the network stand neither names nor ids. `modules/drive/contracts/transfer.ts` has it byte by byte.
//!
//! Nothing that comes is believed: every block is compared with Drive's own hash before it is kept (`carry.rs`). A
//! computer that is slow, silent or wrong is left alone for a while, and Drive goes on from the block it stood at.

use crate::{
    engine::Engine,
    files::{Files, Seen},
    known::Kind,
    pace::Way,
    remote::{Entry, Remote},
    sums::Blocks,
    tree::{on_disk, within},
};
use base64::{Engine as _, prelude::BASE64_URL_SAFE_NO_PAD as BASE64};
use ows_client::CallError;
use ring::{
    aead::{AES_256_GCM, Aad, LessSafeKey, Nonce, UnboundKey},
    hmac,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    io::{self, Read, Seek, SeekFrom, Write},
    net::{Ipv4Addr, SocketAddr, SocketAddrV4, TcpListener, TcpStream, UdpSocket},
    ops::Range,
    path::PathBuf,
    sync::{
        Arc, Condvar, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering},
    },
    thread,
    time::{Duration, Instant, SystemTime},
};

/// The protocol's name, which is part of every key, and what a connection begins with.
const NEARBY: &str = "ows-nearby-1";
const HELLO: &[u8; 4] = b"OWN1";

/// A smaller file is here as soon as Drive was asked for it.
pub const LEAST: u64 = 1024 * 1024;
/// So much is asked for at once: a block, or a whole file that is too small to have several.
const MOST_ASKED: u64 = 8 * 1024 * 1024;
const FRAME: usize = 256 * 1024;
/// What is read and looked at together before it is given.
const AT_A_TIME: u64 = 1024 * 1024;
/// A ticket holds for a minute, and is not begun with towards its end.
const TICKET: Duration = Duration::from_secs(60);
const FRESH: Duration = Duration::from_secs(45);

/// So many are given to at once. Others are turned away, and take the file from Drive.
const AT_ONCE: usize = 8;
/// So many may be about to say what they want, and so many of them from one address: whoever only connects takes no
/// place from those who have a ticket, and few from the others who are about to show theirs.
const WAITING: usize = 32;
const WAITING_OF_ONE: usize = 4;
/// How long the giver waits for somebody to say what they want, and for a range to be taken.
const SAY_IT: Duration = Duration::from_secs(3);
const TAKE_IT: Duration = Duration::from_secs(30);
/// How long the asker waits for a connection and for the first bytes, and how many have to follow in a second. Slower
/// is no gain, and Drive takes over.
const CONNECT: Duration = Duration::from_millis(400);
const FIRST: Duration = Duration::from_millis(1_500);
const LEAST_PACE: f64 = 1_000_000.0;

/// How long a computer that was no good is left alone, and one that had no room for one more.
const AVOIDED: Duration = Duration::from_secs(10 * 60);
const FULL: Duration = Duration::from_secs(5);
/// Where nobody is near, this much time goes by until it is asked again.
const NOBODY: Duration = Duration::from_secs(60);
/// How often this computer looks whether it is in another network, and asks again where it was refused.
const LOOK: Duration = Duration::from_secs(30);
const REFUSED: Duration = Duration::from_secs(10 * 60);
const MOST_AGAIN: Duration = Duration::from_secs(60 * 60);

/// What Drive says to a computer that gives. It has no `Debug`, so that no log can hold the secret.
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Offer {
    pub secret: String,
    /// Drive's time in milliseconds since 1970, by which tickets run out.
    pub now: i64,
    /// When to say it again, in milliseconds.
    pub again_after: u64,
}
/// What Drive says to one that asks.
#[derive(Clone, Deserialize)]
pub struct Tickets {
    pub size: u64,
    pub sha256: String,
    pub computers: Vec<Ticket>,
}
#[derive(Clone, Deserialize)]
pub struct Ticket {
    pub address: String,
    pub ticket: String,
    pub key: String,
}

/// A file this computer can give: its bytes are the ones both sides agreed on.
pub struct Given {
    pub path: PathBuf,
    pub seen: Seen,
    pub sha256: String,
}
pub type Find = Arc<dyn Fn(&str) -> Option<Given> + Send + Sync>;
pub type Tell = Arc<dyn Fn() + Send + Sync>;

impl Engine {
    /// The file of an entry of Drive, where it is here as both sides agreed.
    pub fn gives(&self, id: &str) -> Option<Given> {
        let agreed = self.known.entries().get(id)?;
        // What no computer may keep, as a protected file, goes to none from here either. Drive gives no ticket for it.
        let stays = |entry: &Entry| entry.kept_there.is_some() || entry.trashed;
        if agreed.sort != Kind::File
            || agreed.form.is_stand_in()
            || self.all.get(id).is_some_and(stays)
        {
            return None;
        }
        let path = within(&self.folder_here(&agreed.parent)?, &agreed.here);
        let path = on_disk(&self.root, &path);
        let seen = self.files.look(&path).ok()?;
        // Nothing about it changed since both sides agreed. What somebody wrote in it a moment ago is theirs alone.
        (agreed.seen == seen).then(|| Given {
            path,
            seen,
            sha256: agreed.sha256.clone(),
        })
    }
}

/// How it stands with files from computers nearby.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum State {
    /// Nobody turned it on, or nothing moves at the moment, as during a pause. Nothing is said.
    #[default]
    Off,
    On,
    /// The organization does not want it, or its workspace is older than this. The switch is not shown. It is known as
    /// soon as Drive answered for the first time, whether or not the person turned it on.
    NotAllowed,
    /// This computer is in no network of its own. A line under the switch says so; it goes on by itself in the next one.
    NoNetwork,
}
/// What the interface shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Shown {
    /// The person turned it on. This is what the switch shows.
    pub wanted: bool,
    pub state: State,
    /// Bytes that came from computers nearby, and that went to them, since the start. For the details, and only where
    /// one of them is not zero.
    pub came: u64,
    pub gave: u64,
}
/// What is kept of the person's wish, and the name this computer made up for itself.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Wish {
    pub on: bool,
    pub computer: String,
}
impl Wish {
    pub fn new(on: bool) -> Self {
        let mut name = [0; 16];
        let made = getrandom::fill(&mut name).is_ok();
        Self {
            on: on && made,
            computer: BASE64.encode(name),
        }
    }
}

/// The way to computers nearby, and from them. Cheap to clone.
#[derive(Clone)]
pub struct Nearby(Arc<Inner>);

struct Inner {
    files: Arc<dyn Files>,
    remote: Arc<dyn Remote>,
    pace: Arc<Way>,
    halted: Arc<AtomicBool>,
    find: Mutex<Option<Find>>,
    tell: Mutex<Option<Tell>>,
    /// Another address than the network's: the tests have one computer only.
    place: Option<Ipv4Addr>,
    wants: Mutex<Wants>,
    changed: Condvar,
    /// Computers that are left alone, and until when.
    avoided: Mutex<HashMap<SocketAddrV4, Instant>>,
    /// When Drive was asked last whether the organization wants it, and what it said.
    asked: Mutex<Option<(Instant, Option<bool>)>>,
    /// Until when nobody is asked for a ticket, since nobody is near.
    nobody: Mutex<Option<Instant>>,
    came: AtomicU64,
    gave: AtomicU64,
}
#[derive(Default)]
struct Wants {
    wish: Wish,
    /// Files are kept the same at the moment: not while it is paused or signed out.
    may: bool,
    state: State,
    /// Where this computer is, while it is on.
    at: Option<Ipv4Addr>,
    /// A thread keeps it.
    is_kept: bool,
}
impl Wants {
    fn on(&self) -> bool {
        self.wish.on && self.may
    }
}

fn lock<T>(shared: &Mutex<T>) -> MutexGuard<'_, T> {
    shared.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Nearby {
    pub fn new(
        files: Arc<dyn Files>,
        remote: Arc<dyn Remote>,
        pace: Arc<Way>,
        halted: Arc<AtomicBool>,
    ) -> Self {
        Self::at(None, files, remote, pace, halted)
    }
    /// With an address of its own choice, as the tests have it.
    pub fn at(
        place: Option<Ipv4Addr>,
        files: Arc<dyn Files>,
        remote: Arc<dyn Remote>,
        pace: Arc<Way>,
        halted: Arc<AtomicBool>,
    ) -> Self {
        Self(Arc::new(Inner {
            files,
            remote,
            pace,
            halted,
            find: Mutex::default(),
            tell: Mutex::default(),
            place,
            wants: Mutex::default(),
            changed: Condvar::new(),
            avoided: Mutex::default(),
            asked: Mutex::default(),
            nobody: Mutex::default(),
            came: AtomicU64::new(0),
            gave: AtomicU64::new(0),
        }))
    }
    /// Who knows which file belongs to an entry of Drive. Without it nothing is given.
    pub fn finds(&self, find: Find) {
        *lock(&self.0.find) = Some(find);
    }
    /// Who hears that something else is `shown` by now.
    pub fn tells(&self, tell: Tell) {
        *lock(&self.0.tell) = Some(tell);
    }
    /// The person's wish.
    pub fn want(&self, wish: Wish) {
        self.change(|wants| wants.wish = wish);
    }
    /// Whether files are kept the same at the moment.
    pub fn may(&self, may: bool) {
        self.change(|wants| wants.may = may);
        if may && !lock(&self.0.wants).on() {
            self.see_whether_it_is_allowed();
        }
    }
    /// So that nobody is offered a switch that does nothing. Nothing is turned on by it, and nobody waits for it. Where
    /// it is on, the offers themselves are the question.
    fn see_whether_it_is_allowed(&self) {
        let mut asked = lock(&self.0.asked);
        let rests = |(at, said): (Instant, Option<bool>)| {
            at.elapsed() < if said.is_some() { REFUSED } else { LOOK }
        };
        if asked.is_some_and(rests) {
            return;
        }
        let before = asked.and_then(|(_, said)| said);
        *asked = Some((Instant::now(), before));
        let inner = self.0.clone();
        let thread = thread::Builder::new().name("nearby asks".into());
        let _ = thread.spawn(move || {
            let said = inner.remote.nearby_allowed().ok();
            *lock(&inner.asked) = Some((Instant::now(), said.or(before)));
            if said.is_some() && said != before {
                inner.tells();
            }
        });
    }
    fn change(&self, change: impl FnOnce(&mut Wants)) {
        let mut wants = lock(&self.0.wants);
        let before = wants.on();
        change(&mut wants);
        if wants.on() == before {
            return;
        }
        self.0.changed.notify_all();
        if wants.on() && !wants.is_kept {
            let inner = self.0.clone();
            let thread = thread::Builder::new().name("nearby".into());
            wants.is_kept = thread.spawn(move || inner.keep()).is_ok();
        }
    }
    pub fn shown(&self) -> Shown {
        let refused = matches!(*lock(&self.0.asked), Some((_, Some(false))));
        let wants = lock(&self.0.wants);
        Shown {
            wanted: wants.wish.on,
            state: match wants.on() {
                true => wants.state,
                false if refused => State::NotAllowed,
                false => State::Off,
            },
            came: self.0.came.load(Ordering::Relaxed),
            gave: self.0.gave.load(Ordering::Relaxed),
        }
    }

    /// Asks Drive who has this version of a file nearby. None where nobody does, or it is not turned on.
    pub fn ask(&self, id: &str, revision: i64, size: u64) -> Option<Asking> {
        let is_quiet = lock(&self.0.nobody).is_some_and(|until| until > Instant::now());
        if size < LEAST || is_quiet {
            return None;
        }
        let mut asking = Asking {
            nearby: self.0.clone(),
            id: id.to_owned(),
            revision,
            size,
            sha256: String::new(),
            got: Instant::now(),
            tickets: vec![],
            pipe: None,
            without: HashSet::new(),
        };
        asking.renew()?;
        Some(asking)
    }
}

/// The address this computer has in a network of its own. Asking for the way to an address says it, and sends nothing.
/// The address is one for examples (RFC 5737), which nobody has.
fn own_address() -> Option<Ipv4Addr> {
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    socket.connect((Ipv4Addr::new(192, 0, 2, 1), 9)).ok()?;
    match socket.local_addr().ok()? {
        SocketAddr::V4(address) if address.ip().is_private() => Some(*address.ip()),
        _ => None,
    }
}

impl Inner {
    fn is_on(&self) -> bool {
        !self.halted.load(Ordering::Relaxed) && lock(&self.wants).on()
    }
    fn says(&self, state: State, at: Option<Ipv4Addr>) {
        let mut wants = lock(&self.wants);
        let before = std::mem::replace(&mut wants.state, state);
        wants.at = at;
        drop(wants);
        if before != state {
            self.tells();
        }
    }
    fn tells(&self) {
        let tell = lock(&self.tell).clone();
        if let Some(tell) = tell {
            tell();
        }
    }
    fn avoid(&self, address: SocketAddrV4, time: Duration) {
        let mut avoided = lock(&self.avoided);
        avoided.retain(|_, until| *until > Instant::now());
        avoided.insert(address, Instant::now() + time);
    }

    /// Listens for as long as it is on, and tells Drive where.
    fn keep(self: Arc<Self>) {
        let mut open: Option<Open> = None;
        let mut rests: Option<Instant> = None;
        loop {
            if !lock(&self.wants).on() {
                self.close(open.take());
                let mut wants = lock(&self.wants);
                (wants.state, wants.at) = (State::Off, None);
                if !wants.on() {
                    wants.is_kept = false;
                    return;
                }
            }
            let me = self.place.or_else(own_address);
            if open.as_ref().map(|open| *open.address.ip()) != me {
                self.close(open.take());
            }
            if rests.is_none_or(|until| until <= Instant::now()) {
                if open.is_none() {
                    open = me.and_then(|me| Open::new(&self, me).ok());
                }
                rests = None;
                match &mut open {
                    None => self.says(State::NoNetwork, None),
                    Some(open) if open.is_due() => {
                        let said = open.offer(&self);
                        if said.is_some() {
                            *lock(&self.asked) = Some((Instant::now(), said));
                        }
                        match said {
                            Some(true) => self.says(State::On, me),
                            // It says so in a moment. What was true before is true for now.
                            None => {}
                            Some(false) => {
                                self.says(State::NotAllowed, None);
                                rests = Some(Instant::now() + REFUSED);
                            }
                        }
                    }
                    Some(_) => {}
                }
                if rests.is_some() {
                    self.close(open.take());
                }
            }
            let wants = lock(&self.wants);
            if wants.on() {
                let _ = self.changed.wait_timeout(wants, LOOK);
            }
        }
    }
    fn close(&self, open: Option<Open>) {
        let Some(open) = open else { return };
        open.gives.over.store(true, Ordering::Relaxed);
        if open.said.is_some() {
            let computer = lock(&self.wants).wish.computer.clone();
            let address = open.address.to_string();
            self.remote.nearby_leave(&computer, &address);
        }
    }
}

// This computer gives.

/// This computer at one address, for as long as it listens there.
struct Open {
    address: SocketAddrV4,
    gives: Arc<Gives>,
    /// When Drive was told last, and when it is to be told again. A computer that slept counts by the clock.
    said: Option<(SystemTime, Duration)>,
    tried: Option<Instant>,
}
impl Open {
    fn new(inner: &Arc<Inner>, me: Ipv4Addr) -> io::Result<Self> {
        let listener = TcpListener::bind((me, 0))?;
        listener.set_nonblocking(true)?;
        let port = listener.local_addr()?.port();
        let gives = Arc::new(Gives {
            nearby: inner.clone(),
            me,
            over: AtomicBool::new(false),
            secrets: Mutex::default(),
            used: Mutex::default(),
            at_once: AtomicUsize::new(0),
            waiting: Arc::default(),
        });
        let giving = gives.clone();
        let thread = thread::Builder::new().name("nearby gives".into());
        thread.spawn(move || giving.listen(&listener))?;
        Ok(Self {
            address: SocketAddrV4::new(me, port),
            gives,
            said: None,
            tried: None,
        })
    }
    fn is_due(&self) -> bool {
        match (self.said, self.tried) {
            (Some((at, again)), _) if at.elapsed().is_ok_and(|since| since < again) => false,
            (_, Some(tried)) => tried.elapsed() >= LOOK,
            _ => true,
        }
    }
    /// Tells Drive. None where it did not answer, and false where it does not want it.
    fn offer(&mut self, inner: &Inner) -> Option<bool> {
        self.tried = Some(Instant::now());
        let computer = lock(&inner.wants).wish.computer.clone();
        let offer = match inner
            .remote
            .nearby_offer(&computer, &self.address.to_string())
        {
            Ok(Some(offer)) => offer,
            Ok(None) => return Some(false),
            Err(CallError::Refused(refused)) if !refused.retryable && refused.status < 500 => {
                return Some(false);
            }
            Err(_) => return None,
        };
        let secret = Secret {
            key: BASE64.decode(&offer.secret).ok()?,
            now: offer.now,
            at: (Instant::now(), SystemTime::now()),
        };
        let mut secrets = lock(&self.gives.secrets);
        // Tickets that were made with the last one still hold.
        secrets.insert(0, secret);
        secrets.truncate(2);
        let again = Duration::from_millis(offer.again_after).clamp(LOOK, MOST_AGAIN);
        self.said = Some((SystemTime::now(), again));
        Some(true)
    }
}

struct Secret {
    key: Vec<u8>,
    /// Drive's time when it came, and this computer's.
    now: i64,
    at: (Instant, SystemTime),
}
impl Secret {
    /// Drive's time now. Neither a computer that slept nor a clock that was set back makes it earlier than it is.
    fn time(&self) -> i64 {
        let by_clock = self.at.1.elapsed().unwrap_or_default();
        self.now + self.at.0.elapsed().max(by_clock).as_millis() as i64
    }
}

struct Gives {
    nearby: Arc<Inner>,
    me: Ipv4Addr,
    over: AtomicBool,
    secrets: Mutex<Vec<Secret>>,
    /// The tickets that somebody came with, until they have run out in any case.
    used: Mutex<HashMap<[u8; 12], Instant>>,
    at_once: AtomicUsize,
    waiting: Arc<Waiting>,
}

/// A ticket as the computer reads it that it is for.
#[derive(Debug, PartialEq, Eq)]
struct Opened {
    nonce: [u8; 12],
    key: [u8; 32],
    expires: i64,
    size: u64,
    sha256: String,
    file: String,
}

impl Gives {
    fn is_over(&self) -> bool {
        self.over.load(Ordering::Relaxed) || !self.nearby.is_on()
    }

    fn listen(self: Arc<Self>, listener: &TcpListener) {
        // Where one came, more follow soon. Otherwise it wakes up five times a second.
        let mut lively = Instant::now();
        while !self.over.load(Ordering::Relaxed) {
            let Ok((stream, from)) = listener.accept() else {
                let is_lively = lively > Instant::now();
                thread::sleep(Duration::from_millis(if is_lively { 5 } else { 200 }));
                continue;
            };
            lively = Instant::now() + Duration::from_secs(2);
            let SocketAddr::V4(from) = from else { continue };
            let is_near = from.ip().is_private() || self.me.is_loopback();
            if !is_near || self.is_over() || self.at_once.load(Ordering::Relaxed) >= AT_ONCE {
                continue;
            }
            let Some(waits) = Waits::new(&self.waiting, *from.ip()) else {
                continue;
            };
            let gives = self.clone();
            let thread = thread::Builder::new().name("nearby gives one".into());
            let _ = thread.spawn(move || {
                gives.give(stream, waits);
                gives.nearby.tells();
            });
        }
    }

    /// Everything that somebody gets here. It ends without a word where something is not as it has to be.
    fn give(self: &Arc<Self>, stream: TcpStream, waits: Waits) -> Option<()> {
        // Some systems hand on that the listener does not wait.
        stream.set_nonblocking(false).ok()?;
        let _ = stream.set_nodelay(true);
        let until = Instant::now() + SAY_IT;
        let mut stream = stream;
        let mut head = [0; 6];
        read(&mut stream, &mut head, until).ok()?;
        let length = u16::from_be_bytes([head[4], head[5]]) as usize;
        if &head[..4] != HELLO || length > 1024 {
            return None;
        }
        let mut ticket = vec![0; length];
        read(&mut stream, &mut ticket, until).ok()?;
        let (ticket, left) = self.open(&ticket)?;
        let ends = Instant::now() + left;
        let mut pipe = Pipe::new(stream, &ticket.key, "ask", "give");
        // Only whoever has the key of the ticket uses it up: one who heard it go by does not.
        let mut asked = pipe.hear(until).ok()?;
        self.uses(ticket.nonce)?;
        let _taken = Taken::new(self)?;
        drop(waits);
        let given = lock(&self.nearby.find).clone();
        let given = given
            .and_then(|find| find(&ticket.file))
            .filter(|given| given.sha256 == ticket.sha256 && given.seen.size == ticket.size);
        let mut whole = 0;
        loop {
            let (start, end) = asked.split_at_checked(8)?;
            let start = u64::from_be_bytes(start.try_into().ok()?);
            let end = u64::from_be_bytes(end.try_into().ok()?);
            let much = end.checked_sub(start)?;
            whole += much;
            // Nobody needs a file more than twice.
            let fits = end <= ticket.size && much > 0 && much <= MOST_ASKED;
            if !fits || whole > 2 * ticket.size.max(MOST_ASKED) || Instant::now() >= ends {
                return None;
            }
            let until = Instant::now() + TAKE_IT;
            let mut at = start;
            while at < end {
                let next = end.min(at + AT_A_TIME);
                if self.is_over() {
                    return None;
                }
                let bytes = given.as_ref().and_then(|given| self.read(given, at..next));
                let Some(bytes) = bytes else {
                    return pipe.say(&[&[0]], until).ok();
                };
                for part in bytes.chunks(FRAME) {
                    pipe.say(&[&[1], part], until).ok()?;
                    let went = part.len() as u64;
                    self.nearby.gave.fetch_add(went, Ordering::Relaxed);
                    self.nearby.pace.pass(true, went, || self.is_over());
                }
                at = next;
            }
            asked = pipe.hear(ends).ok()?;
        }
    }

    /// Bytes of a file that both sides agreed on, and that nobody wrote in before they were read.
    fn read(&self, given: &Given, range: Range<u64>) -> Option<Vec<u8>> {
        let files = &self.nearby.files;
        let is_still = || files.look(&given.path).is_ok_and(|seen| seen == given.seen);
        if !is_still() {
            return None;
        }
        let mut file = files.read(&given.path).ok()?;
        file.seek(SeekFrom::Start(range.start)).ok()?;
        let mut bytes = vec![0; (range.end - range.start) as usize];
        file.read_exact(&mut bytes).ok()?;
        drop(file);
        is_still().then_some(bytes)
    }

    /// Reads a ticket that Drive made for this computer, and how long it still holds.
    fn open(&self, ticket: &[u8]) -> Option<(Opened, Duration)> {
        let secrets = lock(&self.secrets);
        let (opened, now) = secrets
            .iter()
            .find_map(|secret| Some((opened(&secret.key, ticket)?, secret.time())))?;
        let left = u64::try_from(opened.expires - now).ok()?;
        let left = Duration::from_millis(left).min(TICKET);
        (!left.is_zero()).then_some((opened, left))
    }
    /// A ticket is good for one connection.
    fn uses(&self, nonce: [u8; 12]) -> Option<()> {
        let mut used = lock(&self.used);
        used.retain(|_, at| at.elapsed() < 3 * TICKET);
        used.insert(nonce, Instant::now()).is_none().then_some(())
    }
}
/// One of those who have yet to show a ticket.
struct Waits(Arc<Waiting>, Ipv4Addr);
type Waiting = Mutex<HashMap<Ipv4Addr, usize>>;
impl Waits {
    fn new(all: &Arc<Waiting>, from: Ipv4Addr) -> Option<Self> {
        let mut waiting = lock(all);
        let many: usize = waiting.values().sum();
        let own = waiting.get(&from).copied().unwrap_or(0);
        if many >= WAITING || own >= WAITING_OF_ONE {
            return None;
        }
        waiting.insert(from, own + 1);
        Some(Self(all.clone(), from))
    }
}
impl Drop for Waits {
    fn drop(&mut self) {
        let mut waiting = lock(&self.0);
        if let Some(own) = waiting.get_mut(&self.1) {
            *own -= 1;
            if *own == 0 {
                waiting.remove(&self.1);
            }
        }
    }
}
/// One of those who are given to at once, until it ends, however it does.
struct Taken(Arc<Gives>);
impl Taken {
    fn new(gives: &Arc<Gives>) -> Option<Self> {
        let one = Self(gives.clone());
        (gives.at_once.fetch_add(1, Ordering::Relaxed) < AT_ONCE).then_some(one)
    }
}
impl Drop for Taken {
    fn drop(&mut self) {
        self.0.at_once.fetch_sub(1, Ordering::Relaxed);
    }
}

fn opened(secret: &[u8], ticket: &[u8]) -> Option<Opened> {
    let (nonce, sealed) = ticket.split_at_checked(12)?;
    let nonce: [u8; 12] = nonce.try_into().ok()?;
    let mut sealed = sealed.to_vec();
    let key = sealer(&mac(secret, &[NEARBY.as_bytes(), b" ticket"]));
    let body = key
        .open_in_place(
            Nonce::assume_unique_for_key(nonce),
            Aad::from(NEARBY),
            &mut sealed,
        )
        .ok()?;
    let (head, file) = body.split_at_checked(57)?;
    let number = |at: usize| u64::from_be_bytes(head[at..at + 8].try_into().expect("eight bytes"));
    if head[0] != 1 {
        return None;
    }
    Some(Opened {
        nonce,
        key: mac(secret, &[NEARBY.as_bytes(), b" exchange", &nonce]),
        expires: number(1).try_into().ok()?,
        size: number(17),
        sha256: head[25..]
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect(),
        file: String::from_utf8(file.to_vec()).ok()?,
    })
}

// This computer asks.

/// One version of a file, and the computers nearby that may have it.
pub struct Asking {
    nearby: Arc<Inner>,
    id: String,
    revision: i64,
    pub size: u64,
    /// The hash of the whole, as Drive says it.
    pub sha256: String,
    got: Instant,
    tickets: Vec<Ticket>,
    pipe: Option<(SocketAddrV4, Pipe)>,
    /// Those that said that they do not have it.
    without: HashSet<SocketAddrV4>,
}
impl Asking {
    /// The file as one block, by which one is compared that is too small to have several.
    pub fn whole(&self) -> Blocks {
        Blocks::one(&self.sha256, self.size)
    }

    /// Asks Drive for tickets.
    fn renew(&mut self) -> Option<()> {
        (self.pipe, self.tickets) = (None, vec![]);
        if !self.nearby.is_on() {
            return None;
        }
        let (me, computer) = {
            let wants = lock(&self.nearby.wants);
            (wants.at?.to_string(), wants.wish.computer.clone())
        };
        let remote = &self.nearby.remote;
        let answer = remote.nearby_ask(&self.id, self.revision, &computer, &me);
        self.got = Instant::now();
        let is_refused = match &answer {
            Err(CallError::Refused(refused)) => refused.code == "not_enabled",
            Ok(None) => true,
            _ => false,
        };
        let found = answer.ok().flatten();
        if is_refused || found.as_ref().is_some_and(|all| all.computers.is_empty()) {
            *lock(&self.nearby.nobody) = Some(Instant::now() + NOBODY);
        }
        let found = found.filter(|all| all.size == self.size && all.sha256.len() == 64)?;
        self.sha256 = found.sha256;
        // The best one is taken from the end.
        self.tickets = found.computers.into_iter().rev().collect();
        (!self.tickets.is_empty()).then_some(())
    }

    /// The bytes of a part of the file from the first computer that has them. They are compared with nothing yet. None
    /// where nobody has them, or gives them fast enough: from then on it is Drive's turn.
    pub fn bytes(&mut self, range: &Range<u64>) -> Option<Vec<u8>> {
        loop {
            if !self.nearby.is_on() || range.end - range.start > MOST_ASKED {
                return None;
            }
            if self.got.elapsed() >= FRESH {
                self.renew()?;
            }
            if self.pipe.is_none() {
                let ticket = self.tickets.pop()?;
                self.pipe = self.reach(&ticket);
                continue;
            }
            let (address, pipe) = self.pipe.as_mut()?;
            let address = *address;
            match pipe.ask(range) {
                Ok(Some(bytes)) => {
                    let came = bytes.len() as u64;
                    self.nearby.came.fetch_add(came, Ordering::Relaxed);
                    return Some(bytes);
                }
                Ok(None) => {
                    self.without.insert(address);
                }
                Err(error) => self.nearby.avoid(address, how_long(&error)),
            }
            self.pipe = None;
        }
    }
    /// What came last was not of this file.
    pub fn wrong(&mut self) {
        if let Some((address, _)) = self.pipe.take() {
            self.nearby.avoid(address, AVOIDED);
        }
    }

    fn reach(&self, ticket: &Ticket) -> Option<(SocketAddrV4, Pipe)> {
        let address: SocketAddrV4 = ticket.address.parse().ok()?;
        let is_near = address.ip().is_private() || self.nearby.place.is_some();
        let is_avoided = lock(&self.nearby.avoided)
            .get(&address)
            .is_some_and(|until| *until > Instant::now());
        if !is_near || is_avoided || self.without.contains(&address) {
            return None;
        }
        let made = || -> io::Result<Pipe> {
            let invalid = |_| io::Error::from(io::ErrorKind::InvalidData);
            let key = BASE64.decode(&ticket.key).map_err(invalid)?;
            let sealed = BASE64.decode(&ticket.ticket).map_err(invalid)?;
            let mut stream = TcpStream::connect_timeout(&address.into(), CONNECT)?;
            let _ = stream.set_nodelay(true);
            let length = (sealed.len() as u16).to_be_bytes();
            let hello = [HELLO.as_slice(), &length, &sealed].concat();
            write(&mut stream, &hello, Instant::now() + CONNECT)?;
            Ok(Pipe::new(stream, &key, "give", "ask"))
        };
        match made() {
            Ok(pipe) => Some((address, pipe)),
            Err(error) => {
                self.nearby.avoid(address, how_long(&error));
                None
            }
        }
    }
}

/// How long a computer is left alone after this. One that closed the connection had no room for one more, or no longer
/// takes this ticket. A system tells of it in more than one way, by what was on its way at that moment.
fn how_long(error: &io::Error) -> Duration {
    use io::ErrorKind::{BrokenPipe, ConnectionAborted, ConnectionReset, UnexpectedEof};
    match error.kind() {
        BrokenPipe | ConnectionAborted | ConnectionReset | UnexpectedEof => FULL,
        _ => AVOIDED,
    }
}

// Between the two.

fn mac(key: &[u8], parts: &[&[u8]]) -> [u8; 32] {
    let mut made = hmac::Context::with_key(&hmac::Key::new(hmac::HMAC_SHA256, key));
    for part in parts {
        made.update(part);
    }
    made.sign().as_ref().try_into().expect("32 bytes")
}
fn sealer(key: &[u8; 32]) -> LessSafeKey {
    LessSafeKey::new(UnboundKey::new(&AES_256_GCM, key).expect("32 bytes"))
}

/// Reads all of `into`, however slowly it comes, but for no longer than `until`.
fn read(from: &mut TcpStream, mut into: &mut [u8], until: Instant) -> io::Result<()> {
    while !into.is_empty() {
        from.set_read_timeout(Some(left(until)?))?;
        match from.read(into) {
            Ok(0) => return Err(io::ErrorKind::UnexpectedEof.into()),
            Ok(had) => into = &mut into[had..],
            Err(error) if is_wait(&error) => {}
            // One who turns another away before reading what it said ends the connection like this.
            Err(error) if error.kind() == io::ErrorKind::ConnectionReset => {
                return Err(io::ErrorKind::UnexpectedEof.into());
            }
            Err(error) => return Err(error),
        }
    }
    Ok(())
}
fn write(to: &mut TcpStream, mut bytes: &[u8], until: Instant) -> io::Result<()> {
    while !bytes.is_empty() {
        to.set_write_timeout(Some(left(until)?))?;
        match to.write(bytes) {
            Ok(0) => return Err(io::ErrorKind::UnexpectedEof.into()),
            Ok(had) => bytes = &bytes[had..],
            Err(error) if is_wait(&error) => {}
            Err(error) => return Err(error),
        }
    }
    Ok(())
}
fn is_wait(error: &io::Error) -> bool {
    use io::ErrorKind::{Interrupted, TimedOut, WouldBlock};
    matches!(error.kind(), Interrupted | TimedOut | WouldBlock)
}
fn left(until: Instant) -> io::Result<Duration> {
    let left = until.saturating_duration_since(Instant::now());
    if left.is_zero() {
        return Err(io::ErrorKind::TimedOut.into());
    }
    // Zero would be for ever, also after it was rounded.
    Ok(left.max(Duration::from_millis(1)))
}

/// A connection with a key for each direction. Every frame has its number in its nonce, so none can be left out, said
/// twice or put elsewhere.
struct Pipe {
    stream: TcpStream,
    hears: (LessSafeKey, u64),
    says: (LessSafeKey, u64),
}
impl Pipe {
    fn new(stream: TcpStream, key: &[u8], hears: &str, says: &str) -> Self {
        let of = |way: &str| (sealer(&mac(key, &[way.as_bytes()])), 0);
        Self {
            stream,
            hears: of(hears),
            says: of(says),
        }
    }
    fn next(number: &mut u64) -> Nonce {
        let mut nonce = [0; 12];
        nonce[4..].copy_from_slice(&number.to_be_bytes());
        *number += 1;
        Nonce::assume_unique_for_key(nonce)
    }
    fn say(&mut self, parts: &[&[u8]], until: Instant) -> io::Result<()> {
        let mut content = parts.concat();
        let (key, number) = &mut self.says;
        let tag = key
            .seal_in_place_separate_tag(Self::next(number), Aad::from(NEARBY), &mut content)
            .map_err(|_| io::Error::from(io::ErrorKind::InvalidInput))?;
        content.extend_from_slice(tag.as_ref());
        let length = (content.len() as u32).to_be_bytes();
        write(
            &mut self.stream,
            &[length.as_slice(), &content].concat(),
            until,
        )
    }
    fn hear(&mut self, until: Instant) -> io::Result<Vec<u8>> {
        let mut length = [0; 4];
        read(&mut self.stream, &mut length, until)?;
        let length = u32::from_be_bytes(length) as usize;
        if length > FRAME + 1 + AES_256_GCM.tag_len() {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let mut content = vec![0; length];
        read(&mut self.stream, &mut content, until)?;
        let (key, number) = &mut self.hears;
        let opened = key
            .open_in_place(Self::next(number), Aad::from(NEARBY), &mut content)
            .map_err(|_| io::Error::from(io::ErrorKind::InvalidData))?;
        let length = opened.len();
        content.truncate(length);
        Ok(content)
    }
    /// The bytes of a range. None where the other computer does not have them.
    fn ask(&mut self, range: &Range<u64>) -> io::Result<Option<Vec<u8>>> {
        let from = Instant::now();
        let words = [range.start.to_be_bytes(), range.end.to_be_bytes()].concat();
        self.say(&[&words], from + FIRST)?;
        let much = (range.end - range.start) as usize;
        let mut bytes = Vec::with_capacity(much);
        while bytes.len() < much {
            let pace = Duration::from_secs_f64(bytes.len() as f64 / LEAST_PACE);
            let frame = self.hear(from + FIRST + pace)?;
            match frame.split_first() {
                Some((1, part)) if !part.is_empty() && bytes.len() + part.len() <= much => {
                    bytes.extend_from_slice(part);
                }
                Some((0, [])) => return Ok(None),
                _ => return Err(io::ErrorKind::InvalidData.into()),
            }
        }
        Ok(Some(bytes))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whoever_only_connects_takes_no_place_from_others() {
        let all = Arc::<Waiting>::default();
        let from = |number: u8| Ipv4Addr::new(192, 168, 1, number);
        let one: Vec<_> = (0..8).filter_map(|_| Waits::new(&all, from(1))).collect();
        assert_eq!(one.len(), WAITING_OF_ONE);
        assert!(Waits::new(&all, from(2)).is_some());
        let crowd: Vec<_> = (2..200)
            .filter_map(|number| Waits::new(&all, from(number)))
            .collect();
        assert_eq!(one.len() + crowd.len(), WAITING);
        drop((one, crowd));
        assert!(lock(&all).is_empty());
    }

    /// The server makes the same ticket of the same secret (`modules/drive/server/nearby.test.ts`).
    #[test]
    fn a_ticket_of_the_workspace_is_opened_byte_for_byte() {
        let example = "../../../modules/drive/contracts/transfer.example.json";
        let example = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(example);
        let example: serde_json::Value =
            serde_json::from_slice(&std::fs::read(example).unwrap()).unwrap();
        let bytes = |name: &str| BASE64.decode(example[name].as_str().unwrap()).unwrap();
        let (secret, ticket) = (bytes("secret"), bytes("ticket"));
        let read = opened(&secret, &ticket).unwrap();
        assert_eq!(read.nonce, *bytes("nonce"));
        assert_eq!(read.key, *bytes("key"));
        assert_eq!(read.expires, example["expiresAt"]);
        assert_eq!(read.size, example["size"]);
        assert_eq!(read.sha256, example["sha256"]);
        assert_eq!(read.file, example["file"]);
        for at in 0..ticket.len() {
            let mut other = ticket.clone();
            other[at] ^= 1;
            assert_eq!(opened(&secret, &other), None, "byte {at} was changed");
        }
        assert_eq!(opened(&secret[1..], &ticket), None);
        assert_eq!(opened(&secret, &ticket[..20]), None);
    }

    #[test]
    fn drives_time_goes_on_while_the_computer_sleeps() {
        let ago = SystemTime::now() - Duration::from_secs(3600);
        let slept = Secret {
            key: vec![],
            now: 1_000,
            at: (Instant::now(), ago),
        };
        assert!(slept.time() >= 3_601_000);
        let set_back = Secret {
            at: (
                Instant::now(),
                SystemTime::now() + Duration::from_secs(3600),
            ),
            ..slept
        };
        assert!((1_000..2_000).contains(&set_back.time()));
    }
}
