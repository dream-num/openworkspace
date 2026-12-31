//! A workspace that says some things otherwise for one test: what an administrator turned on, or how an organization
//! looks. Nothing is changed for whoever else is in it, and what the client sends there is heard instead of done.

use ows_client::{Address, Api, Client};
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    io::{Read, Write},
    net::{Shutdown, TcpListener, TcpStream},
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    thread,
};

#[derive(Default)]
struct Otherwise {
    /// What each path answers, after its kind.
    answers: HashMap<String, (&'static str, Vec<u8>)>,
    heard: Vec<(String, Value)>,
}

pub struct Says {
    pub address: String,
    api: Api,
    otherwise: Arc<Mutex<Otherwise>>,
}

fn held(otherwise: &Mutex<Otherwise>) -> MutexGuard<'_, Otherwise> {
    otherwise.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Says {
    /// Listens beside the workspace, on a port that is written as long as its own, as [`super::Line`] does.
    pub fn to(workspace: &str, cookie: &str) -> Self {
        let address = Address::parse(workspace).expect("the workspace has an address");
        let api = Api::with_cookie(&Client::default(), address.unencrypted(), cookie, "en-US");
        let there = workspace.trim_start_matches("http://");
        let there = there.trim_end_matches('/').to_owned();
        let (host, port) = there.rsplit_once(':').expect("the workspace has a port");
        let port: u16 = port.parse().unwrap();
        // A stand-in workspace can be assigned a port at the very top of the range.
        let mut ports = if port > u16::MAX - 60 {
            port - 60..port - 10
        } else {
            port + 10..port + 60
        };
        let listener = ports.find_map(|port| TcpListener::bind((host, port)).ok());
        let listener = listener.expect("a port beside the workspace is free");
        let here = listener.local_addr().unwrap().to_string();
        assert_eq!(here.len(), there.len());
        let otherwise = Arc::<Mutex<Otherwise>>::default();
        let address = format!("http://{here}");
        let kept = otherwise.clone();
        thread::spawn(move || {
            for near in listener.incoming().flatten() {
                let (here, there, kept) = (here.clone(), there.clone(), kept.clone());
                thread::spawn(move || {
                    let _ = serve(near, &here, &there, &kept);
                });
            }
        });
        Self {
            address,
            api,
            otherwise,
        }
    }

    /// What the workspace itself answers, for a test that changes a part of it.
    pub fn ask(&self, capability: &str) -> Value {
        let answer = self.api.call_value(capability, &json!({}));
        answer.expect("the workspace answers")
    }

    /// What it says at a path from here on, or what the workspace says again.
    pub fn say(&self, path: &str, answer: Option<Value>) {
        let mut otherwise = held(&self.otherwise);
        match answer {
            Some(answer) => {
                let answer = answer.to_string().into_bytes();
                let answer = ("application/json", answer);
                otherwise.answers.insert(path.to_owned(), answer)
            }
            None => otherwise.answers.remove(path),
        };
    }
    /// A picture it has at a path.
    pub fn shows(&self, path: &str, png: Vec<u8>) {
        let mut otherwise = held(&self.otherwise);
        otherwise
            .answers
            .insert(path.to_owned(), ("image/png", png));
    }
    /// The same of a capability.
    pub fn answer(&self, capability: &str, answer: Value) {
        self.say(&capability_path(capability), Some(answer));
    }
    /// What the client sent to a capability that is answered here.
    pub fn heard(&self, capability: &str) -> Vec<Value> {
        let path = capability_path(capability);
        let otherwise = held(&self.otherwise);
        let heard = otherwise.heard.iter().filter(|(at, _)| *at == path);
        heard.map(|(_, sent)| sent.clone()).collect()
    }
}
fn capability_path(id: &str) -> String {
    format!("/workspace-api/capabilities/{id}")
}

/// A line, without its end.
fn line(from: &mut impl Read) -> std::io::Result<String> {
    let (mut line, mut one) = (vec![], [0]);
    while !line.ends_with(b"\r\n") && from.read(&mut one)? > 0 {
        line.push(one[0]);
    }
    Ok(String::from_utf8_lossy(&line).trim_end().to_owned())
}
/// What is sent in parts, each after its length: the client does not say beforehand how long it is in all.
fn in_parts(from: &mut impl Read) -> std::io::Result<Vec<u8>> {
    let mut sent = vec![];
    loop {
        let length = usize::from_str_radix(&line(from)?, 16).unwrap_or(0);
        let mut part = vec![0; length];
        from.read_exact(&mut part)?;
        line(from)?;
        if length == 0 {
            return Ok(sent);
        }
        sent.extend(part);
    }
}

/// One question. The connection ends with its answer, so that the next one is seen here too.
fn serve(
    mut near: TcpStream,
    here: &str,
    there: &str,
    otherwise: &Mutex<Otherwise>,
) -> std::io::Result<()> {
    let (mut head, mut one) = (vec![], [0]);
    while !head.ends_with(b"\r\n\r\n") {
        if near.read(&mut one)? == 0 {
            return Ok(());
        }
        head.push(one[0]);
    }
    let head = String::from_utf8_lossy(&head).replace(here, there);
    let path = head.split(' ').nth(1).unwrap_or_default();
    let path = path.split('?').next().unwrap_or_default().to_owned();
    let field = |name: &str| {
        let mut lines = head.lines().filter_map(|line| line.split_once(':'));
        let value = lines.find(|(field, _)| field.eq_ignore_ascii_case(name));
        value.map(|(_, value)| value.trim().to_owned())
    };
    let answer = held(otherwise).answers.get(&path).cloned();
    if let Some((kind, answer)) = answer {
        let sent = match field("content-length").and_then(|length| length.parse().ok()) {
            Some(length) => {
                let mut sent = vec![0; length];
                near.read_exact(&mut sent)?;
                sent
            }
            None if field("transfer-encoding").is_some() => in_parts(&mut near)?,
            None => vec![],
        };
        let sent = serde_json::from_slice(&sent).unwrap_or_default();
        held(otherwise).heard.push((path, sent));
        let head = "HTTP/1.1 200 OK\r\nconnection: close";
        let length = answer.len();
        write!(
            near,
            "{head}\r\ncontent-type: {kind}\r\ncontent-length: {length}\r\n\r\n"
        )?;
        near.write_all(&answer)?;
        return near.shutdown(Shutdown::Both);
    }
    let mut far = TcpStream::connect(there)?;
    // A line that stays open, for what happens in the workspace, is left as it is.
    if field("upgrade").is_some() {
        far.write_all(head.as_bytes())?;
    } else {
        let lines = head.trim_end().split("\r\n");
        let lines = lines.filter(|line| !line.to_lowercase().starts_with("connection:"));
        let lines: Vec<_> = lines.collect();
        write!(far, "{}\r\nconnection: close\r\n\r\n", lines.join("\r\n"))?;
    }
    let (mut from, mut to) = (near.try_clone()?, far.try_clone()?);
    thread::spawn(move || {
        let _ = std::io::copy(&mut from, &mut to);
        let _ = to.shutdown(Shutdown::Write);
    });
    std::io::copy(&mut far, &mut near)?;
    near.shutdown(Shutdown::Both)
}
