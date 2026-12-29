//! A gate between the client and the workspace: it holds answers back, refuses one capability, or closes altogether.

use std::{
    io::{Read, Write, copy},
    net::{Shutdown, TcpListener, TcpStream},
    sync::{Arc, Mutex},
    thread,
    time::Duration,
};

#[derive(Default)]
struct Rules {
    /// Whether nobody gets through, and the connections that were open then.
    closed: bool,
    open: Vec<TcpStream>,
    /// The capabilities that are refused, and the ones that wait.
    refused: Vec<&'static str>,
    held: Vec<&'static str>,
    /// What was asked, by the ids of the capabilities.
    asked: Vec<String>,
}

pub struct Gate {
    pub address: String,
    rules: Arc<Mutex<Rules>>,
}

impl Gate {
    /// `to` is the workspace's address.
    pub fn to(to: &str) -> Self {
        let to = to.trim_start_matches("http://").trim_end_matches('/');
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let rules = Arc::<Mutex<Rules>>::default();
        let (to, kept) = (to.to_owned(), rules.clone());
        thread::spawn(move || {
            for near in listener.incoming().flatten() {
                let (to, rules) = (to.clone(), kept.clone());
                thread::spawn(move || pass(near, &to, &rules));
            }
        });
        Self { address, rules }
    }
    fn rule<T>(&self, change: impl FnOnce(&mut Rules) -> T) -> T {
        change(&mut self.rules.lock().unwrap())
    }
    pub fn close(&self) {
        self.rule(|rules| {
            rules.closed = true;
            for end in rules.open.drain(..) {
                let _ = end.shutdown(Shutdown::Both);
            }
        });
    }
    pub fn refuse(&self, capabilities: &[&'static str]) {
        self.rule(|rules| rules.refused = capabilities.to_vec());
    }
    pub fn hold(&self, capabilities: &[&'static str]) {
        self.rule(|rules| rules.held = capabilities.to_vec());
    }
    pub fn open(&self) {
        self.rule(|rules| {
            rules.closed = false;
            rules.refused.clear();
            rules.held.clear();
        });
    }
    /// How often a capability was asked for since the last time.
    pub fn asked(&self, capability: &str) -> usize {
        self.rule(|rules| {
            let before = rules.asked.len();
            rules.asked.retain(|asked| asked != capability);
            before - rules.asked.len()
        })
    }
}

/// One request and its answer, or a connection that stays open for what the workspace tells.
fn pass(mut near: TcpStream, to: &str, rules: &Mutex<Rules>) {
    let Some((head, rest)) = head_of(&mut near) else {
        return;
    };
    let path = head.split(' ').nth(1).unwrap_or_default();
    let capability = path.strip_prefix("/workspace-api/capabilities/");
    let capability = capability.unwrap_or_default().to_owned();
    let refused = {
        let mut rules = rules.lock().unwrap();
        if rules.closed {
            return;
        }
        rules.asked.push(capability.clone());
        rules.refused.contains(&capability.as_str())
    };
    let small = head.to_ascii_lowercase();
    let stays = small.contains("upgrade: websocket");
    let mut body = rest;
    if !stays {
        read_body(&mut near, &small, &mut body);
    }
    if refused {
        let said = r#"{"error":{"code":"unavailable","message":"This part of the workspace is resting."}}"#;
        let length = said.len();
        let head = "HTTP/1.1 503 Service Unavailable\r\nContent-Type: application/json\r\nConnection: close";
        let _ = write!(near, "{head}\r\nContent-Length: {length}\r\n\r\n{said}");
        return;
    }
    while (rules.lock().unwrap().held).contains(&capability.as_str()) {
        thread::sleep(Duration::from_millis(10));
    }
    let Ok(mut far) = TcpStream::connect(to) else {
        return;
    };
    let ends = [&near, &far].map(|end| end.try_clone().unwrap());
    rules.lock().unwrap().open.extend(ends);
    // One connection for each request: the next one meets the rules anew.
    let head = if stays {
        head
    } else {
        let lines = head.trim_end().split("\r\n");
        let lines = lines.filter(|line| !line.to_ascii_lowercase().starts_with("connection:"));
        let lines: Vec<_> = lines.chain(["Connection: close", "", ""]).collect();
        lines.join("\r\n")
    };
    let _ = far.write_all(head.as_bytes());
    let _ = far.write_all(&body);
    if stays {
        let mut ends = (near.try_clone().unwrap(), far.try_clone().unwrap());
        thread::spawn(move || copy(&mut ends.0, &mut ends.1));
    }
    let _ = copy(&mut far, &mut near);
    let _ = near.shutdown(Shutdown::Both);
}
/// The first lines of a request, and what came of its body with them.
fn head_of(near: &mut TcpStream) -> Option<(String, Vec<u8>)> {
    let (mut read, mut part) = (vec![], [0; 4096]);
    loop {
        let length = near.read(&mut part).ok().filter(|length| *length > 0)?;
        read.extend_from_slice(&part[..length]);
        if let Some(end) = read.windows(4).position(|four| four == b"\r\n\r\n") {
            let body = read.split_off(end + 4);
            return Some((String::from_utf8_lossy(&read).into_owned(), body));
        }
    }
}
fn read_body(near: &mut TcpStream, head: &str, body: &mut Vec<u8>) {
    let length = head.lines().find_map(|line| {
        let length = line.strip_prefix("content-length:")?;
        length.trim().parse::<usize>().ok()
    });
    let chunked = head.contains("transfer-encoding: chunked");
    let mut part = [0; 4096];
    let is_whole = |body: &[u8]| match length {
        Some(length) => body.len() >= length,
        None => !chunked || body.ends_with(b"0\r\n\r\n"),
    };
    while !is_whole(body) {
        match near.read(&mut part) {
            Ok(length @ 1..) => body.extend_from_slice(&part[..length]),
            _ => return,
        }
    }
}
