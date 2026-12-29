//! A private HTTP origin for a single read-only document. No proxy and no disk storage.
use std::{
    collections::HashMap,
    io::{self, BufRead, BufReader, Read, Write},
    net::{TcpListener, TcpStream},
    ops::Range,
    sync::{
        Arc, Weak,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    thread,
    time::Duration,
};

/// An authenticated pack is indexed once. Each web view inflates only the resources it requests.
pub struct Viewer {
    bytes: Vec<u8>,
    paths: HashMap<String, Range<usize>>,
}
impl Viewer {
    pub fn packed(&self) -> &[u8] {
        &self.bytes
    }
    pub fn read(bytes: Vec<u8>) -> Option<Self> {
        let mut paths = HashMap::new();
        let mut at = 0;
        while at < bytes.len() {
            let name = u16::from_le_bytes(bytes.get(at..at + 2)?.try_into().ok()?) as usize;
            let size = u32::from_le_bytes(bytes.get(at + 2..at + 6)?.try_into().ok()?) as usize;
            at += 6;
            let path = std::str::from_utf8(bytes.get(at..at + name)?).ok()?;
            at += name;
            let end = at.checked_add(size)?;
            if !(path == "index.html" || path.starts_with("assets/"))
                || path.contains("..")
                || !bytes.get(at..end)?.starts_with(&[31, 139])
                || paths.insert(path.to_owned(), at..end).is_some()
            {
                return None;
            }
            at = end;
        }
        paths
            .contains_key("index.html")
            .then_some(Self { bytes, paths })
    }
}

struct Content {
    viewer: Arc<Viewer>,
    frame: Vec<u8>,
    host: String,
    prefix: String,
    file: String,
    active: AtomicUsize,
    closed: AtomicBool,
}

pub(crate) struct Server(Arc<Content>);
impl Drop for Server {
    fn drop(&mut self) {
        self.0.closed.store(true, Ordering::Release);
    }
}
impl Server {
    pub(crate) fn start(viewer: Arc<Viewer>, frame: Vec<u8>, id: &str) -> io::Result<Self> {
        let listener = TcpListener::bind(("127.0.0.1", 0))?;
        listener.set_nonblocking(true)?;
        let host = listener.local_addr()?.to_string();
        let content = Arc::new(Content {
            viewer,
            frame,
            host,
            prefix: format!("/{id}/"),
            file: format!("/client/local/{id}"),
            active: AtomicUsize::new(0),
            closed: AtomicBool::new(false),
        });
        let weak = Arc::downgrade(&content);
        thread::Builder::new()
            .name("local viewer".into())
            .spawn(move || serve(listener, weak))?;

        Ok(Self(content))
    }
    pub(crate) fn host(&self) -> &str {
        &self.0.host
    }
}
fn serve(listener: TcpListener, weak: Weak<Content>) {
    while weak
        .upgrade()
        .is_some_and(|content| !content.closed.load(Ordering::Acquire))
    {
        match listener.accept() {
            Ok((stream, _)) => {
                let Some(content) = weak.upgrade() else { break };
                if content.active.load(Ordering::Relaxed) >= 16 {
                    continue;
                }
                content.active.fetch_add(1, Ordering::Relaxed);
                let owner = weak.clone();
                if thread::Builder::new()
                    .name("viewer request".into())
                    .spawn(move || {
                        let _ = answer(stream, &owner);
                        if let Some(content) = owner.upgrade() {
                            content.active.fetch_sub(1, Ordering::Relaxed);
                        }
                    })
                    .is_err()
                {
                    content.active.fetch_sub(1, Ordering::Relaxed);
                }
            }
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                thread::sleep(Duration::from_millis(12))
            }
            Err(_) => break,
        }
    }
}

const POLICY: &str = "default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; font-src 'self' data:; worker-src 'self' blob:; connect-src 'self' blob: data:; frame-ancestors 'none'; base-uri 'none'; form-action 'none'; object-src 'none'";

fn answer(mut stream: TcpStream, owner: &Weak<Content>) -> io::Result<()> {
    // Accepted sockets inherit O_NONBLOCK on BSD. A large module can fill the
    // send buffer long before WebKit has consumed the whole compressed body.
    stream.set_nonblocking(false)?;
    stream.set_read_timeout(Some(Duration::from_secs(3)))?;
    stream.set_write_timeout(Some(Duration::from_secs(10)))?;
    // GET only. Do not let an arbitrary local process allocate a request body.
    let mut request = String::new();
    let mut input = BufReader::new(&stream).take(16384);
    while !request.ends_with("\r\n\r\n") && input.read_line(&mut request)? != 0 {}
    let Some(content) = owner.upgrade() else {
        return Ok(());
    };
    if content.closed.load(Ordering::Acquire) {
        return Ok(());
    }
    let mut lines = request.lines();
    let path = lines
        .next()
        .and_then(|s| s.strip_prefix("GET "))
        .and_then(|s| s.strip_suffix(" HTTP/1.1"))
        .unwrap_or_default();
    let host = lines
        .filter_map(|line| line.split_once(':'))
        .find(|(name, _)| name.eq_ignore_ascii_case("host"));
    let path = path.split('?').next().unwrap_or_default();
    let found = if host.map(|(_, value)| value.trim()) != Some(&content.host)
        || !request.ends_with("\r\n\r\n")
    {
        None
    } else if path == content.file {
        Some(("application/octet-stream", &content.frame[..], false))
    } else {
        path.strip_prefix(&content.prefix).and_then(|path| {
            let range = content.viewer.paths.get(path)?;
            let mime = match path.rsplit('.').next()? {
                "html" => "text/html; charset=utf-8",
                "js" | "mjs" => "text/javascript",
                "css" => "text/css",
                "woff2" => "font/woff2",
                "svg" => "image/svg+xml",
                "png" => "image/png",
                "webp" => "image/webp",
                "wasm" => "application/wasm",
                "json" => "application/json",
                _ => "application/octet-stream",
            };
            Some((mime, &content.viewer.bytes[range.clone()], true))
        })
    };
    let Some((mime, bytes, gzip)) = found else {
        return stream.write_all(
            b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
        );
    };
    let encoding = if gzip {
        "Content-Encoding: gzip\r\n"
    } else {
        ""
    };
    write!(
        stream,
        "HTTP/1.1 200 OK\r\nContent-Type: {mime}\r\n{encoding}Content-Length: {}\r\nConnection: close\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nReferrer-Policy: no-referrer\r\nCross-Origin-Resource-Policy: same-origin\r\nContent-Security-Policy: {POLICY}\r\n\r\n",
        bytes.len()
    )?;
    stream.write_all(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pack(path: &str) -> Vec<u8> {
        // gzip of an empty document. These bytes should pass through unchanged.
        let bytes = [
            31, 139, 8, 0, 0, 0, 0, 0, 0, 3, 3, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        ];
        let mut file = (path.len() as u16).to_le_bytes().to_vec();
        file.extend((bytes.len() as u32).to_le_bytes());
        file.extend(path.as_bytes());
        file.extend(bytes);
        file
    }

    #[test]
    fn incomplete_and_ambiguous_packs_are_refused() {
        let mut bytes = pack("index.html");
        for end in 0..bytes.len() {
            assert!(Viewer::read(bytes[..end].to_vec()).is_none());
        }
        assert!(Viewer::read(pack("assets/main.js")).is_none());
        for bad in ["index.html", "assets/../private", "../index.html"] {
            let mut invalid = bytes.clone();
            invalid.extend(pack(bad));
            assert!(Viewer::read(invalid).is_none());
        }
        bytes.extend(pack("assets/main.js"));
        assert!(Viewer::read(bytes).is_some());
    }

    #[test]
    fn the_local_origin_serves_only_its_entry_and_its_complete_frame() {
        let bytes = vec![17u8; 6 << 20];
        let server = Server::start(
            Arc::new(Viewer::read(pack("index.html")).unwrap()),
            bytes.clone(),
            "secret",
        )
        .unwrap();
        let fetch = |path: &str, host: &str| {
            let mut socket = TcpStream::connect(server.host()).unwrap();
            write!(socket, "GET {path} HTTP/1.1\r\nHost: {host}\r\n\r\n").unwrap();
            // Let the first write fill the socket buffer before reading from this end.
            thread::sleep(Duration::from_millis(40));
            let mut response = Vec::new();
            socket.read_to_end(&mut response).unwrap();
            let start = response.windows(4).position(|w| w == b"\r\n\r\n").unwrap() + 4;
            let body = response.split_off(start);
            (String::from_utf8(response).unwrap(), body)
        };
        let host = server.host();
        let (head, body) = fetch("/secret/index.html?language=en-US", host);
        assert!(head.contains("Content-Encoding: gzip"));
        assert!(head.contains("Cache-Control: no-store"));
        assert!(head.contains("default-src 'none'"));
        assert_eq!(&body[..2], &[31, 139]);
        for (path, authority) in [
            ("/secret/index.html", "example.org"),
            ("/workspace-api/session", host),
            ("/client/local/other", host),
            ("/index.html", host),
        ] {
            assert!(fetch(path, authority).0.starts_with("HTTP/1.1 404"));
        }
        let (head, body) = fetch("/client/local/secret", host);
        assert!(!head.contains("Content-Encoding"));
        assert_eq!(body.len(), bytes.len());
        assert!(body == bytes);
    }
}
