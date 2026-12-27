//! The workspace's tools for one task, offered to a program over the Model Context Protocol on this computer alone.
//!
//! The address has a secret in it and is there for as long as the task. The program holds nothing of the workspace: a
//! call goes out as [`Event::Call`], and the server runs it under the checks of the run it belongs to.

use crate::{Event, Tool, random};
use serde_json::{Value, json};
use std::{
    collections::{HashMap, VecDeque},
    io::{self, BufRead, BufReader, Write},
    net::{Ipv4Addr, Shutdown, TcpListener, TcpStream},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicUsize, Ordering},
        mpsc::{self, Sender},
    },
    time::{Duration, Instant},
};

/// How the tools are named to a program, before the tool's own name.
pub const NAME: &str = "workspace";
/// The versions of the protocol whose first request is answered in its own version.
const VERSIONS: &[&str] = &["2024-11-05", "2025-03-26", "2025-06-18", "2025-11-25"];
const MOST: usize = 4_000_000;
/// A program opens one or two connections. More of them are not a program at work.
const CONNECTIONS: usize = 16;
/// In this time a connection says the secret, or it is closed: anybody on this computer can open one.
const STRANGE: Duration = Duration::from_secs(5);

pub struct Served {
    pub address: String,
    shared: Arc<Shared>,
}

struct Shared {
    /// The name the program knows, and the tool. Not every program takes a name with a dot.
    tools: Vec<(String, Tool)>,
    host: String,
    path: String,
    events: Sender<Event>,
    waiting: Mutex<HashMap<String, Sender<(String, bool)>>>,
    /// The connections that did not say the secret yet, the oldest first.
    strange: Mutex<VecDeque<(u64, TcpStream)>>,
    /// How many did.
    open: AtomicUsize,
    over: AtomicBool,
}

impl Served {
    pub fn start(tools: Vec<Tool>, events: Sender<Event>) -> io::Result<Self> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
        let host = listener.local_addr()?.to_string();
        let path = format!("/{}", random());
        let shared = Arc::new(Shared {
            tools: named(tools),
            host: host.clone(),
            path: path.clone(),
            events,
            waiting: Mutex::default(),
            strange: Mutex::default(),
            open: AtomicUsize::new(0),
            over: AtomicBool::new(false),
        });
        let served = shared.clone();
        std::thread::spawn(move || {
            for (id, stream) in (0..).zip(listener.incoming()) {
                if served.over.load(Ordering::Acquire) {
                    break;
                }
                let Ok(stream) = stream else { continue };
                let Ok(other) = stream.try_clone() else {
                    continue;
                };
                let mut strange = served.strange.lock().unwrap();
                strange.push_back((id, other));
                // Whoever takes all the places loses them, and not the program that comes after.
                if strange.len() > CONNECTIONS {
                    let oldest = strange.pop_front();
                    let _ = oldest.map(|(_, oldest)| oldest.shutdown(Shutdown::Both));
                }
                drop(strange);
                let shared = served.clone();
                std::thread::spawn(move || {
                    let mut guest = Guest {
                        id,
                        shared: &shared,
                        until: Some(Instant::now() + STRANGE),
                    };
                    let _ = guest.serve(stream);
                });
            }
        });
        Ok(Self {
            address: format!("http://{host}{path}"),
            shared,
        })
    }

    pub fn result(&self, id: &str, text: String, is_error: bool) {
        let waiting = self.shared.waiting.lock().unwrap().remove(id);
        if let Some(waiting) = waiting {
            let _ = waiting.send((text, is_error));
        }
    }

    /// Whether the program waits for a tool, and not the other way round.
    pub fn waiting(&self) -> Box<dyn Fn() -> bool + Send> {
        let shared = self.shared.clone();
        Box::new(move || !shared.waiting.lock().unwrap().is_empty())
    }
}

impl Drop for Served {
    fn drop(&mut self) {
        self.shared.over.store(true, Ordering::Release);
        self.shared.waiting.lock().unwrap().clear();
        // The listener wakes with a connection, and sees that it is over.
        let _ = TcpStream::connect(&self.shared.host);
    }
}

fn named(tools: Vec<Tool>) -> Vec<(String, Tool)> {
    let mut named: Vec<(String, Tool)> = vec![];
    for tool in tools {
        let plain = |letter: char| letter.is_ascii_alphanumeric() || matches!(letter, '_' | '-');
        let mut name: String = tool
            .name
            .chars()
            .map(|letter| if plain(letter) { letter } else { '_' })
            .take(48)
            .collect();
        while named.iter().any(|(known, _)| *known == name) {
            name.push('_');
        }
        named.push((name, tool));
    }
    named
}

struct Request {
    method: String,
    path: String,
    host: String,
    /// Only a page says where it comes from, and no page has business here.
    from_page: bool,
    body: Vec<u8>,
}

/// A connection, which is strange until it says the secret.
struct Guest<'a> {
    id: u64,
    shared: &'a Shared,
    /// Until when it has time for that.
    until: Option<Instant>,
}

impl Drop for Guest<'_> {
    fn drop(&mut self) {
        match self.until {
            Some(_) => self.leaves(),
            None => {
                self.shared.open.fetch_sub(1, Ordering::AcqRel);
            }
        }
    }
}

impl Guest<'_> {
    fn leaves(&self) {
        let mut strange = self.shared.strange.lock().unwrap();
        strange.retain(|(id, _)| *id != self.id);
    }

    fn serve(&mut self, stream: TcpStream) -> io::Result<()> {
        stream.set_read_timeout(Some(Duration::from_millis(500)))?;
        stream.set_nodelay(true)?;
        let mut to = stream.try_clone()?;
        let mut from = BufReader::new(stream);
        while let Some(request) = self.read(&mut from)? {
            let (status, answer) = self.shared.answer(&request);
            let body = answer.map(|answer| answer.to_string()).unwrap_or_default();
            let length = body.len();
            // In one piece, and not a packet for each part of it.
            let said = format!(
                "HTTP/1.1 {status}\r\ncontent-type: application/json\r\ncontent-length: {length}\r\n\r\n{body}"
            );
            to.write_all(said.as_bytes())?;
        }
        Ok(())
    }

    /// What comes next, which may take its time: for as long as the task goes on, once the secret was said.
    fn next<'b>(&self, from: &'b mut BufReader<TcpStream>) -> io::Result<&'b [u8]> {
        loop {
            let is_late = self.until.is_some_and(|until| Instant::now() > until);
            if is_late || self.shared.over.load(Ordering::Acquire) {
                return Err(io::ErrorKind::TimedOut.into());
            }
            match from.fill_buf() {
                Ok(_) => return Ok(from.buffer()),
                Err(error) => match error.kind() {
                    io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut => {}
                    _ => return Err(error),
                },
            }
        }
    }

    fn read(&mut self, from: &mut BufReader<TcpStream>) -> io::Result<Option<Request>> {
        let wrong = || io::Error::from(io::ErrorKind::InvalidData);
        let mut head = Vec::new();
        while !head.ends_with(b"\r\n\r\n") {
            let more = self.next(from)?;
            if more.is_empty() {
                return Ok(None);
            }
            let line = more.iter().position(|letter| *letter == b'\n');
            let length = line.map_or(more.len(), |line| line + 1);
            head.extend_from_slice(&more[..length]);
            from.consume(length);
            if head.len() > 32_768 {
                return Err(wrong());
            }
        }
        let head = String::from_utf8(head).map_err(|_| wrong())?;
        let mut lines = head.lines();
        let mut first = lines.next().ok_or_else(wrong)?.split(' ');
        let (method, path) = (first.next(), first.next());
        let mut request = Request {
            method: method.ok_or_else(wrong)?.to_owned(),
            path: path.ok_or_else(wrong)?.to_owned(),
            host: String::new(),
            from_page: false,
            body: vec![],
        };
        let mut length = 0;
        for (name, value) in lines.filter_map(|line| line.split_once(':')) {
            let value = value.trim();
            match name.to_ascii_lowercase().as_str() {
                "host" => request.host = value.to_owned(),
                "origin" => request.from_page = true,
                "transfer-encoding" => return Err(wrong()),
                "content-length" => length = value.parse().map_err(|_| wrong())?,
                _ => {}
            }
        }
        if length > MOST {
            return Err(wrong());
        }
        if self.until.is_some() && self.shared.knows(&request) {
            if self.shared.open.fetch_add(1, Ordering::AcqRel) >= CONNECTIONS {
                self.shared.open.fetch_sub(1, Ordering::AcqRel);
                return Err(wrong());
            }
            self.leaves();
            self.until = None;
        }
        while request.body.len() < length {
            let more = self.next(from)?;
            if more.is_empty() {
                return Err(wrong());
            }
            let read = more.len().min(length - request.body.len());
            request.body.extend_from_slice(&more[..read]);
            from.consume(read);
        }
        Ok(Some(request))
    }
}

impl Shared {
    /// Whether it comes from the program: it knows the secret, and is no page.
    fn knows(&self, request: &Request) -> bool {
        request.host == self.host && !request.from_page && request.path == self.path
    }

    fn answer(&self, request: &Request) -> (&'static str, Option<Value>) {
        if !self.knows(request) {
            return ("404 Not Found", None);
        }
        match request.method.as_str() {
            "POST" => {}
            // It opens no stream of its own and keeps no session to end.
            "DELETE" => return ("200 OK", None),
            _ => return ("405 Method Not Allowed", None),
        }
        let Ok(asked) = serde_json::from_slice::<Value>(&request.body) else {
            return ("400 Bad Request", None);
        };
        let Some(id) = asked.get("id").filter(|id| !id.is_null()) else {
            return ("202 Accepted", None);
        };
        let params = &asked["params"];
        let result = match asked["method"].as_str() {
            Some("initialize") => Ok(json!({
                "protocolVersion": params["protocolVersion"].as_str()
                    .filter(|version| VERSIONS.contains(version)).unwrap_or("2025-06-18"),
                "capabilities": { "tools": {} },
                "serverInfo": { "name": NAME, "title": "Open Workspace", "version": env!("CARGO_PKG_VERSION") },
            })),
            Some("ping") => Ok(json!({})),
            Some("tools/list") => Ok(json!({ "tools": self.list() })),
            Some("tools/call") => self.call(params),
            _ => Err((-32601, "There is no such method.")),
        };
        let answer = match result {
            Ok(result) => json!({ "jsonrpc": "2.0", "id": id, "result": result }),
            Err((code, message)) => {
                json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
            }
        };
        ("200 OK", Some(answer))
    }

    fn list(&self) -> Vec<Value> {
        let tools = self.tools.iter();
        tools
            .map(|(name, tool)| {
                json!({
                    "name": name, "description": tool.description, "inputSchema": tool.input,
                    "annotations": { "title": tool.name, "readOnlyHint": tool.read_only, "openWorldHint": false },
                })
            })
            .collect()
    }

    fn call(&self, params: &Value) -> Result<Value, (i32, &'static str)> {
        let name = params["name"].as_str().unwrap_or_default();
        let (_, tool) = self
            .tools
            .iter()
            .find(|(known, _)| known == name)
            .ok_or((-32602, "There is no such tool."))?;
        let id = random();
        let (tell, heard) = mpsc::channel();
        {
            let mut waiting = self.waiting.lock().unwrap();
            if self.over.load(Ordering::Acquire) {
                return Err((-32603, "The task is over."));
            }
            waiting.insert(id.clone(), tell);
        }
        let input = match &params["arguments"] {
            Value::Null => json!({}),
            given => given.clone(),
        };
        let tool = tool.name.clone();
        let _ = self.events.send(Event::Call { id, tool, input });
        let (text, is_error) = heard.recv().map_err(|_| (-32603, "The task is over."))?;
        Ok(json!({ "content": [{ "type": "text", "text": text }], "isError": is_error }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;

    fn tool(name: &str) -> Tool {
        Tool {
            name: name.into(),
            description: "Does it".into(),
            input: json!({ "type": "object" }),
            read_only: true,
        }
    }

    fn ask(served: &Served, head: &str, body: &Value) -> (String, Value) {
        let mut stream = TcpStream::connect(&served.shared.host).unwrap();
        let body = body.to_string();
        write!(stream, "{head}content-length: {}\r\n\r\n{body}", body.len()).unwrap();
        stream.shutdown(std::net::Shutdown::Write).unwrap();
        let mut said = String::new();
        stream.read_to_string(&mut said).unwrap();
        let (head, body) = said.split_once("\r\n\r\n").unwrap();
        let status = head.lines().next().unwrap().to_owned();
        (status, serde_json::from_str(body).unwrap_or_default())
    }
    fn post(served: &Served, body: &Value) -> (String, Value) {
        let head = format!(
            "POST {} HTTP/1.1\r\nHost: {}\r\n",
            served.shared.path, served.shared.host
        );
        ask(served, &head, body)
    }
    fn request(method: &str, params: Value) -> Value {
        json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params })
    }

    #[test]
    fn a_program_lists_the_tools_and_a_call_waits_for_the_workspace() {
        let (events, heard) = mpsc::channel();
        let served = Arc::new(
            Served::start(
                vec![tool("drive.file.search"), tool("drive_file_search")],
                events,
            )
            .unwrap(),
        );
        let (status, answer) = post(
            &served,
            &request("initialize", json!({ "protocolVersion": "2025-03-26" })),
        );
        assert_eq!(status, "HTTP/1.1 200 OK");
        assert_eq!(answer["result"]["protocolVersion"], "2025-03-26");
        let (_, answer) = post(
            &served,
            &request("initialize", json!({ "protocolVersion": "9" })),
        );
        assert_eq!(answer["result"]["protocolVersion"], "2025-06-18");
        let note = json!({ "jsonrpc": "2.0", "method": "notifications/initialized" });
        assert_eq!(post(&served, &note).0, "HTTP/1.1 202 Accepted");

        let (_, answer) = post(&served, &request("tools/list", json!({})));
        let names = answer["result"]["tools"].as_array().unwrap();
        assert_eq!(names[0]["name"], "drive_file_search");
        assert_eq!(names[1]["name"], "drive_file_search_");

        let calling = served.clone();
        let call = std::thread::spawn(move || {
            let params = json!({ "name": "drive_file_search", "arguments": { "q": "plan" } });
            post(&calling, &request("tools/call", params)).1
        });
        let Event::Call { id, tool, input } = heard.recv().unwrap() else {
            panic!("a call")
        };
        assert_eq!(
            (tool.as_str(), &input),
            ("drive.file.search", &json!({ "q": "plan" }))
        );
        assert!((served.waiting())());
        served.result(&id, "Three files".into(), false);
        let answer = call.join().unwrap();
        assert_eq!(answer["result"]["content"][0]["text"], "Three files");
        assert!(!(served.waiting())());

        let (_, answer) = post(&served, &request("tools/call", json!({ "name": "other" })));
        assert_eq!(answer["error"]["code"], -32602);
        let (_, answer) = post(&served, &request("server/discover", json!({})));
        assert_eq!(answer["error"]["code"], -32601);
    }

    #[test]
    fn nobody_else_on_this_computer_is_answered() {
        let served = Served::start(vec![tool("one")], mpsc::channel().0).unwrap();
        let (path, host) = (&served.shared.path, &served.shared.host);
        let list = request("tools/list", json!({}));
        for head in [
            format!("POST /mcp HTTP/1.1\r\nHost: {host}\r\n"),
            // A page that made its own name lead here says that name.
            format!("POST {path} HTTP/1.1\r\nHost: evil.example\r\n"),
            format!("POST {path} HTTP/1.1\r\nHost: {host}\r\nOrigin: https://evil.example\r\n"),
        ] {
            assert_eq!(ask(&served, &head, &list).0, "HTTP/1.1 404 Not Found");
        }
        let get = format!("GET {path} HTTP/1.1\r\nHost: {host}\r\n");
        assert!(ask(&served, &get, &list).0.contains("405"));
    }

    #[test]
    fn who_does_not_know_the_secret_holds_no_place() {
        let served = Served::start(vec![tool("one")], mpsc::channel().0).unwrap();
        let connect = || {
            let stream = TcpStream::connect(&served.shared.host).unwrap();
            let limit = Some(Duration::from_secs(2));
            stream.set_read_timeout(limit).unwrap();
            stream
        };
        // More than there are places, silent all of them but one, which says a letter at a time.
        let mut others: Vec<_> = (0..CONNECTIONS + 4).map(|_| connect()).collect();
        let mut slow = connect();
        let since = Instant::now();
        let mut kept = connect();
        let line = request("tools/list", json!({})).to_string();
        let (path, host) = (&served.shared.path, &served.shared.host);
        let length = line.len();
        let line = format!(
            "POST {path} HTTP/1.1\r\nHost: {host}\r\ncontent-length: {length}\r\n\r\n{line}"
        );
        let asks = |stream: &mut TcpStream| {
            stream.write_all(line.as_bytes()).unwrap();
            let mut said = [0; 4096];
            let read = stream.read(&mut said).unwrap();
            assert!(said[..read].starts_with(b"HTTP/1.1 200 OK"));
        };
        asks(&mut kept);
        while since.elapsed() < STRANGE + Duration::from_secs(1) {
            let _ = slow.write_all(b"P");
            std::thread::sleep(Duration::from_millis(100));
        }
        others.push(slow);
        for mut other in others {
            // Closed is the end, or an error where something was on its way.
            match other.read(&mut [0; 16]) {
                Ok(read) => assert_eq!(read, 0),
                Err(error) => assert!(!matches!(
                    error.kind(),
                    io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                )),
            }
        }
        assert!(served.shared.strange.lock().unwrap().is_empty());
        // The program's own has all the time.
        asks(&mut kept);
    }

    #[test]
    fn a_call_ends_with_the_task() {
        let (events, heard) = mpsc::channel();
        let served = Served::start(vec![tool("one")], events).unwrap();
        let (host, path) = (served.shared.host.clone(), served.shared.path.clone());
        let call = std::thread::spawn(move || {
            let mut stream = TcpStream::connect(&host).unwrap();
            let body = request("tools/call", json!({ "name": "one" })).to_string();
            let length = body.len();
            write!(
                stream,
                "POST {path} HTTP/1.1\r\nHost: {host}\r\ncontent-length: {length}\r\n\r\n{body}"
            )
            .unwrap();
            stream.shutdown(std::net::Shutdown::Write).unwrap();
            let mut said = String::new();
            stream.read_to_string(&mut said).unwrap();
            said
        });
        assert!(matches!(heard.recv().unwrap(), Event::Call { .. }));
        drop(served);
        assert!(call.join().unwrap().contains("The task is over."));
    }
}
