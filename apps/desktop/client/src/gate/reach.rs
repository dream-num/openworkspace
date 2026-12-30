//! Whether the workspace can be reached. A line can be there and slow, or gone, and the two are not the same to a page:
//! what is slow is waited for, what is gone is answered from here at once.

use super::{Gate, lock, relay::SILENCE};
use std::{
    sync::{
        Mutex,
        atomic::{AtomicBool, AtomicU64, Ordering::SeqCst},
    },
    thread,
    time::{Duration, Instant, SystemTime},
};
use ureq::{Agent, SendBody, http::Request};

/// How often it looks, while a document is open or the workspace is gone, and otherwise.
const TICK: Duration = Duration::from_millis(250);
const REST: Duration = Duration::from_secs(1);
/// How often it asks whether the workspace is back.
const AGAIN: Duration = Duration::from_secs(2);
/// A clock that went on this much further between two looks is one of a computer that slept.
const SLEPT: Duration = Duration::from_secs(5);

pub(super) struct Reach {
    there: AtomicBool,
    /// It may be there and does not answer in time: what is kept here is given at once, and nothing is ended.
    slow: AtomicBool,
    /// Something did not come through: `watch` finds out whether the workspace is there at all.
    doubt: AtomicBool,
    /// An HTTP 503 on the entry can outlast an outage of the API. Probe it
    /// only while a cached preview is waiting for the page to return.
    entry: Mutex<Option<MissingEntry>>,
    /// How often it came back.
    returns: AtomicU64,
    /// When bytes last went one way or the other, in milliseconds from the beginning.
    moved: AtomicU64,
    began: Instant,
    /// New after every sleep and every loss: connections from before hang until their time is up.
    agent: Mutex<Agent>,
}

struct MissingEntry {
    path: String,
    wanted: bool,
}

impl Reach {
    pub fn new() -> Self {
        Self {
            there: AtomicBool::new(true),
            slow: AtomicBool::new(false),
            doubt: AtomicBool::new(false),
            entry: Mutex::default(),
            returns: AtomicU64::new(0),
            moved: AtomicU64::new(0),
            began: Instant::now(),
            agent: Mutex::new(agent()),
        }
    }
    pub fn is_there(&self) -> bool {
        self.there.load(SeqCst)
    }
    /// Whether it is worth waiting for, where there is something here to give instead.
    pub fn answers(&self) -> bool {
        self.is_there() && !self.slow.load(SeqCst)
    }
    pub fn returns(&self) -> u64 {
        self.returns.load(SeqCst)
    }
    pub fn doubts(&self) {
        self.doubt.store(true, SeqCst);
    }
    pub fn missed_entry(&self, path: &str) {
        *lock(&self.entry) = Some(MissingEntry {
            path: path.to_owned(),
            wanted: false,
        });
    }
    fn wanted_entry(&self) -> Option<String> {
        let mut missing = lock(&self.entry);
        let entry = missing.as_mut()?;
        std::mem::take(&mut entry.wanted).then(|| entry.path.clone())
    }
    pub fn agent(&self) -> Agent {
        lock(&self.agent).clone()
    }
    pub fn note_moving(&self) {
        let now = self.began.elapsed().as_millis() as u64;
        self.moved.store(now.max(1), SeqCst);
    }
    /// Whether something went through a moment ago. A long upload can keep a small question waiting for many seconds.
    fn moves(&self) -> bool {
        let now = self.began.elapsed().as_millis() as u64;
        let last = self.moved.load(SeqCst);
        last > 0 && now.saturating_sub(last) < SILENCE.as_millis() as u64
    }
    fn goes(&self) {
        *lock(&self.agent) = agent();
        self.there.store(false, SeqCst);
    }
}

fn agent() -> Agent {
    crate::Client::default().agent().clone()
}

impl Gate {
    /// All open previews share a single check. Closing the last one stops further checks.
    pub fn wait_for_entry(&self) {
        if let Some(entry) = lock(&self.0.reach.entry).as_mut() {
            entry.wanted = true;
        }
    }

    /// While the workspace is out of reach, asks whether it is back, and never gives up. While it is there, looks after
    /// the sockets: one that is silent though the page said something, or that is from before a sleep, is ended, so that
    /// the page connects anew instead of waiting for its own time to run out.
    pub(super) fn watch(self) {
        let reach = &self.0.reach;
        let (mut last, mut asked) = (SystemTime::now(), Instant::now());
        let mut checked_entry = Instant::now();
        while !self.is_shut() {
            let away = !reach.is_there();
            let rests = !away && self.0.relays.is_empty();
            thread::sleep(if rests { REST } else { TICK });
            let slept = last.elapsed().is_ok_and(|gone| gone > SLEPT);
            if slept {
                self.lose();
            }
            let doubt = reach.doubt.swap(false, SeqCst);
            let due = away && asked.elapsed() > AGAIN;
            let silent = !away && asked.elapsed() > SILENCE / 2 && self.0.relays.is_silent();
            if slept || due || doubt || silent {
                let there = self.look(!away && !slept);
                asked = Instant::now();
                if there {
                    self.0.relays.end_silent();
                    self.0.kept.found();
                }
                // Also where only a socket was lost and the workspace never seemed gone: its page would wait for long.
                if there && (!reach.there.swap(true, SeqCst) || doubt) {
                    reach.returns.fetch_add(1, SeqCst);
                } else if !there && reach.is_there() {
                    self.lose();
                }
            }
            if reach.is_there()
                && checked_entry.elapsed() > AGAIN
                && let Some(path) = reach.wanted_entry()
            {
                let api = &self.0.api;
                let request =
                    Request::get(api.address().at(&path)).header("accept-encoding", "identity");
                let answer = api.pass_on(&agent(), request, SendBody::none(), Some(SILENCE));
                checked_entry = Instant::now();
                if answer.is_ok_and(|reply| reply.status() == 200) {
                    *lock(&reach.entry) = None;
                    reach.returns.fetch_add(1, SeqCst);
                }
            }
            last = SystemTime::now();
        }
    }

    /// Whether the workspace answers. One that refuses is gone. One that only says nothing may be busy, and gets more
    /// time where it was there until now: a page that is told it is gone would stop and begin again for nothing.
    fn look(&self, patient: bool) -> bool {
        let began = Instant::now();
        if self.probe(SILENCE) {
            return true;
        }
        let refused = began.elapsed() < SILENCE - Duration::from_millis(200);
        if refused || !patient {
            return false;
        }
        self.0.reach.slow.store(true, SeqCst);
        let there = self.probe(SILENCE * 3);
        self.0.reach.slow.store(false, SeqCst);
        there
    }
    /// Asks on a connection of its own.
    fn probe(&self, patience: Duration) -> bool {
        let api = &self.0.api;
        let asked = Request::get(api.address().at("/workspace-api/server"));
        let answer = api.pass_on(&agent(), asked, SendBody::none(), Some(patience));
        // A proxy that finds nobody behind it answers too.
        answer.is_ok_and(|answer| !(502..=504).contains(&answer.status().as_u16()))
            || self.0.reach.moves()
    }
    fn lose(&self) {
        self.0.reach.goes();
        self.0.relays.end_all();
    }
}
