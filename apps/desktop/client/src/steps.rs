//! Files on their way in steps that the caller holds, for one who has to look before the last of them: an upload that
//! outlives the program and changes nothing in Drive until its last part, and a download that begins anywhere.
//! `transfer.rs` does both in one go.

use crate::{
    Api,
    api::{Answer, CallError, header},
    transfer::Destination,
};
use base64::{Engine as _, prelude::BASE64_STANDARD as STANDARD};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    io::{self, Read, Seek, SeekFrom},
    ops::Range,
    thread,
    time::Duration,
};
use ureq::SendBody;

/// What one part carries at most, in the server's part sizes.
const PART: u64 = 8 * 1024 * 1024;
const TRIES: u32 = 4;

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Upload {
    pub id: String,
    pub size: u64,
    pub offset: u64,
    pub part_size: u64,
    pub finished: bool,
    pub file_id: String,
}

impl Upload {
    pub fn begin(api: &Api, to: &Destination, size: u64, sha256: &str) -> Answer<Self> {
        let mut input = serde_json::to_value(to).expect("a destination is plain data");
        input["size"] = size.into();
        input["sha256"] = sha256.into();
        Self::read(api.call_value("drive.upload.start", &input)?)
    }

    /// One that was begun before, as far as the server has it.
    pub fn again(api: &Api, id: &str) -> Answer<Self> {
        Self::read(api.call_value("drive.upload.get", &json!({ "upload": id }))?)
    }

    pub fn give_up(api: &Api, id: &str) -> Answer<Value> {
        api.call_value("drive.upload.cancel", &json!({ "upload": id }))
    }

    fn read(answer: Value) -> Answer<Self> {
        serde_json::from_value(answer).map_err(|error| CallError::Unreadable(error.to_string()))
    }

    /// Where the last part can begin at the latest. Before it is sent, the file in Drive is as it was. Its size is
    /// what the server takes as the smallest: a byte, or a part of its store.
    pub fn last(&self) -> u64 {
        match self.size {
            0 => 0,
            size => (size - 1) / self.part_size.max(1) * self.part_size.max(1),
        }
    }

    /// Sends what is missing up to `until`, which is `last()` or the whole size. `go_on` hears how much went, many
    /// times in every part, and may take its time; the answer is false where it said no. A part that did not arrive
    /// is sent again from where the server is. `expects` is the revision of the file that the last part may replace:
    /// the server refuses it with 412 where the file has another one by then.
    pub fn send(
        &mut self,
        api: &Api,
        file: &mut (impl Read + Seek + ?Sized),
        until: u64,
        expects: Option<i64>,
        go_on: &mut dyn FnMut(u64) -> bool,
    ) -> Answer<bool> {
        let unreadable = |error: io::Error| CallError::Unreadable(error.to_string());
        let route = self.route();
        let part = PART.next_multiple_of(self.part_size.max(1));
        let mut failures = 0;
        while !self.finished && (self.offset < until || self.size == 0) {
            if !go_on(self.offset) {
                return Ok(false);
            }
            let length = part.min(until - self.offset);
            file.seek(SeekFrom::Start(self.offset))
                .map_err(unreadable)?;
            let mut request = api
                .request("PATCH", &route)
                .header("Upload-Offset", self.offset)
                .header("Content-Type", "application/offset+octet-stream")
                .header("Content-Length", length);
            if let Some(revision) = expects {
                request = request.header("Upload-If-Revision", revision);
            }
            let mut body = Part {
                bytes: Read::take(&mut *file, length),
                at: self.offset,
                go_on: &mut *go_on,
                ended: None,
            };
            let sent = api.send(request, SendBody::from_reader(&mut body));
            let ended = body.ended;
            match sent {
                Ok(response) => {
                    self.offset = header(&response, "upload-offset")
                        .and_then(|offset| offset.parse().ok())
                        .unwrap_or(self.offset + length);
                    self.finished = self.offset >= self.size;
                    failures = 0;
                }
                Err(error) => {
                    match ended {
                        Some(None) => return Ok(false),
                        Some(Some(fault)) => return Err(unreadable(fault)),
                        None => {}
                    }
                    failures += 1;
                    let moved =
                        matches!(&error, CallError::Refused(refused) if refused.status == 409);
                    if failures > TRIES || !(error.passes() || moved) {
                        return Err(error);
                    }
                    if !moved {
                        thread::sleep(Duration::from_millis(250) * 2u32.pow(failures));
                    }
                    // How far it came, and whether it is done, is the server's to say.
                    if let Ok(kept) = Self::again(api, &self.id) {
                        *self = kept;
                    }
                }
            }
        }
        Ok(true)
    }

    /// Has the server take the next `much` bytes from the file as it is, where they begin at `from`: a changed file
    /// sends only what is new. Refused with 412 where the file is no longer at `revision`, and with 400 by a
    /// workspace that is older than this. Never for the last part.
    pub fn take(&mut self, api: &Api, from: u64, much: u64, revision: i64) -> Answer<()> {
        let request = api
            .request("PATCH", &self.route())
            .header("Upload-Offset", self.offset)
            .header("Upload-If-Revision", revision)
            .header(
                "Upload-Reuse",
                format!("{from}-{}", (from + much).saturating_sub(1)),
            )
            .header("Content-Length", 0);
        let response = api.send(request, SendBody::none())?;
        self.offset = header(&response, "upload-offset")
            .and_then(|offset| offset.parse().ok())
            .unwrap_or(self.offset + much);
        Ok(())
    }

    fn route(&self) -> String {
        format!("/workspace-api/uploads/{}", self.id)
    }
}

/// A part on its way, which tells as it goes how far it is.
struct Part<'a, R: ?Sized> {
    bytes: io::Take<&'a mut R>,
    at: u64,
    go_on: &'a mut dyn FnMut(u64) -> bool,
    /// Why it ended before its last byte: the caller said so, or the file could not be read.
    ended: Option<Option<io::Error>>,
}
/// So much goes between two times that the caller is asked.
const STEP: usize = 64 * 1024;

impl<R: Read + ?Sized> Read for Part<'_, R> {
    fn read(&mut self, into: &mut [u8]) -> io::Result<usize> {
        let most = into.len().min(STEP);
        let read = match self.bytes.read(&mut into[..most]) {
            Err(error) if error.kind() == io::ErrorKind::Interrupted => return Err(error),
            Err(error) => {
                self.ended = Some(Some(error));
                return Err(io::Error::other("the file cannot be read"));
            }
            Ok(read) => read,
        };
        if read == 0 && self.bytes.limit() > 0 && most > 0 {
            self.ended = Some(Some(io::ErrorKind::UnexpectedEof.into()));
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        self.at += read as u64;
        if read > 0 && !(self.go_on)(self.at) {
            self.ended = Some(None);
            return Err(io::Error::other("the caller ended it"));
        }
        Ok(read)
    }
}

/// A file's content as it arrives.
pub struct Content {
    /// Whether the server honored the range, including a range starting at zero.
    pub partial: bool,
    /// The version of the content, as the server counts it. The bytes are of this one or, where it was replaced at
    /// that moment, of a later one.
    pub revision: Option<i64>,
    /// Where the bytes that arrive end: the length of the whole, but where only a part was asked for.
    pub length: Option<u64>,
    /// Where the bytes begin: at zero where the server does not give a part.
    pub from: u64,
    /// The SHA-256 of the whole version these bytes are of, where the server says it.
    pub sha256: Option<String>,
    pub bytes: Box<dyn Read + Send>,
}

/// Opens a file's bytes from `from` on. None where nothing was saved in it yet, or where it is no longer than `from`.
pub fn content(api: &Api, file: &str, from: u64) -> Answer<Option<Content>> {
    asked(
        api,
        &crate::transfer::content_of(file),
        from,
        (from > 0).then(|| format!("bytes={from}-")),
    )
}

/// The same for a part of the file, which `part` says as the first byte and the one behind the last. The answer may
/// be the whole file, from a workspace that gives no parts of it.
pub fn content_in(api: &Api, file: &str, part: Range<u64>) -> Answer<Option<Content>> {
    version_content_in(api, file, None, part)
}

/// Read the same byte range from an explicitly retained version, when one is selected.
pub fn version_content_in(
    api: &Api,
    file: &str,
    version: Option<&str>,
    part: Range<u64>,
) -> Answer<Option<Content>> {
    let mut path = crate::transfer::content_of(file);
    if let Some(version) = version {
        path.push_str(&format!("?docVersion={version}"));
    }
    let last = part.end.saturating_sub(1).max(part.start);
    let range = format!("bytes={}-{last}", part.start);
    asked(api, &path, part.start, Some(range))
}

fn asked(api: &Api, path: &str, from: u64, range: Option<String>) -> Answer<Option<Content>> {
    if api.is_offline() {
        // Local files are small and supplied whole, like a server ignoring Range.
        let (length, bytes) = api.open(path)?;
        return Ok(Some(Content {
            partial: false,
            revision: Some(1),
            length,
            from: 0,
            sha256: None,
            bytes,
        }));
    }
    let mut request = api
        .request("GET", path)
        .header("Accept-Encoding", "identity");
    if let Some(range) = range {
        request = request.header("Range", range);
    }
    let response = match api.send(request, SendBody::none()) {
        Err(CallError::Refused(refused)) if refused.status == 416 => return Ok(None),
        response => response?,
    };
    let status = response.status().as_u16();
    if status == 204 {
        return Ok(None);
    }
    let number = |name: &str| header(&response, name).and_then(|value| value.parse().ok());
    let from = if status == 206 { from } else { 0 };
    let left: Option<u64> = number("content-length");
    let sha256 = header(&response, "repr-digest").and_then(|digests| sha256_in(&digests));
    Ok(Some(Content {
        partial: status == 206,
        sha256,
        revision: number("x-content-revision").map(|revision: u64| revision as i64),
        length: left.map(|left| left + from),
        from,
        bytes: Box::new(response.into_body().into_reader()),
    }))
}

/// The SHA-256 among the digests of a `Repr-Digest` header, in hexadecimal digits.
fn sha256_in(digests: &str) -> Option<String> {
    let digests = digests.split(',').map(str::trim);
    let digest = digests
        .filter_map(|digest| digest.strip_prefix("sha-256=:"))
        .find_map(|digest| STANDARD.decode(digest.strip_suffix(':')?).ok())?;
    (digest.len() == 32).then(|| digest.iter().map(|byte| format!("{byte:02x}")).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Client,
        testing::{answer, workspace},
    };
    use std::io::Cursor;

    #[test]
    fn the_hash_is_read_from_the_digests() {
        let known = "sha-512=:AA==:, sha-256=:ungWv48Bz+pBQUDeXa4iI7ADYaOWF3qctBD/YfIAFa0=:";
        let abc = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        assert_eq!(sha256_in(known).as_deref(), Some(abc));
        for other in ["", "sha-256=ungW", "sha-256=:ungW:", "sha-512=:AA==:"] {
            assert_eq!(sha256_in(other), None, "{other}");
        }
    }

    #[test]
    fn the_last_part_waits_for_the_caller() {
        let begun = r#"{"id":"u","url":"/workspace-api/uploads/u","size":10,"offset":0,"partSize":4,"expiresAt":1,"finished":false,"fileId":"f"}"#;
        let kept = begun.replace("\"offset\":0", "\"offset\":4");
        let (address, asked) = workspace(vec![
            answer("200 OK", "", begun),
            answer("204 No Content", "Upload-Offset: 4\r\n", ""),
            answer("409 Conflict", "", r#"{"code":"conflict"}"#),
            answer("200 OK", "", &kept),
            answer("204 No Content", "Upload-Offset: 8\r\n", ""),
            answer("200 OK", "Upload-Offset: 10\r\n", "{}"),
        ]);
        let api = Api::new(&Client::default(), address, None, "en-US");
        let to = Destination {
            file: Some("f".into()),
            ..Default::default()
        };
        let mut upload = Upload::begin(&api, &to, 10, "00").unwrap();
        assert_eq!(upload.last(), 8);
        let mut file = Cursor::new(b"0123456789".to_vec());
        // The server keeps less than was sent, is asked where it stands, and gets the rest.
        assert_eq!(
            upload.send(&api, &mut file, 8, None, &mut |_| true),
            Ok(true)
        );
        assert!(upload.offset == 8 && !upload.finished);
        assert_eq!(
            upload.send(&api, &mut file, 10, Some(7), &mut |_| true),
            Ok(true)
        );
        assert!(upload.finished);
        let asked: Vec<_> = asked.try_iter().collect();
        assert!(asked[1].ends_with("\r\n\r\n01234567"), "{}", asked[1]);
        assert!(asked[4].ends_with("\r\n\r\n4567"), "{}", asked[4]);
        assert!(asked[5].ends_with("\r\n\r\n89"), "{}", asked[5]);
        assert!(
            asked[5].contains("upload-if-revision: 7\r\n"),
            "{}",
            asked[5]
        );
        assert!(!asked[4].contains("upload-if-revision"), "{}", asked[4]);
        let whole = |size| Upload {
            size,
            ..upload.clone()
        };
        assert_eq!([0, 1, 4, 5].map(|size| whole(size).last()), [0, 0, 0, 4]);
    }

    #[test]
    fn a_part_ends_where_the_caller_says_and_can_come_from_the_file_itself() {
        let (address, asked) = workspace(vec![
            answer("204 No Content", "Upload-Offset: 200000\r\n", ""),
            answer(
                "412 Precondition Failed",
                "",
                r#"{"code":"precondition_failed","detail":{"reason":"revision"}}"#,
            ),
            // Two parts that never come to their end.
            String::new(),
            String::new(),
        ]);
        let api = Api::new(&Client::default(), address, None, "en-US");
        let mut upload = Upload {
            id: "u".into(),
            size: 1_000_000,
            offset: 100_000,
            part_size: 1,
            finished: false,
            file_id: "f".into(),
        };
        assert_eq!(upload.take(&api, 50, 100_000, 7), Ok(()));
        assert_eq!(upload.offset, 200_000);
        let refused = upload.take(&api, 0, 10, 7);
        assert!(matches!(refused, Err(CallError::Refused(refused)) if refused.status == 412));
        let asked = asked.recv().unwrap();
        assert!(asked.contains("upload-reuse: 50-100049\r\n"), "{asked}");
        // Whoever pauses does not wait for the end of a part.
        let mut file = Cursor::new(vec![7; 1_000_000]);
        let mut heard = vec![];
        let sent = upload.send(&api, &mut file, 999_999, None, &mut |at| {
            heard.push(at);
            at < 300_000
        });
        assert_eq!(sent, Ok(false));
        assert!(
            heard.len() > 2 && *heard.last().unwrap() < 400_000,
            "{heard:?}"
        );
        // The file became shorter while it was read.
        let mut file = Cursor::new(vec![7; 300_000]);
        let sent = upload.send(&api, &mut file, 999_999, None, &mut |_| true);
        assert!(matches!(sent, Err(CallError::Unreadable(_))), "{sent:?}");
    }

    #[test]
    fn a_download_begins_where_it_is_told_and_says_its_version() {
        let (address, asked) = workspace(vec![
            answer(
                "206 Partial Content",
                "X-Content-Revision: 7\r\nContent-Range: bytes 4-9/10\r\n",
                "456789",
            ),
            answer("200 OK", "X-Content-Revision: 8\r\n", "whole"),
            answer("204 No Content", "", ""),
        ]);
        let api = Api::new(&Client::default(), address, None, "en-US");
        let mut rest = content(&api, "f", 4).unwrap().unwrap();
        let mut text = String::new();
        rest.bytes.read_to_string(&mut text).unwrap();
        assert_eq!(
            (rest.revision, rest.length, rest.from),
            (Some(7), Some(10), 4)
        );
        assert!(rest.partial);
        assert_eq!(text, "456789");
        assert!(asked.recv().unwrap().contains("range: bytes=4-\r\n"));
        let whole = content(&api, "f", 4).unwrap().unwrap();
        assert!(!whole.partial);
        assert_eq!(
            (whole.revision, whole.length, whole.from),
            (Some(8), Some(5), 0)
        );
        assert!(content(&api, "f", 0).unwrap().is_none());
    }

    #[test]
    fn a_part_in_the_middle_is_asked_for_by_its_first_and_last_byte() {
        let reply = || {
            answer(
                "206 Partial Content",
                "X-Content-Revision: 7\r\nContent-Range: bytes 4-6/10\r\n",
                "456",
            )
        };
        let (address, asked) = workspace(vec![reply(), reply()]);
        let api = Api::new(&Client::default(), address, None, "en-US");
        let part = content_in(&api, "f", 4..7).unwrap().unwrap();
        assert_eq!((part.from, part.length), (4, Some(7)));
        assert!(asked.recv().unwrap().contains("range: bytes=4-6\r\n"));
        let part = version_content_in(&api, "f", Some("7"), 4..7)
            .unwrap()
            .unwrap();
        assert_eq!(part.revision, Some(7));
        let request = asked.recv().unwrap();
        assert!(request.contains("/content?docVersion=7 "));
        assert!(request.contains("range: bytes=4-6\r\n"));
    }
}
