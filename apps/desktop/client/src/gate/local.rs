//! A local file has a separate, short-lived origin. There is no upstream, session cookie,
//! workspace page, disk cache of its contents, or fallback to a network URL.
use crate::{Address, Api, CallError, api::Answer, new_id};
use std::io::{self, Read};
mod server;
pub use server::Viewer;

pub const MANIFEST: &str = "/workspace-api/desktop/converter";

impl Api {
    /// Preview releases never follow redirects. Even the compressed bytes are covered by the signature.
    pub fn preview_download(
        &self,
        name: &str,
        size: u64,
        mut received: impl FnMut(u64) -> bool,
    ) -> Answer<Vec<u8>> {
        let url = format!("{MANIFEST}/{name}");
        let request = self
            .request("GET", &url)
            .header("Accept-Encoding", "identity");
        let response = self.send(request, ureq::SendBody::none())?;
        let mut body = response.into_body().into_reader();
        let mut data = Vec::new();
        let mut buffer = vec![0; 128 * 1024];
        while received(data.len() as u64) {
            let n = body.read(&mut buffer).map_err(|_| CallError::Offline)?;
            if n == 0 {
                return Ok(data);
            }
            if data.len() as u64 + n as u64 > size {
                return Err(CallError::Unreadable(url));
            }
            data.extend_from_slice(&buffer[..n]);
        }
        Err(CallError::SignedOut)
    }
}

/// Work performed through the desktop's injected native importer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Preparing,
    Download(u64, u64),
    Queued,
    Reading,
    Incompatible,
    Changed,
    Offline,
    Unsupported,
    Invalid,
    Broken,
    Password,
    TooLarge,
    Timeout,
    Stopped,
    Failed,
}

/// Supplied by the application, so the file window never manages executables or signing keys.
pub trait Importer: Send + Sync {
    fn open(
        &self,
        path: &std::path::Path,
        language: &str,
        report: &(dyn Fn(Stage) -> bool + Sync),
    ) -> Result<Preview, Stage>;
}

pub fn kind(path: &std::path::Path) -> Option<&'static str> {
    match path.extension()?.to_str()?.to_ascii_lowercase().as_str() {
        "xlsx" => Some("sheet"),
        "docx" => Some("doc"),
        "pptx" => Some("slide"),
        _ => None,
    }
}

/// Bind an upload to the exact byte sequence that the importer received.
pub struct Source {
    pub bytes: Vec<u8>,
    pub digest: [u8; 32],
}
impl Source {
    pub fn read(path: &std::path::Path) -> Result<Self, Stage> {
        use sha2::{Digest, Sha256};
        const LIMIT: u64 = 128 << 20;
        let file = std::fs::File::open(path).map_err(|_| Stage::Broken)?;
        let meta = file.metadata().map_err(|_| Stage::Broken)?;
        if !meta.is_file() {
            return Err(Stage::Broken);
        }
        if meta.len() > LIMIT {
            return Err(Stage::TooLarge);
        }
        let mut bytes = Vec::with_capacity(meta.len() as usize);
        file.take(LIMIT + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| Stage::Broken)?;
        if bytes.len() as u64 > LIMIT {
            return Err(Stage::TooLarge);
        }
        let digest = Sha256::digest(&bytes).into();
        Ok(Self { bytes, digest })
    }
}

pub struct Preview {
    pub digest: [u8; 32],
    pub language: String,
    pub address: Address,
    pub id: String,
    _server: server::Server,
}
impl Preview {
    pub fn open(
        viewer: std::sync::Arc<Viewer>,
        frame: Vec<u8>,
        digest: [u8; 32],
        language: String,
    ) -> io::Result<Self> {
        let id = new_id().replace('-', "");
        let server = server::Server::start(viewer, frame, &id)?;
        let address = Address::parse(&format!("http://{}", server.host())).expect("loopback");
        Ok(Self {
            digest,
            language,
            address,
            id,
            _server: server,
        })
    }
}
