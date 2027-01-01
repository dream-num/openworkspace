//! The gate between a page and a workspace that can go away.

use super::*;
use crate::{Client, Store, socket::Stream};
use serde_json::{Value, json};
use std::{io::Write, time::Instant};
use tungstenite::{Message, WebSocket, client::IntoClientRequest};

const ACCOUNT: &str = "http://work a org";

type Answers = dyn Fn(&str, &str) -> (u16, &'static str, String) + Send + Sync;
/// A workspace that answers by what it is asked, and notes it.
struct Fake {
    port: u16,
    asked: Arc<Mutex<Vec<String>>>,
    away: Arc<AtomicBool>,
    open: Arc<Mutex<Vec<TcpStream>>>,
}
impl Fake {
    fn new(answers: Box<Answers>) -> Self {
        Self::binary(move |what, body| {
            let (status, headers, text) = answers(what, body);
            (status, headers, text.into_bytes())
        })
    }
    fn binary(
        answers: impl Fn(&str, &str) -> (u16, &'static str, Vec<u8>) + Send + Sync + 'static,
    ) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let fake = Self {
            port: listener.local_addr().unwrap().port(),
            asked: Arc::default(),
            away: Arc::default(),
            open: Arc::default(),
        };
        let (asked, away, answers) = (fake.asked.clone(), fake.away.clone(), Arc::new(answers));
        let open = fake.open.clone();
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let (asked, answers) = (asked.clone(), answers.clone());
                if away.load(SeqCst) {
                    continue;
                }
                open.lock().unwrap().push(stream.try_clone().unwrap());
                thread::spawn(move || {
                    let mut line = BufReader::new(stream.try_clone().unwrap());
                    while let Ok(Some(one)) = Question::read(&mut line) {
                        if one.header("Upgrade").is_some() {
                            asked.lock().unwrap().push(format!("socket {}", one.path));
                            return echo(&stream, &one);
                        }
                        let what = format!("{} {}", one.method, one.path);
                        let body = String::from_utf8_lossy(&one.body).into_owned();
                        let (status, headers, body) = match one.path.as_str() {
                            "/workspace-api/server" => (200, "", b"{}".to_vec()),
                            _ => {
                                asked.lock().unwrap().push(what.clone());
                                answers(&what, &body)
                            }
                        };
                        let head = format!("HTTP/1.1 {status} x\r\n{headers}");
                        let length = body.len();
                        let mut bytes =
                            format!("{head}Content-Length: {length}\r\n\r\n").into_bytes();
                        bytes.extend_from_slice(&body);
                        if { &stream }.write_all(&bytes).is_err() {
                            return;
                        }
                    }
                });
            }
        });
        fake
    }
    fn gate(&self, store: &Store) -> Gate {
        let address = Address::parse(&format!("http://127.0.0.1:{}", self.port)).unwrap();
        let api = Api::with_cookie(&Client::default(), address, "ow_session=secret", "en-US");
        let kept = Kept::new(store.clone(), ACCOUNT.into(), || {});
        Gate::open(&api.keeping(kept), None).unwrap()
    }
    /// What it was asked since the last time.
    fn asked(&self) -> Vec<String> {
        std::mem::take(&mut self.asked.lock().unwrap())
    }
    fn goes_away(&self) {
        self.away.store(true, SeqCst);
        for stream in self.open.lock().unwrap().drain(..) {
            let _ = stream.shutdown(Shutdown::Both);
        }
    }
    fn comes_back(&self) {
        self.away.store(false, SeqCst);
    }
}
fn echo(stream: &TcpStream, asked: &Question) {
    let key = asked.header("Sec-WebSocket-Key").unwrap();
    let accept = tungstenite::handshake::derive_accept_key(key.as_bytes());
    let cookie = asked.header("Cookie").unwrap_or_default();
    let head = format!(
        "HTTP/1.1 101 x\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {accept}\r\nX-Cookie: {cookie}\r\n\r\n"
    );
    { stream }.write_all(head.as_bytes()).unwrap();
    let role = tungstenite::protocol::Role::Server;
    let mut socket = WebSocket::from_raw_socket(stream.try_clone().unwrap(), role, None);
    while let Ok(message) = socket.read() {
        if message.is_text() && socket.send(message).is_err() {
            return;
        }
    }
}

/// A page of the client.
struct Page<'a>(&'a Gate, String);
impl Page<'_> {
    fn bytes_as(&self, method: &str, path: &str, headers: &str, body: &str) -> Vec<u8> {
        let stream = TcpStream::connect(("127.0.0.1", self.0.port())).unwrap();
        let length = body.len();
        write!(
            &stream,
            "{method} {path} HTTP/1.1\r\n{headers}Content-Length: {length}\r\n\r\n{body}"
        )
        .unwrap();
        let _ = stream.shutdown(Shutdown::Write);
        let mut text = Vec::new();
        let _ = { &stream }.read_to_end(&mut text);
        text
    }
    fn ask_as(&self, method: &str, path: &str, headers: &str, body: &str) -> (u16, String) {
        let bytes = self.bytes_as(method, path, headers, body);
        let text = String::from_utf8_lossy(&bytes).into_owned();
        let Some((head, body)) = text.split_once("\r\n\r\n") else {
            return (0, text);
        };
        (head[9..12].parse().unwrap(), body.to_owned())
    }
    fn headers(&self) -> String {
        let cookie = self.0.cookie();
        let word = cookie.header().split(';').next().unwrap().to_owned();
        let here = self.0.address().to_string();
        let host = here.trim_start_matches("http://").trim_end_matches('/');
        let of = format!("Referer: http://{host}/?client={}\r\n", self.1);
        format!("Host: {host}\r\nCookie: a=b; {word}\r\n{of}")
    }
    fn get(&self, path: &str) -> (u16, String) {
        self.ask_as("GET", path, &self.headers(), "")
    }
    fn line(&self) -> WebSocket<Stream> {
        self.socket(&format!("/client/line?client={}", self.1))
    }
    fn socket(&self, path: &str) -> WebSocket<Stream> {
        let stream = TcpStream::connect(("127.0.0.1", self.0.port())).unwrap();
        let address = format!("ws://127.0.0.1:{}{path}", self.0.port());
        let mut request = address.into_client_request().unwrap();
        let cookie = self.0.cookie();
        let word = cookie.header().split(';').next().unwrap();
        request
            .headers_mut()
            .insert("Cookie", word.parse().unwrap());
        tungstenite::client(request, Stream::Plain(stream))
            .unwrap()
            .0
    }
}
fn say(line: &mut WebSocket<Stream>, said: Value) -> Value {
    line.send(Message::text(said.to_string())).unwrap();
    let answer: Value = serde_json::from_str(line.read().unwrap().to_text().unwrap()).unwrap();
    assert_eq!(answer["n"], said["n"]);
    answer
}
fn until(what: &str, mut done: impl FnMut() -> bool) {
    let began = Instant::now();
    while !done() {
        assert!(began.elapsed() < Duration::from_secs(20), "{what}");
        thread::sleep(Duration::from_millis(20));
    }
}
fn page(gate: &Gate) -> Page<'_> {
    Page(gate, "one".into())
}

#[test]
fn only_a_page_of_the_client_is_let_in() {
    let fake = Fake::new(Box::new(|_, _| (200, "", "yes".into())));
    let gate = fake.gate(&Store::in_memory());
    let page = page(&gate);
    let good = page.headers();
    let ask = |headers: &str| page.ask_as("GET", "/x", headers, "").0;
    assert_eq!(ask(&good), 200);
    assert_eq!(
        ask(&format!(
            "{good}Origin: http://127.0.0.1:{}\r\n",
            gate.port()
        )),
        200
    );
    for wrong in [
        // Another program of this computer, and a page of the person's browser.
        format!("Host: 127.0.0.1:{}\r\n", gate.port()),
        format!("{good}Origin: https://elsewhere.example\r\n"),
        format!("{good}Origin: null\r\n"),
        good.replace("Host: 127.0.0.1", "Host: elsewhere.example"),
        good.replace(&gate.0.key, &random::<32>()),
    ] {
        assert_eq!(ask(&wrong), 403, "{wrong}");
    }
    assert_eq!(page.ask_as("GET", "//elsewhere.example/x", &good, "").0, 0);
    gate.close();
    let port = gate.port();
    until("the port is free", || {
        TcpStream::connect(("127.0.0.1", port)).is_err()
    });
}

#[test]
fn only_the_entry_page_overrides_the_web_views_accept_encoding() {
    use crate::testing::{answer, workspace};
    let (address, asked) = workspace(vec![
        answer("200 OK", "", "<head>editor"),
        answer("200 OK", "", "script"),
        answer("200 OK", "Content-Encoding: gzip\r\n", "broken"),
    ]);
    let api = Api::new(&Client::default(), address, None, "en-US");
    let kept = Kept::new(Store::in_memory(), ACCOUNT.into(), || {});
    let gate = Gate::open(&api.keeping(kept), None).unwrap();
    let one = page(&gate);
    let headers = format!("{}Accept-Encoding: gzip, deflate, br\r\n", one.headers());
    let get = |path| one.ask_as("GET", path, &headers, "");
    let entry = get("/?pack=google&client=one");
    assert_eq!(entry.0, 200);
    assert!(entry.1.contains("open-workspace-client"));
    assert_eq!(get("/assets/editor.js").1, "script");
    // Even a proxy that ignores identity must not poison the last good copy.
    assert_eq!(get("/?client=one"), entry);
    for encoding in ["identity", "gzip, deflate, br", "identity"] {
        let request = asked
            .recv_timeout(Duration::from_secs(2))
            .unwrap()
            .to_lowercase();
        assert_eq!(request.matches("accept-encoding:").count(), 1);
        assert!(request.contains(&format!("accept-encoding: {encoding}\r\n")));
    }
    gate.close();
}

fn gzip(bytes: &[u8]) -> Vec<u8> {
    use flate2::{Compression, read::GzEncoder};
    let mut gzip = Vec::new();
    GzEncoder::new(bytes, Compression::fast())
        .read_to_end(&mut gzip)
        .unwrap();
    gzip
}

#[test]
fn compressed_editor_pages_from_older_clients_open_offline() {
    let fake = Fake::new(Box::new(|_, _| (503, "", String::new())));
    let gate = fake.gate(&Store::in_memory());
    fake.goes_away();
    let gzip = gzip(b"<head>editor");
    // The same small page in a Brotli stream with an uncompressed block.
    let br = b"\x8b\x05\x80<head>editor\x03".to_vec();
    let keep = Keep::Page("page /".into(), false);
    for (encoding, bytes) in [("gzip", gzip), ("br", br)] {
        gate.keep_reply(
            &keep,
            &Reply {
                status: 200,
                headers: vec![("Content-Encoding".into(), encoding.into())],
                body: Content::Whole(bytes),
            },
        );
        let reply = gate.kept_reply(&keep).unwrap();
        assert!(reply.header("Content-Encoding").is_none());
        let meta = format!(
            "<head><meta name=\"open-workspace-client\" content=\"{}\">editor",
            gate.0.api.address()
        );
        assert_eq!(page(&gate).get("/?client=one"), (200, meta));
    }
    gate.close();
}

#[test]
fn a_drive_xlsx_reopens_offline_with_its_original_bytes() {
    const XLSX: &[u8] = include_bytes!("../../../../../tests/fixtures/prices.xlsx");
    const FILE: &str = "/workspace-api/files/prices";
    const CONTENT: &str = "/workspace-api/files/prices/content";
    const META: &str = r#"{"id":"prices","kind":"upload","name":"prices.xlsx"}"#;
    let fake = Fake::binary(|what, _| match what {
        "GET /?pack=google&client=one" => {
            (200, "Content-Encoding: gzip\r\n", gzip(b"<head>editor"))
        }
        "GET /workspace-api/files/prices" => {
            (200, "Content-Encoding: gzip\r\n", gzip(META.as_bytes()))
        }
        "GET /workspace-api/files/prices/content" => (
            200,
            "X-Content-Kind: bytes\r\nX-Content-May-Keep: 1\r\nContent-Type: application/vnd.openxmlformats-officedocument.spreadsheetml.sheet\r\n",
            XLSX.to_vec(),
        ),
        _ => (404, "", vec![]),
    });
    let store = Store::in_memory();
    let gate = fake.gate(&store);
    let one = page(&gate);
    let headers = format!("{}Accept-Encoding: gzip, deflate, br\r\n", one.headers());
    let open = || {
        let entry = one.ask_as("GET", "/?pack=google&client=one", &headers, "");
        assert_eq!(entry.0, 200);
        assert!(entry.1.contains("open-workspace-client"));
        let bytes = one.bytes_as("GET", CONTENT, &headers, "");
        let at = bytes.windows(4).position(|s| s == b"\r\n\r\n").unwrap();
        let head = std::str::from_utf8(&bytes[..at]).unwrap().to_lowercase();
        assert!(head.starts_with("http/1.1 200 "));
        assert!(head.contains("x-content-kind: bytes"));
        assert!(head.contains("spreadsheetml.sheet"));
        assert_eq!(&bytes[at + 4..], XLSX);
    };
    assert_eq!(one.ask_as("GET", FILE, &headers, "").0, 200);
    open();
    assert!(gate.has("prices"));
    let original = gate.original("prices").unwrap();
    fake.goes_away();
    assert_eq!(original.read().unwrap().bytes, XLSX);
    assert_eq!(one.get(FILE), (200, META.to_owned()));
    open();
    // A restricted version or a byte range must never receive the whole original.
    assert_eq!(one.get(&format!("{CONTENT}?docVersion=2")).0, 503);
    let range = format!("{headers}Range: bytes=0-3\r\n");
    assert_eq!(one.ask_as("GET", CONTENT, &range, "").0, 503);
    keep_documents(false, &store, ACCOUNT);
    assert!(!gate.has("prices"));
    assert!(matches!(original.read(), Err(local::Stage::Offline)));
    gate.close();
}

#[test]
fn cached_preview_checks_the_latest_permission_and_decodes_only_http_compression() {
    const XLSX: &[u8] = include_bytes!("../../../../../tests/fixtures/prices.xlsx");
    let fake = Fake::binary(|_, _| {
        (
            200,
            "X-Content-Kind: bytes\r\nX-Content-May-Keep: 1\r\nContent-Encoding: gzip\r\n",
            gzip(XLSX),
        )
    });
    let store = Store::in_memory();
    let gate = fake.gate(&store);
    let one = page(&gate);
    assert!(gate.original("d").is_none());
    assert_eq!(one.get("/workspace-api/files/d/content").0, 200);
    let original = gate.original("d").unwrap();
    assert_eq!(original.read().unwrap().bytes, XLSX);
    let key = Keep::Content(documents::whole("d"), false);
    for header in ["Content-Range", "X-Content-Kind", "X-Content-May-Keep"] {
        let mut reply = gate.kept_reply(&key).unwrap();
        reply.set(header, "invalid");
        gate.keep_reply(&key, &reply);
        assert!(matches!(original.read(), Err(local::Stage::Offline)));
        assert_eq!(one.get("/workspace-api/files/d/content").0, 200);
    }
    gate.keep_reply(&key, &Reply::only(304));
    assert!(original.available());
    for status in [204, 206, 403, 404, 410] {
        gate.keep_reply(&key, &Reply::only(status));
        assert!(!original.available());
        assert_eq!(one.get("/workspace-api/files/d/content").0, 200);
    }
    gate.close();
    assert!(!original.available());
}

#[test]
fn a_compressed_catalog_entry_can_revoke_a_cached_original() {
    let fake = Fake::binary(|what, _| match what {
        "GET /workspace-api/files/d/content" => (200, "X-Content-May-Keep: 1\r\n", vec![1, 2]),
        "GET /workspace-api/files/d" => (
            200,
            "Content-Encoding: gzip\r\n",
            gzip(br#"{"id":"d","protected":true}"#),
        ),
        _ => (404, "", vec![]),
    });
    let gate = fake.gate(&Store::in_memory());
    let one = page(&gate);
    assert_eq!(one.get("/workspace-api/files/d/content").0, 200);
    assert!(gate.has("d"));
    assert_eq!(one.get("/workspace-api/files/d").0, 200);
    assert!(!gate.has("d"));
    gate.close();
}

#[test]
fn drive_rechecks_download_rights_for_kept_uploads() {
    let fake = Fake::binary(|what, _| match what {
        "GET /workspace-api/files/d/content" => (200, "X-Content-May-Keep: 1\r\n", vec![1, 2]),
        "GET /workspace-api/files/d" => (
            200,
            "",
            br#"{"id":"d","kind":"upload","source":{},"capabilities":{"canDownload":false}}"#
                .to_vec(),
        ),
        "GET /workspace-api/files" => (
            200,
            "",
            br#"[{"id":"d","kind":"upload","capabilities":{"canDownload": false}}]"#.to_vec(),
        ),
        _ => (404, "", vec![]),
    });
    let gate = fake.gate(&Store::in_memory());
    let one = page(&gate);
    assert_eq!(one.get("/workspace-api/files/d/content").0, 200);
    let original = gate.original("d").unwrap();
    assert_eq!(one.get("/workspace-api/files/d").0, 200);
    assert!(original.available());
    gate.0.api.get::<Value>("/workspace-api/files").unwrap();
    assert!(!original.available());
    gate.close();
}

#[test]
fn refusing_file_metadata_also_discards_the_original() {
    for status in [403, 404, 410] {
        let fake = Fake::binary(move |what, _| match what {
            "GET /workspace-api/files/d/content" => (200, "X-Content-May-Keep: 1\r\n", vec![1, 2]),
            _ => (status, "", vec![]),
        });
        let gate = fake.gate(&Store::in_memory());
        let one = page(&gate);
        assert_eq!(one.get("/workspace-api/files/d/content").0, 200);
        let original = gate.original("d").unwrap();
        assert_eq!(one.get("/workspace-api/files/d").0, status);
        assert!(!original.available());
        assert_eq!(one.get("/workspace-api/files/d/content").0, 200);
        assert!(original.available());
        assert!(gate.0.api.get::<Value>("/workspace-api/files/d").is_err());
        assert!(!original.available());
        gate.close();
    }
}

#[test]
fn a_cached_preview_waits_for_the_entry_even_when_the_api_is_up() {
    let ready = Arc::new(AtomicBool::new(false));
    let there = ready.clone();
    let fake = Fake::new(Box::new(move |_, _| {
        if there.load(SeqCst) {
            (200, "", "<head></head>".into())
        } else {
            (503, "", "busy".into())
        }
    }));
    let gate = fake.gate(&Store::in_memory());
    let one = page(&gate);
    let before = gate.returns();
    assert_eq!(one.get("/?client=one").0, 0);
    assert_eq!(fake.asked(), ["GET /?client=one"]);
    gate.wait_for_entry();
    until("the entry is probed", || {
        fake.asked() == ["GET /?client=one"]
    });
    assert!(gate.is_there());
    assert_eq!(gate.returns(), before);
    ready.store(true, SeqCst);
    gate.wait_for_entry();
    until("the entry is back", || gate.returns() > before);
    assert_eq!(one.get("/?client=one").0, 200);
    gate.close();
}

#[test]
fn a_compressed_sheet_snapshot_can_be_read_without_the_workspace() {
    let fake = Fake::binary(|what, _| {
        let text = match what {
            "GET /universer-api/snapshot/2/unit/d/rev/0" => {
                r#"{"snapshot":{"rev":3},"changesets":[]}"#
            }
            "POST /workspace-api/capabilities/office.version.current" => r#"{"nativeRevision":4}"#,
            "GET /universer-api/snapshot/2/unit/d/fetchmissing?from=3&to=0" => {
                r#"{"changesets":[{"revision":4}]}"#
            }
            _ => return (404, "", vec![]),
        };
        (
            200,
            "X-Content-May-Keep: 1\r\nContent-Encoding: gzip\r\n",
            gzip(text.as_bytes()),
        )
    });
    let gate = fake.gate(&Store::in_memory());
    let one = page(&gate);
    assert_eq!(one.get(WHOLE).0, 200);
    assert_eq!(head(&one.get(WHOLE).1), (3, 1));
    fake.asked();
    assert_eq!(head(&one.get(WHOLE).1), (3, 1));
    assert_eq!(
        fake.asked(),
        ["POST /workspace-api/capabilities/office.version.current"]
    );
    fake.goes_away();
    let (status, text) = one.get(WHOLE);
    assert_eq!(status, 200);
    assert_eq!(head(&text), (3, 1));
    gate.close();
}

#[test]
fn a_page_opens_without_the_workspace() {
    let fake = Fake::new(Box::new(|what, _| match what {
        "GET /?client=one" => (
            200,
            "ETag: a\r\nCache-Control: no-cache\r\n",
            "<head>x".into(),
        ),
        "GET /assets/a.js" => (
            200,
            "Cache-Control: max-age=9, immutable\r\n",
            "code".into(),
        ),
        "GET /secret" => (200, "Cache-Control: no-store\r\n", "secret".into()),
        _ => (200, "", "[]".into()),
    }));
    let store = Store::in_memory();
    let gate = fake.gate(&store);
    let one = page(&gate);
    let (_, begins) = one.get("/?client=one");
    let meta = format!("content=\"{}\">x", gate.0.api.address());
    assert!(begins.contains(&meta), "{begins}");
    assert_eq!(one.get("/assets/a.js").1, "code");
    assert_eq!(one.get("/secret").1, "secret");
    fake.asked();
    // Its files are fetched once. The page itself is asked for as long as somebody answers.
    assert_eq!(one.get("/assets/a.js").1, "code");
    assert!(fake.asked().is_empty());
    one.get("/?client=one");
    assert_eq!(fake.asked(), ["GET /?client=one"]);

    fake.goes_away();
    assert_eq!(one.get("/?client=one").1, begins);
    assert_eq!(one.get("/assets/a.js").1, "code");
    assert_eq!(one.get("/secret").0, 503);
    let guest = Guest(gate.clone(), "one".into());
    assert!(guest.came() && guest.missed());
    // It outlives what a person clears, and says nothing where it never was.
    store.clear();
    assert_eq!(one.get("/?client=one").1, begins);
    store.forget(&gate.0.api.address().to_string());
    assert_eq!(one.get("/?client=one"), (0, String::new()));
    let before = gate.returns();
    fake.comes_back();
    until("it is back", || gate.returns() > before && gate.is_there());
    assert_eq!(one.get("/?client=one").1, begins);
}

/// A workspace with one document at a version, whose content may be kept or not.
fn with_document(there: &Arc<AtomicU64>, may: &'static str) -> Fake {
    let there = there.clone();
    Fake::new(Box::new(move |what, _| {
        let now = there.load(SeqCst);
        let changes = |from: u64| -> Vec<Value> {
            let all = from + 1..=now;
            all.map(|at| json!({ "revision": at, "mutations": [{ "id": "m" }] }))
                .collect()
        };
        let (path, asks) = what.split_once('?').unwrap_or((what, ""));
        match path {
            "POST /workspace-api/capabilities/office.version.current" if now == 0 => {
                (403, "", "{}".into())
            }
            "POST /workspace-api/capabilities/office.version.current" => (
                200,
                "",
                json!({ "fileId": "d", "nativeRevision": now }).to_string(),
            ),
            "GET /universer-api/snapshot/2/unit/d/fetchmissing" => {
                let from = asks.trim_start_matches("from=").split('&').next().unwrap();
                let news = json!({ "changesets": changes(from.parse().unwrap()) });
                (200, may, news.to_string())
            }
            "GET /universer-api/snapshot/2/unit/d/rev/0" if now == 0 => (403, "", "no".into()),
            "GET /universer-api/snapshot/2/unit/d/rev/0" => {
                let base = now / 10 * 10;
                let all = json!({ "snapshot": { "rev": base }, "changesets": changes(base) });
                (200, may, all.to_string())
            }
            _ => (404, "", "{}".into()),
        }
    }))
}
const WHOLE: &str = "/universer-api/snapshot/2/unit/d/rev/0";
fn head(text: &str) -> (i64, usize) {
    let text: Value = serde_json::from_str(text).unwrap();
    let changes = text["changesets"].as_array().unwrap().len();
    (text["snapshot"]["rev"].as_i64().unwrap(), changes)
}

#[test]
fn a_document_takes_no_more_than_it_misses() {
    let there = Arc::new(AtomicU64::new(12));
    let fake = with_document(&there, "X-Content-May-Keep: 1\r\n");
    let store = Store::in_memory();
    let gate = fake.gate(&store);
    let page = page(&gate);
    let version = "POST /workspace-api/capabilities/office.version.current";
    assert_eq!(head(&page.get(WHOLE).1), (10, 2));
    assert_eq!(fake.asked(), [format!("GET {WHOLE}")]);
    // Nothing is new: only the version is asked.
    assert_eq!(head(&page.get(WHOLE).1), (10, 2));
    assert_eq!(fake.asked(), [version]);
    // A few changes are fetched, and only once.
    there.store(25, SeqCst);
    assert_eq!(head(&page.get(WHOLE).1), (10, 15));
    let missing = "GET /universer-api/snapshot/2/unit/d/fetchmissing?from=12&to=0";
    assert_eq!(fake.asked(), [version, missing]);
    assert_eq!(head(&page.get(WHOLE).1), (10, 15));
    assert_eq!(fake.asked(), [version]);
    // It fell far behind, and after that a backup was put in place.
    there.store(5000, SeqCst);
    assert_eq!(head(&page.get(WHOLE).1), (5000, 0));
    assert_eq!(fake.asked(), [version.to_owned(), format!("GET {WHOLE}")]);
    there.store(31, SeqCst);
    assert_eq!(head(&page.get(WHOLE).1), (30, 1));
    assert_eq!(fake.asked(), [version.to_owned(), format!("GET {WHOLE}")]);

    // What it hears while it is open is here too, and at the version that something was written at.
    let mut line = page.line();
    let change = json!({ "revision": 32, "mutations": [] });
    let heard = json!({ "n": 1, "changes": [{ "unit": "d", "revision": 32, "change": change }] });
    assert_eq!(say(&mut line, heard)["ok"], true);
    fake.goes_away();
    assert_eq!(head(&page.get(WHOLE).1), (30, 2));
    assert_eq!(
        head(&page.get(&WHOLE.replace("rev/0", "rev/31")).1),
        (30, 1)
    );
    assert_eq!(page.get(&WHOLE.replace("rev/0", "rev/40")).0, 503);
    assert!(gate.has("d"));

    // It is no longer for this person: nothing of it stays.
    fake.comes_back();
    until("it is back", || gate.is_there());
    there.store(0, SeqCst);
    assert_eq!(page.get(WHOLE).0, 403);
    assert!(!gate.has("d"));
    assert!(store.every(ACCOUNT, "document ").is_empty());
}

#[test]
fn a_protected_document_is_never_written_to_the_computer() {
    let there = Arc::new(AtomicU64::new(12));
    let fake = with_document(&there, "");
    let store = Store::in_memory();
    let gate = fake.gate(&store);
    let page = page(&gate);
    assert_eq!(head(&page.get(WHOLE).1), (10, 2));
    let change = json!({ "revision": 13, "mutations": [] });
    let heard = json!({ "n": 1, "changes": [{ "unit": "d", "revision": 13, "change": change }] });
    say(&mut page.line(), heard);
    assert!(store.every(ACCOUNT, "document ").is_empty());
    // A changeset may withdraw permission before the catalog hears about it.
    store.keep(
        ACCOUNT,
        &documents::content("d"),
        &json!({ "snapshot": { "rev": 1 } }),
    );
    assert_eq!(head(&page.get(WHOLE).1), (10, 2));
    assert!(!gate.has("d"));
    assert!(store.every(ACCOUNT, "document ").is_empty());
    // One that was ordinary when it was opened goes with what the catalog says next.
    store.keep(
        ACCOUNT,
        &documents::content("d"),
        &json!({ "snapshot": { "rev": 1 } }),
    );
    assert!(gate.has("d"));
    gate.0.kept.heard(
        "",
        "/workspace-api/files/d",
        r#"{"id":"d","protected":true}"#,
    );
    assert!(!gate.has("d"));
}

#[test]
fn a_refusal_forgets_the_document_even_if_the_snapshot_request_fails() {
    for refusal_at_version in [true, false] {
        let fake = Fake::new(Box::new(move |what, _| {
            if what.contains("office.version.current") && !refusal_at_version {
                (200, "", json!({ "nativeRevision": 12 }).to_string())
            } else if what.contains("/rev/") {
                (503, "", String::new())
            } else {
                (403, "", String::new())
            }
        }));
        let store = Store::in_memory();
        let gate = fake.gate(&store);
        let page = page(&gate);
        store.keep(
            ACCOUNT,
            &documents::content("d"),
            &json!({ "snapshot": { "rev": 1 } }),
        );
        assert_eq!(page.get(WHOLE).0, 503);
        assert!(!gate.has("d"));
        fake.goes_away();
        assert_eq!(page.get(WHOLE).0, 503);
    }
}

#[test]
fn what_waits_is_one_pages_alone_and_outlives_it() {
    let fake = Fake::new(Box::new(|_, _| (200, "", String::new())));
    let folder = std::env::temp_dir().join(format!("ows-gate-{}", random::<6>()));
    let store = Store::open(&folder).unwrap();
    let gate = fake.gate(&store);
    let pages = ["one", "two"].map(|name| Page(&gate, name.into()));
    let [mut one, mut two] = [pages[0].line(), pages[1].line()];
    let record = |word: &str| json!({ "unitID": "d", "mutations": [{ "id": word }] });
    let take = |line: &mut _| say(line, json!({ "n": 1, "take": "d" }));
    let keep = |line: &mut _, slot: &Value, record: Value| {
        let said = json!({ "n": 2, "unsent": [{ "slot": slot, "record": record }] });
        assert_eq!(say(line, said)["ok"], true);
    };
    let mine = take(&mut one);
    assert_eq!(
        (&mine["slot"], &mine["record"]),
        (&json!("d"), &Value::Null)
    );
    keep(&mut one, &mine["slot"], record("a"));
    // Another window with the same document has a place of its own.
    let other = take(&mut two);
    assert_eq!(
        (&other["slot"], &other["record"]),
        (&json!("d#two"), &Value::Null)
    );
    keep(&mut two, &other["slot"], record("b"));
    assert_eq!(take(&mut one)["record"], record("a"));
    assert_eq!(say(&mut one, json!({ "n": 3, "more": "d" }))["more"], false);
    assert!(is_waiting(&store, ACCOUNT));
    // Both have it open and send it themselves.
    assert!(gate.waits_for("d") && !gate.waits_for("other"));
    assert!(gate.left_waiting().is_empty());

    // The first one is gone. What it left is the next one's, and clearing takes nothing of it.
    drop(one);
    until("its line ended", || {
        say(&mut two, json!({ "n": 3, "more": "d" }))["more"] == true
    });
    assert_eq!(gate.left_waiting(), ["d"]);
    store.clear();
    let mut next = Page(&gate, "three".into()).line();
    let left = take(&mut next);
    assert_eq!(
        (&left["slot"], &left["record"]),
        (&json!("d"), &record("a"))
    );
    // It was sent.
    keep(
        &mut next,
        &left["slot"],
        json!({ "unitID": "d", "mutations": [] }),
    );
    keep(&mut two, &other["slot"], Value::Null);
    assert!(!is_waiting(&store, ACCOUNT));

    // The client was killed: the next one finds it on the disk.
    keep(&mut two, &other["slot"], record("c"));
    let again = Store::open(&folder).unwrap();
    let gate = fake.gate(&again);
    assert_eq!(gate.left_waiting(), ["d"]);
    let found = take(&mut Page(&gate, "four".into()).line());
    assert_eq!(
        (&found["slot"], &found["record"]),
        (&other["slot"], &record("c"))
    );
    again.sign_out(ACCOUNT);
    assert!(!is_waiting(&again, ACCOUNT));
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn a_socket_goes_through_and_is_told_when_nobody_is_there() {
    let fake = Fake::new(Box::new(|_, _| (200, "", String::new())));
    let gate = fake.gate(&Store::in_memory());
    let page = page(&gate);
    let path = "/universer-api/comb/connect?unitID=d";
    assert!(gate.misses("d"));
    let mut socket = page.socket(path);
    socket
        .get_ref()
        .tcp()
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    let long = "x".repeat(300_000);
    for text in ["a", &long, "b"] {
        socket.send(Message::text(text)).unwrap();
        assert_eq!(socket.read().unwrap().to_text().unwrap(), text);
    }
    assert!(!gate.misses("d"));
    gate.0.relays.end_all();
    let closed = socket.read().unwrap_err();
    if let tungstenite::Error::Io(error) = closed {
        assert!(
            !matches!(
                error.kind(),
                io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock
            ),
            "{error}"
        );
    }
    fake.goes_away();
    let headers = format!("{}Upgrade: websocket\r\n", page.headers());
    assert_eq!(page.ask_as("GET", path, &headers, "").0, 503);
}

#[test]
fn a_long_answer_is_handed_on_as_it_comes() {
    let fake = Fake::new(Box::new(|_, _| (200, "X-A: b\r\n", "x".repeat(3 << 20))));
    let gate = fake.gate(&Store::in_memory());
    let (status, body) = page(&gate).get("/workspace-api/files/a/parts/b");
    assert_eq!(status, 200);
    let mut rest = body.as_str();
    let mut length = 0;
    while let Some((size, more)) = rest.split_once("\r\n") {
        let size = usize::from_str_radix(size, 16).unwrap();
        length += size;
        if size == 0 {
            break;
        }
        rest = &more[size + 2..];
    }
    assert_eq!(length, 3 << 20);
}

#[test]
fn a_link_of_the_page_names_the_workspace() {
    let fake = Fake::new(Box::new(|_, _| (200, "", String::new())));
    let gate = fake.gate(&Store::in_memory());
    let (here, there) = (gate.address().to_string(), gate.0.api.address().to_string());
    assert_eq!(gate.outward(&format!("{here}/d/a")), format!("{there}/d/a"));
    assert_eq!(
        gate.outward("https://elsewhere.example/a"),
        "https://elsewhere.example/a"
    );
    let longer = format!("{here}0/a");
    assert_eq!(gate.outward(&longer), longer);
}
