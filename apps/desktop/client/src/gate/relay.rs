//! The sockets of a page to the workspace. The bytes go through as they are, with the session on the way.

use super::{
    Gate,
    http::{Question, Reply},
    lock,
};
use crate::{AGENT, socket};
use std::{
    collections::HashMap,
    io::{self, Read, Write},
    net::{Shutdown, TcpStream},
    sync::{Arc, Mutex, atomic::Ordering::SeqCst},
    thread,
    time::{Duration, Instant},
};

/// How long a socket may leave a page without an answer before the workspace is asked whether it is there.
pub(super) const SILENCE: Duration = Duration::from_secs(4);
/// The socket on which an editor hears of changes.
const CHANGES: &str = "/comb/connect";
/// The longest head of an answer.
const HEAD: usize = 32 * 1024;
const PART: usize = 64 * 1024;

#[derive(Default)]
pub(super) struct Relays(Mutex<HashMap<u64, Relay>>);
struct Relay {
    page: TcpStream,
    far: TcpStream,
    path: String,
    /// Since when something of the page's has had no answer.
    asked: Option<Instant>,
}
impl Relays {
    pub fn is_empty(&self) -> bool {
        lock(&self.0).is_empty()
    }
    /// Whether an editor hears of this document's changes.
    pub fn brings(&self, unit: &str) -> bool {
        let brings = |one: &Relay| one.path.contains(CHANGES) && one.path.contains(unit);
        lock(&self.0).values().any(brings)
    }
    pub fn is_silent(&self) -> bool {
        lock(&self.0).values().any(|one| one.is_silent(SILENCE))
    }
    /// The workspace answers, and these have not for long: their pages open others.
    pub fn end_silent(&self) {
        for one in lock(&self.0).values() {
            if one.is_silent(SILENCE * 3) {
                one.end();
            }
        }
    }
    pub fn end_all(&self) {
        for one in lock(&self.0).values() {
            one.end();
        }
    }
    fn asked(&self, id: u64) {
        if let Some(one) = lock(&self.0).get_mut(&id) {
            one.asked.get_or_insert_with(Instant::now);
        }
    }
    fn answered(&self, id: u64) {
        if let Some(one) = lock(&self.0).get_mut(&id) {
            one.asked = None;
        }
    }
}
impl Relay {
    fn end(&self) {
        // On Windows a pending peek can outlive shutdown on the remote socket. Let the editor reconnect immediately.
        let _ = self.page.shutdown(Shutdown::Both);
        let _ = self.far.shutdown(Shutdown::Both);
    }

    fn is_silent(&self, for_long: Duration) -> bool {
        self.asked.is_some_and(|since| since.elapsed() > for_long)
    }
}

impl Gate {
    pub(super) fn relay(&self, page: &TcpStream, asked: &Question) -> io::Result<()> {
        // A web view that is only hung up on waits until its own time is up: it is told.
        let refuse = || Reply::only(503).write(page, false, |_| None);
        if !self.0.reach.is_there() {
            return refuse();
        }
        let done = match self.open_through(asked) {
            Ok((far, head)) => self.carry(page, asked, far, &head),
            Err(_) => refuse(),
        };
        self.0.reach.doubts();
        done
    }

    /// Opens a socket at the workspace as the page asked for it, and answers the head of what it said.
    fn open_through(&self, asked: &Question) -> io::Result<(socket::Stream, Vec<u8>)> {
        let api = &self.0.api;
        let far = socket::connect(api);
        let mut far = far.map_err(|error| io::Error::other(error.to_string()))?;
        let mut head = format!(
            "GET {} HTTP/1.1\r\nHost: {}\r\nConnection: Upgrade\r\nUpgrade: websocket\r\nUser-Agent: {AGENT}\r\n",
            asked.path,
            api.address().name()
        );
        for name in [
            "Sec-WebSocket-Key",
            "Sec-WebSocket-Version",
            "Sec-WebSocket-Protocol",
        ] {
            if let Some(value) = asked.header(name) {
                head += &format!("{name}: {value}\r\n");
            }
        }
        if let Some(cookie) = api.cookie() {
            head += &format!("Cookie: {cookie}\r\n");
        }
        far.write_all(format!("{head}\r\n").as_bytes())?;
        far.flush()?;
        // Letter by letter: what follows the head belongs to the socket.
        let (mut answer, mut one) = (Vec::new(), [0]);
        while !answer.ends_with(b"\r\n\r\n") {
            if answer.len() > HEAD {
                return Err(io::ErrorKind::InvalidData.into());
            }
            far.read_exact(&mut one)?;
            answer.push(one[0]);
        }
        Ok((far, answer))
    }

    /// Carries what comes from either side to the other until one of them ends.
    fn carry(
        &self,
        page: &TcpStream,
        asked: &Question,
        far: socket::Stream,
        head: &[u8],
    ) -> io::Result<()> {
        let mut to_page = page.try_clone()?;
        to_page.write_all(head)?;
        if !head.starts_with(b"HTTP/1.1 101") {
            return Ok(());
        }
        let watched = far.tcp().try_clone()?;
        watched.set_read_timeout(None)?;
        let far = Arc::new(Mutex::new(far));
        let id = self.0.next.fetch_add(1, SeqCst);
        let relay = Relay {
            page: page.try_clone()?,
            far: watched.try_clone()?,
            path: asked.path.clone(),
            asked: None,
        };
        let (up, mut from_page, ends) = (far.clone(), page.try_clone()?, watched.try_clone()?);
        let own = self.clone();
        lock(&self.0.relays.0).insert(id, relay);
        let began = thread::Builder::new()
            .name("gate up".into())
            .spawn(move || {
                let mut part = vec![0; PART];
                while let Ok(read @ 1..) = from_page.read(&mut part) {
                    own.0.relays.asked(id);
                    let mut up = lock(&up);
                    if up
                        .write_all(&part[..read])
                        .and_then(|()| up.flush())
                        .is_err()
                    {
                        break;
                    }
                }
                let _ = ends.shutdown(Shutdown::Both);
            });
        let done = began.and_then(|_| self.hear(id, &watched, &far, &mut to_page));
        let _ = watched.shutdown(Shutdown::Both);
        lock(&self.0.relays.0).remove(&id);
        done
    }
    /// It waits without holding the stream, which the other side writes to, and takes what is there while it does.
    fn hear(
        &self,
        id: u64,
        watched: &TcpStream,
        far: &Mutex<socket::Stream>,
        to_page: &mut TcpStream,
    ) -> io::Result<()> {
        let mut part = vec![0; PART];
        while matches!(watched.peek(&mut [0]), Ok(1..)) {
            self.0.relays.answered(id);
            let mut got = vec![];
            let ended = {
                let mut far = lock(far);
                far.tcp().set_nonblocking(true)?;
                let ended = loop {
                    match far.read(&mut part) {
                        Ok(0) => break true,
                        Ok(read) => got.extend_from_slice(&part[..read]),
                        Err(error) if error.kind() == io::ErrorKind::WouldBlock => break false,
                        Err(_) => break true,
                    }
                };
                far.tcp().set_nonblocking(false)?;
                ended
            };
            to_page.write_all(&got)?;
            if ended {
                break;
            }
        }
        Ok(())
    }
}
