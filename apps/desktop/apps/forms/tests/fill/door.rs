//! Stands before a workspace that runs and answers some of its addresses itself, for what that workspace does not allow.

use serde_json::Value;
use std::{
    collections::HashMap,
    io::{Read, Write, copy},
    net::{Shutdown, TcpListener, TcpStream},
    sync::{Arc, Mutex, mpsc},
    thread,
};

struct Answer {
    status: u16,
    body: Value,
    held: Option<mpsc::Receiver<()>>,
}

#[derive(Default)]
struct Board {
    /// What is answered to a method and a path.
    answers: HashMap<String, Answer>,
    /// What was sent there last.
    asked: HashMap<String, Value>,
}
pub struct Door {
    address: String,
    board: Arc<Mutex<Board>>,
}

/// One request with everything that belongs to it, or what came of it before the line was closed.
fn request(stream: &mut TcpStream) -> Vec<u8> {
    let (mut all, mut part) = (vec![], [0; 8192]);
    loop {
        let read = stream.read(&mut part).unwrap_or(0);
        all.extend(&part[..read]);
        let end = all.windows(4).position(|four| four == b"\r\n\r\n");
        let whole = end.is_some_and(|end| {
            let head = String::from_utf8_lossy(&all[..end]).to_ascii_lowercase();
            let long = head.lines().find_map(|line| {
                let long = line.strip_prefix("content-length:")?;
                long.trim().parse::<usize>().ok()
            });
            match head.contains("transfer-encoding: chunked") {
                true => all.ends_with(b"0\r\n\r\n"),
                false => all.len() >= end + 4 + long.unwrap_or(0),
            }
        });
        if read == 0 || whole {
            return all;
        }
    }
}
/// What was sent, which may have come in pieces that each say how long they are.
fn sent(text: &str) -> Value {
    let (head, body) = text.split_once("\r\n\r\n").unwrap_or_default();
    let mut whole = body.to_owned();
    if head
        .to_ascii_lowercase()
        .contains("transfer-encoding: chunked")
    {
        whole.clear();
        let mut rest = body;
        while let Some((long, after)) = rest.split_once("\r\n") {
            let long = usize::from_str_radix(long.trim(), 16).unwrap_or(0);
            if long == 0 {
                break;
            }
            whole.push_str(&after[..long]);
            rest = &after[long + 2..];
        }
    }
    serde_json::from_str(&whole).unwrap_or_default()
}
/// One question a connection: what comes after it on the same one would go past the door. The live channel keeps its own.
fn once(all: &[u8]) -> Vec<u8> {
    let end = all.windows(4).position(|four| four == b"\r\n\r\n");
    let end = end.unwrap_or(all.len());
    let head = String::from_utf8_lossy(&all[..end]);
    if head.to_ascii_lowercase().contains("\r\nupgrade:") {
        return all.to_vec();
    }
    let kept = head
        .split("\r\n")
        .filter(|line| !line.to_ascii_lowercase().starts_with("connection:"));
    let kept: Vec<_> = kept.collect();
    let mut out = format!("{}\r\nConnection: close", kept.join("\r\n")).into_bytes();
    out.extend(&all[end..]);
    out
}
fn serve(mut stream: TcpStream, to: &str, board: &Mutex<Board>) {
    let all = request(&mut stream);
    let text = String::from_utf8_lossy(&all).into_owned();
    let line = text.lines().next().unwrap_or_default();
    let key: Vec<_> = line.split(' ').take(2).collect();
    let key = key.join(" ");
    let answer = {
        let mut board = board.lock().unwrap();
        board
            .answers
            .get_mut(&key)
            .map(|answer| (answer.status, answer.body.clone(), answer.held.take()))
    };
    if let Some((status, body, held)) = answer {
        board.lock().unwrap().asked.insert(key, sent(&text));
        if let Some(held) = held {
            let _ = held.recv();
        }
        let body = body.to_string();
        let head = format!(
            "HTTP/1.1 {status} Said\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        );
        stream.write_all((head + &body).as_bytes()).ok();
        return;
    }
    let Ok(mut there) = TcpStream::connect(to) else {
        return;
    };
    there.write_all(&once(&all)).ok();
    let (mut from, mut into) = (stream.try_clone().unwrap(), there.try_clone().unwrap());
    thread::spawn(move || {
        copy(&mut from, &mut into).ok();
        into.shutdown(Shutdown::Write).ok();
    });
    copy(&mut there, &mut stream).ok();
    stream.shutdown(Shutdown::Both).ok();
}

impl Door {
    pub fn before(workspace: &str) -> Self {
        let to = workspace.trim_start_matches("http://");
        let to = to.trim_end_matches('/').to_owned();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let board = Arc::<Mutex<Board>>::default();
        let shared = board.clone();
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let (to, board) = (to.clone(), shared.clone());
                thread::spawn(move || serve(stream, &to, &board));
            }
        });
        Self { address, board }
    }
    pub fn address(&self) -> &str {
        &self.address
    }
    pub fn answers(&self, what: &str, status: u16, answer: Value) {
        self.answers_after(what, status, answer, None);
    }
    /// Dropping the sender releases the first response without blocking unrelated requests.
    pub fn answers_after(
        &self,
        what: &str,
        status: u16,
        body: Value,
        held: Option<mpsc::Receiver<()>>,
    ) {
        self.board
            .lock()
            .unwrap()
            .answers
            .insert(what.to_owned(), Answer { status, body, held });
    }
    /// What was sent to an address last.
    pub fn asked(&self, what: &str) -> Value {
        let board = self.board.lock().unwrap();
        board.asked.get(what).cloned().expect(what)
    }
}
