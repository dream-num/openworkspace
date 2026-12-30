//! A local file has a separate, short-lived origin. There is no upstream, session cookie,
//! workspace page, disk cache of its contents, or fallback to a network URL.
use super::{Gate, Keep, documents, http::Content, may_keep};
use crate::{Address, CallError, Client, api::Answer, new_id};
use std::borrow::Cow;
use std::io::{self, Read};
mod server;
pub use server::Viewer;

impl Client {
    /// Only for a publisher selected by the build. Never send a workspace cookie.
    pub fn published_preview(
        &self,
        at: &str,
        size: u64,
        received: impl FnMut(u64) -> bool,
    ) -> Answer<Vec<u8>> {
        let response = self.follow_from(at, 0)?;
        if response.status() != 200 {
            return Err(CallError::Unreadable(
                "Preview component unavailable".into(),
            ));
        }
        download(response, size, received)
    }
}

fn download(
    response: ureq::http::Response<ureq::Body>,
    size: u64,
    mut received: impl FnMut(u64) -> bool,
) -> Answer<Vec<u8>> {
    let mut body = response.into_body().into_reader();
    let mut data = Vec::new();
    let mut buffer = vec![0; 128 * 1024];
    while received(data.len() as u64) {
        let n = body.read(&mut buffer).map_err(|_| CallError::Offline)?;
        if n == 0 {
            return if data.len() as u64 == size {
                Ok(data)
            } else {
                Err(CallError::Offline)
            };
        }
        if data.len() as u64 + n as u64 > size {
            return Err(CallError::Unreadable("Oversized preview component".into()));
        }
        data.extend_from_slice(&buffer[..n]);
    }
    Err(CallError::SignedOut)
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
    DownloadFailed,
    ViewerFailed,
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
    /// Prepare the signed components while an eligible original is open online.
    fn prepare_offline(
        &self,
        language: &str,
        report: &(dyn Fn(Stage) -> bool + Sync),
    ) -> Result<(), Stage>;
    fn open_cached(
        &self,
        original: &Original,
        kind: &str,
        language: &str,
        report: &(dyn Fn(Stage) -> bool + Sync),
    ) -> Result<Preview, Stage>;
    fn open(
        &self,
        path: &std::path::Path,
        language: &str,
        report: &(dyn Fn(Stage) -> bool + Sync),
    ) -> Result<Preview, Stage>;
}

/// A reference to this account's cached Drive original. Never interpret its name as a disk path.
#[derive(Clone)]
pub struct Original {
    gate: Gate,
    file: String,
}

impl Gate {
    pub fn original(&self, file: &str) -> Option<Original> {
        let original = Original {
            gate: self.clone(),
            file: file.into(),
        };
        original.available().then_some(original)
    }
}

impl Original {
    fn key(&self) -> Keep {
        Keep::Content(documents::whole(&self.file), false)
    }

    pub fn available(&self) -> bool {
        !self.gate.is_shut()
            && documents::keeps_documents(self.gate.0.kept.store())
            && self.gate.is_kept(&self.key())
            && !self.gate.waits_for(&self.file)
    }

    /// Read on a preview worker, including on retry. A revoked, cleared or partial
    /// response must never be handed to the converter.
    pub fn read(&self) -> Result<Source, Stage> {
        if !self.available() {
            return Err(Stage::Offline);
        }
        let reply = self.gate.kept_reply(&self.key()).ok_or(Stage::Offline)?;
        if !may_keep(&reply)
            || reply.header("X-Content-Kind") != Some("bytes")
            || reply.header("Content-Range").is_some()
        {
            return Err(Stage::Offline);
        }
        let bytes = match reply.decoded().ok_or(Stage::Broken)? {
            Cow::Owned(bytes) => bytes,
            Cow::Borrowed(_) => match reply.body {
                Content::Whole(bytes) => bytes,
                Content::Comes(_) => return Err(Stage::Broken),
            },
        };
        Source::from_bytes(bytes)
    }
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
    const LIMIT: u64 = 128 << 20;

    pub fn read(path: &std::path::Path) -> Result<Self, Stage> {
        let file = std::fs::File::open(path).map_err(|_| Stage::Broken)?;
        let meta = file.metadata().map_err(|_| Stage::Broken)?;
        if !meta.is_file() {
            return Err(Stage::Broken);
        }
        if meta.len() > Self::LIMIT {
            return Err(Stage::TooLarge);
        }
        let mut bytes = Vec::with_capacity(meta.len() as usize);
        file.take(Self::LIMIT + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| Stage::Broken)?;
        Self::from_bytes(bytes)
    }
    fn from_bytes(bytes: Vec<u8>) -> Result<Self, Stage> {
        use sha2::{Digest, Sha256};
        if bytes.len() as u64 > Self::LIMIT {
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
