//! The way that the workspace's page takes to the workspace, on this computer (decision 0150). The editors are the page's
//! own, and a page asks an address. So the client answers at one that only its pages can use: what they are made of and
//! what a document holds come from the store, and everything else goes on to the workspace, with the session, which the
//! page never sees. Without a network a document opens and is edited as before, and what was written waits in the store.
//!
//! Each line of a page has a thread of its own, so that one that hangs or fails takes nothing else with it.
//!
//! - `http` is what is asked and answered, `keep` what of it is kept and under which name.
//! - `reach` knows whether the workspace is there, `relay` carries the sockets.
//! - `documents` has the content of the documents, `unsent` what waits to be sent.

mod documents;
mod http;
mod keep;
pub mod local;
mod reach;
mod relay;
#[cfg(test)]
mod tests;
mod unsent;

pub(crate) use documents::names_of;
pub use documents::{OFFERED, keep_documents, keeps_documents};
pub use unsent::is_waiting;

use crate::{Address, Api, Kept, api::ViewCookie, random};
use http::{Content, Part, Question, Reply};
use keep::{Keep, may_keep, waited};
use reach::Reach;
use relay::Relays;
use std::{
    collections::{HashMap, HashSet},
    io::{self, BufReader, Cursor, Read},
    net::{Shutdown, TcpListener, TcpStream},
    sync::{
        Arc, Mutex, MutexGuard,
        atomic::{AtomicBool, AtomicU64, Ordering::SeqCst},
        mpsc::{Receiver, RecvTimeoutError, sync_channel},
    },
    thread,
    time::Duration,
};
use unsent::Pages;
use ureq::{SendBody, http::Request};

const COOKIE: &str = "ows_gate";
/// A page names itself by this in its address and on its line (`platform/core/src/client-line.ts`).
pub const NAME: &str = "client";
const LINE: &str = "/client/line";
/// How long the workspace may take to begin an answer that the client could give instead.
const PATIENCE: Duration = Duration::from_secs(6);
/// The longest answer that is waited for as a whole though nobody keeps it, so that it can be asked for again.
const SMALL: usize = 1024 * 1024;
/// The same where it is kept.
const LARGE: usize = crate::store::LARGEST;
const PART: usize = 64 * 1024;
/// The first of what is sent says nothing of the line: this computer takes it whether or not anybody is there.
const TAKEN: usize = 512 * 1024;

#[derive(Clone)]
pub struct Gate(Arc<Inner>);
struct Inner {
    api: Api,
    kept: Kept,
    port: u16,
    /// Only who has this word is let in. It is another one in every run.
    key: String,
    reach: Reach,
    relays: Relays,
    pages: Pages,
    /// Which pages came here at all, and which of them missed something that could not be had.
    came: Mutex<HashSet<String>>,
    missed: Mutex<HashSet<String>>,
    /// What is open to a page, to end it with the gate.
    lines: Mutex<HashMap<u64, TcpStream>>,
    next: AtomicU64,
    shut: AtomicBool,
}

/// A page's name here, for as long as the page is there.
pub struct Guest(Gate, String);
impl Guest {
    pub fn name(&self) -> &str {
        &self.1
    }
    /// The page shows another document from now on: what the last one left waiting is anybody's, and it has to come here
    /// for this one.
    pub fn turns(&self) {
        self.0.0.pages.lets_go(&self.1);
        lock(&self.0.0.came).remove(&self.1);
    }
    /// Whether the page asked for anything since it began or turned. Where something on this computer keeps it away, it
    /// does not.
    pub fn came(&self) -> bool {
        lock(&self.0.0.came).contains(&self.1)
    }
    /// Whether something could not be had for it since this was last asked.
    pub fn missed(&self) -> bool {
        lock(&self.0.0.missed).remove(&self.1)
    }
    /// Looking for a failed preview must not consume the editor's reconnect signal.
    pub fn has_missed(&self) -> bool {
        lock(&self.0.0.missed).contains(&self.1)
    }
}
impl Drop for Guest {
    fn drop(&mut self) {
        let inner = &self.0.0;
        inner.pages.gone(&self.1);
        lock(&inner.came).remove(&self.1);
        lock(&inner.missed).remove(&self.1);
    }
}

impl Gate {
    /// Opens it for the person whose answers `api` keeps, at the port it had before where that is free: a web view finds
    /// what it knows of a page by the address. None where the client keeps nothing or the system refuses.
    pub fn open(api: &Api, port: Option<u16>) -> Option<Self> {
        let kept = api.kept()?.clone();
        let at = |port| TcpListener::bind(("127.0.0.1", port)).ok();
        let listener = port.and_then(at).or_else(|| at(0))?;
        let gate = Self(Arc::new(Inner {
            port: listener.local_addr().ok()?.port(),
            api: api.clone(),
            kept,
            key: random::<32>(),
            reach: Reach::new(),
            relays: Relays::default(),
            pages: Pages::default(),
            came: Mutex::default(),
            missed: Mutex::default(),
            lines: Mutex::default(),
            next: AtomicU64::new(0),
            shut: AtomicBool::new(false),
        }));
        let begins = |name: &str, run: fn(Self, TcpListener), listener| {
            let own = gate.clone();
            let thread = thread::Builder::new().name(name.into());
            thread.spawn(move || run(own, listener)).ok()
        };
        begins(
            "gate watch",
            |gate, _| gate.watch(),
            listener.try_clone().ok()?,
        )?;
        begins("gate", Self::listen, listener)?;
        Some(gate)
    }
    /// Ends it, and every line of a page with it.
    pub fn close(&self) {
        self.0.shut.store(true, SeqCst);
        // Wakes the listener, which lets go of the port.
        let _ = TcpStream::connect(("127.0.0.1", self.0.port));
        for line in lock(&self.0.lines).values() {
            let _ = line.shutdown(Shutdown::Both);
        }
        self.0.relays.end_all();
    }
    fn is_shut(&self) -> bool {
        self.0.shut.load(SeqCst)
    }

    pub fn port(&self) -> u16 {
        self.0.port
    }
    pub fn address(&self) -> Address {
        Address::parse(&format!("http://127.0.0.1:{}", self.0.port)).expect("it is an address")
    }
    pub fn cookie(&self) -> ViewCookie {
        ViewCookie(format!(
            "{COOKIE}={}; Path=/; HttpOnly; SameSite=Strict",
            self.0.key
        ))
    }
    pub fn guest(&self) -> Guest {
        Guest(self.clone(), random::<12>())
    }
    /// The workspace's own address for one that a page made from where it came from.
    pub fn outward(&self, address: &str) -> String {
        let (here, there) = (self.address().to_string(), self.0.api.address().to_string());
        match address.strip_prefix(&here) {
            Some(rest) if rest.is_empty() || rest.starts_with(['/', '?', '#']) => there + rest,
            _ => address.to_owned(),
        }
    }
    pub fn is_there(&self) -> bool {
        self.0.reach.is_there()
    }
    /// Has it looked at once, as when the live channel is back.
    pub fn look_again(&self) {
        self.0.reach.doubts();
    }
    /// How often the workspace came back.
    pub fn returns(&self) -> u64 {
        self.0.reach.returns()
    }
    /// Whether the workspace is there and nothing brings this document's changes: its page has to be told again.
    pub fn misses(&self, unit: &str) -> bool {
        self.is_there() && !self.0.relays.brings(unit)
    }

    fn listen(self, listener: TcpListener) {
        for stream in listener.incoming() {
            if self.is_shut() {
                return;
            }
            // Too many files are open, for a moment.
            let Ok(stream) = stream else {
                thread::sleep(Duration::from_millis(20));
                continue;
            };
            let own = self.clone();
            let begins = thread::Builder::new().name("gate line".into());
            let _ = begins.spawn(move || {
                let id = own.0.next.fetch_add(1, SeqCst);
                if let Ok(line) = stream.try_clone() {
                    lock(&own.0.lines).insert(id, line);
                }
                let _ = own.serve(&stream);
                let _ = stream.shutdown(Shutdown::Both);
                lock(&own.0.lines).remove(&id);
            });
        }
    }

    fn serve(&self, stream: &TcpStream) -> io::Result<()> {
        stream.set_nodelay(true)?;
        let mut line = BufReader::new(stream.try_clone()?);
        while let Some(asked) = Question::read(&mut line)? {
            if self.is_shut() || !self.may(&asked) {
                return Reply::only(403).write(stream, false, |_| None);
            }
            if let Some(page) = page_of(&asked) {
                lock(&self.0.came).insert(page);
            }
            let upgrade = asked.header("Upgrade").unwrap_or_default();
            if upgrade.eq_ignore_ascii_case("websocket") {
                return match asked.plain() {
                    LINE => self.line(stream, &asked),
                    _ => self.relay(stream, &asked),
                };
            }
            let reply = self.answer(&asked);
            if reply.status == 503 {
                if let Some(page) = page_of(&asked) {
                    lock(&self.0.missed).insert(page);
                }
                // The view says that nothing is there, as it does without the client in between.
                if asked.plain() == "/" {
                    return Ok(());
                }
            }
            reply.write(stream, asked.method == "HEAD", |parts| {
                match self.next(parts, || false) {
                    Next::Part(part) => Some(part),
                    _ => None,
                }
            })?;
        }
        Ok(())
    }
    /// Only the client's own pages: this address, the word of this run, and no other origin.
    fn may(&self, asked: &Question) -> bool {
        let own = format!("127.0.0.1:{}", self.0.port);
        let word = format!("{COOKIE}={}", self.0.key);
        let jar = asked.header("Cookie").unwrap_or_default();
        let mut jar = jar.split(';');
        let origin = asked.header("Origin");
        asked.header("Host") == Some(&own)
            && origin.is_none_or(|origin| origin.strip_prefix("http://") == Some(&own))
            && jar.any(|one| same(one.trim().as_bytes(), word.as_bytes()))
    }

    fn answer(&self, asked: &Question) -> Reply {
        if let ["universer-api", "snapshot", kind, "unit", unit, "rev", want] = asked.parts()[..] {
            return self.document(asked, kind, unit, want.parse().unwrap_or(0));
        }
        let keep = Keep::of(asked);
        if keep == Keep::No {
            return self
                .ask(asked, None, false)
                .unwrap_or_else(|()| Reply::only(503));
        }
        // What never changes under its name is asked for once. The rest is given from here where nothing answers, and at
        // once where that is known: `watch` finds out when it changes.
        if (keep.is_for_good() || !self.0.reach.answers())
            && let Some(kept) = self.kept_reply(&keep)
        {
            return kept;
        }
        let patience = self.is_kept(&keep).then_some(PATIENCE);
        match self
            .ask(asked, patience, true)
            .and_then(|reply| keep.readable(reply))
        {
            Ok(reply) => {
                if reply.status == 503 && asked.method == "GET" && asked.plain() == "/" {
                    self.0.reach.missed_entry(&asked.path);
                }
                self.keep_reply(&keep, &reply);
                self.dressed(&keep, reply)
            }
            Err(()) => self.kept_reply(&keep).unwrap_or_else(|| Reply::only(503)),
        }
    }

    /// Asks the workspace. `whole` waits for all of the answer, unless that is too large to be kept. What was asked while
    /// the line broke may never be answered: it is asked again as soon as the workspace is back, where asking twice does
    /// nothing twice. Anything else fails for the page, which knows what it sent.
    fn ask(&self, asked: &Question, patience: Option<Duration>, whole: bool) -> Result<Reply, ()> {
        let reads = matches!(asked.method.as_str(), "GET" | "HEAD");
        let mut times = 0;
        loop {
            // Nothing waits for one that is gone: a web view opens six lines, and those that hang would keep the page
            // from everything else.
            if !self.is_there() {
                return Err(());
            }
            let back = self.returns();
            let again = || reads && times < 3 && self.returns() != back;
            match self.reply(self.send(asked, patience)?, whole, again) {
                Next::Part(reply) => return Ok(reply),
                Next::Again => times += 1,
                Next::Lost => {
                    self.0.reach.doubts();
                    return Err(());
                }
            }
        }
    }
    /// Sends a question on a thread of its own, so that whoever waits for the answer can stop.
    fn send(&self, asked: &Question, patience: Option<Duration>) -> Result<Receiver<Part>, ()> {
        let mut request = Request::builder()
            .method(asked.method.as_str())
            .uri(self.0.api.address().at(&asked.path));
        for (key, value) in asked.headers.iter().filter(|(key, _)| keep::goes_on(key)) {
            request = request.header(key, value);
        }
        // The gate inserts the workspace address in the entry page. Keep the web view's
        // compression negotiation for the large scripts, styles and other opaque resources.
        if asked.plain() == "/"
            && let Some(headers) = request.headers_mut()
        {
            headers.insert(
                "accept-encoding",
                ureq::http::HeaderValue::from_static("identity"),
            );
        }
        let sends = !matches!(asked.method.as_str(), "GET" | "HEAD" | "OPTIONS");
        if sends {
            request = request.header("Content-Length", asked.body.len());
        }
        let (own, body) = (self.clone(), asked.body.clone());
        let (tell, told) = sync_channel(16);
        let send = move || {
            let body = Moving {
                body: Cursor::new(body),
                gate: own.clone(),
                taken: TAKEN,
            };
            let body = if sends {
                SendBody::from_owned_reader(body)
            } else {
                SendBody::none()
            };
            let api = &own.0.api;
            let Ok(answer) = api.pass_on(&own.0.reach.agent(), request, body, patience) else {
                return;
            };
            let head = Part::Head(answer.status().as_u16(), keep::headers(answer.headers()));
            if tell.send(head).is_err() {
                return;
            }
            let mut answer = answer.into_body().into_reader();
            loop {
                let mut part = vec![0; PART];
                match answer.read(&mut part) {
                    Ok(0) => break drop(tell.send(Part::End)),
                    Ok(read) => {
                        own.0.reach.note_moving();
                        part.truncate(read);
                        if tell.send(Part::Bytes(part)).is_err() {
                            break;
                        }
                    }
                    Err(_) => break,
                }
            }
        };
        let begins = thread::Builder::new().name("gate ask".into()).spawn(send);
        begins.map(|_| told).map_err(drop)
    }
    fn reply(&self, parts: Receiver<Part>, whole: bool, again: impl Fn() -> bool) -> Next<Reply> {
        let (status, headers) = match self.next(&parts, &again) {
            Next::Part(Part::Head(status, headers)) => (status, headers),
            Next::Again => return Next::Again,
            _ => return Next::Lost,
        };
        let mut reply = Reply {
            status,
            headers,
            body: Content::Whole(vec![]),
        };
        let length = reply
            .header("Content-Length")
            .and_then(|length| length.parse().ok());
        // It is counted anew when it is written.
        reply
            .headers
            .retain(|(key, _)| !key.eq_ignore_ascii_case("Content-Length"));
        let most = if whole { LARGE } else { SMALL };
        if length.map_or(!whole, |length: usize| length > most) {
            reply.body = Content::Comes(parts);
            return Next::Part(reply);
        }
        let mut bytes = Vec::with_capacity(length.unwrap_or_default().min(SMALL));
        loop {
            match self.next(&parts, &again) {
                Next::Part(Part::Bytes(part)) => bytes.extend_from_slice(&part),
                Next::Part(Part::End) => break,
                Next::Part(Part::Head(..)) => {}
                Next::Again => return Next::Again,
                Next::Lost => return Next::Lost,
            }
        }
        reply.body = Content::Whole(bytes);
        Next::Part(reply)
    }
    /// The next part of an answer, for as long as the workspace is there.
    fn next(&self, parts: &Receiver<Part>, again: impl Fn() -> bool) -> Next<Part> {
        loop {
            match parts.recv_timeout(Duration::from_millis(100)) {
                Ok(part) => return Next::Part(part),
                Err(RecvTimeoutError::Disconnected) => return Next::Lost,
                Err(RecvTimeoutError::Timeout) if !self.is_there() || self.is_shut() => {
                    return Next::Lost;
                }
                Err(RecvTimeoutError::Timeout) if again() => return Next::Again,
                Err(RecvTimeoutError::Timeout) => {}
            }
        }
    }
}

/// What is sent, and says that it moves: a line that is slow is not gone.
struct Moving {
    body: Cursor<Vec<u8>>,
    gate: Gate,
    taken: usize,
}
impl Read for Moving {
    fn read(&mut self, into: &mut [u8]) -> io::Result<usize> {
        let read = self.body.read(into)?;
        if read > 0 && self.taken == 0 {
            self.gate.0.reach.note_moving();
        }
        self.taken = self.taken.saturating_sub(read);
        Ok(read)
    }
}

enum Next<T> {
    Part(T),
    /// The line broke and is back: it has to be asked anew.
    Again,
    Lost,
}

/// Which page asks: it says so in its own address, and what it fetches names that address.
fn page_of(asked: &Question) -> Option<String> {
    let of = |address: &str| {
        let (_, asked) = address.split_once('?')?;
        let mut all = url::form_urlencoded::parse(asked.as_bytes());
        all.find(|(key, _)| key == NAME)
            .map(|(_, name)| name.into_owned())
    };
    of(&asked.path).or_else(|| of(asked.header("Referer")?))
}

fn lock<T>(of: &Mutex<T>) -> MutexGuard<'_, T> {
    of.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}
/// Takes as long whether the first or the last letter is wrong.
fn same(one: &[u8], other: &[u8]) -> bool {
    one.len() == other.len() && one.iter().zip(other).fold(0, |all, (a, b)| all | (a ^ b)) == 0
}
