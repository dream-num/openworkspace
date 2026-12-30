//! The answers that the client gives again where the workspace cannot be reached. `Api` asks here at the one place that
//! every read goes through, so no app has to do anything for it, and which reads are left out is in
//! `api/not-kept.txt`.

use crate::{CallError, Store, api::Answer};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    borrow::Cow,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering::Relaxed},
    },
    time::{Instant, SystemTime, UNIX_EPOCH},
};

/// How long after a call that nothing answered the kept answers come at once. Without it each one would wait until its
/// own connection is given up, which takes seconds where a network swallows what is sent.
const LOST_MS: u64 = 10_000;

/// Where the answers to one account are, and who is told that an old one was given.
#[derive(Clone)]
pub struct Kept(Arc<Inner>);
struct Inner {
    store: Store,
    account: String,
    old: Box<dyn Fn() + Send + Sync>,
    /// Counts from here, since a clock that is set would mislead.
    began: Instant,
    /// Until when the workspace counts as out of reach.
    lost: AtomicU64,
    /// Nothing more is kept: the session ended, and what is still on its way would stay behind.
    over: AtomicBool,
}

impl Kept {
    /// `old` hears each time that an answer of before is given instead of a new one: what shows it reads it again once
    /// the workspace answers.
    pub fn new(store: Store, account: String, old: impl Fn() + Send + Sync + 'static) -> Self {
        Self(Arc::new(Inner {
            store,
            account,
            old: Box::new(old),
            began: Instant::now(),
            lost: AtomicU64::new(0),
            over: AtomicBool::new(false),
        }))
    }

    pub(crate) fn store(&self) -> &Store {
        &self.0.store
    }
    pub(crate) fn account(&self) -> &str {
        &self.0.account
    }

    fn now(&self) -> u64 {
        self.0.began.elapsed().as_millis() as u64
    }
    fn is_lost(&self) -> bool {
        self.now() < self.0.lost.load(Relaxed)
    }
    /// The workspace answers, as the live channel notices first.
    pub fn found(&self) {
        self.0.lost.store(0, Relaxed);
    }

    /// Keeps nothing from now on, also of what was asked before.
    pub fn end(&self) {
        self.0.over.store(true, Relaxed);
    }
    fn is_over(&self) -> bool {
        self.0.over.load(Relaxed)
    }

    /// Asks, and keeps the answer under `name`. Where nothing answers, the last one kept is given.
    pub(crate) fn or_last(
        &self,
        id: &str,
        name: &str,
        ask: impl FnOnce() -> Answer<String>,
    ) -> Answer<String> {
        if self.is_lost()
            && let Some(last) = self.last(id, name)
        {
            (self.0.old)();
            return Ok(last);
        }
        let answer = ask();
        match &answer {
            Ok(text) => {
                self.found();
                self.heard(id, name, text);
            }
            Err(error) if error.is_out_of_reach() => {
                self.0.lost.store(self.now() + LOST_MS, Relaxed);
                if let Some(last) = self.last(id, name) {
                    (self.0.old)();
                    return Ok(last);
                }
            }
            // It is gone, or no longer for this person: nor is what was kept of it.
            Err(CallError::Refused(refused)) if [403, 404, 410].contains(&refused.status) => {
                self.refused(name);
            }
            Err(_) => {}
        }
        answer
    }

    /// Keeps an answer, and heeds what it says of others that are kept.
    pub(crate) fn heard(&self, id: &str, name: &str, text: &str) {
        if self.is_over() {
            return;
        }
        for file in restricted(name, text) {
            self.drop_content(&file);
        }
        let kept = without_what_vanishes(id, text);
        let store = &self.0.store;
        store.keep_bytes(&self.0.account, name, kept.as_bytes());
    }

    /// A refusal of the file itself also withdraws its previously cached original.
    pub(crate) fn refused(&self, name: &str) {
        self.0.store.drop_answer(&self.0.account, name);
        if let Some(file) = name.strip_prefix("/workspace-api/files/")
            && !file.is_empty()
            && !file.contains(['/', '?'])
        {
            self.drop_content(file);
        }
    }

    /// Throws away what a file holds and how it looks, of every version.
    pub(crate) fn drop_content(&self, file: &str) {
        for begins in [
            format!("bytes /workspace-api/files/{file}/"),
            crate::gate::names_of(file),
        ] {
            self.0.store.drop_answers(&self.0.account, &begins);
        }
    }

    /// The last answer kept, without asking.
    pub(crate) fn last(&self, id: &str, name: &str) -> Option<String> {
        let kept = self.0.store.bytes(&self.0.account, name)?;
        let kept = String::from_utf8(kept).ok()?;
        Some(without_what_vanishes(id, &kept).into_owned())
    }

    /// The same for a small file, such as a picture, and its media type.
    pub(crate) fn bytes_or_last(
        &self,
        path: &str,
        ask: impl FnOnce() -> Answer<Bytes>,
    ) -> Answer<(String, Vec<u8>)> {
        let name = format!("bytes {path}");
        let last = || {
            let kept = self.0.store.bytes(&self.0.account, &name)?;
            let end = kept.iter().position(|byte| *byte == b'\n')?;
            let kind = String::from_utf8(kept[..end].to_vec()).ok()?;
            Some((kind, kept[end + 1..].to_vec()))
        };
        if self.is_lost()
            && let Some(last) = last()
        {
            (self.0.old)();
            return Ok(last);
        }
        match ask() {
            Ok(Bytes { kind, bytes, may }) => {
                if may && !self.is_over() {
                    let mut kept = format!("{kind}\n").into_bytes();
                    kept.extend_from_slice(&bytes);
                    self.0.store.keep_bytes(&self.0.account, &name, &kept);
                } else {
                    self.0.store.drop_answer(&self.0.account, &name);
                }
                Ok((kind, bytes))
            }
            Err(error) if error.is_out_of_reach() => {
                last().ok_or(error).inspect(|_| (self.0.old)())
            }
            Err(error) => {
                self.0.store.drop_answer(&self.0.account, &name);
                Err(error)
            }
        }
    }
}

/// A small file, and whether it may be kept.
pub(crate) struct Bytes {
    pub kind: String,
    pub bytes: Vec<u8>,
    pub may: bool,
}

/// The name of an answer by what was asked, for a caller that has none for it.
pub(crate) fn name_of(id: &str, body: &[u8]) -> String {
    let hash: String = Sha256::digest(body)[..16]
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    format!("{id} #{hash}")
}

/// Whether the answer to this may be kept: the capability only reads, and nobody searches in it.
pub(crate) fn may_be_kept(id: &str, body: &[u8]) -> bool {
    match ows_api::kept(id) {
        None => false,
        Some([]) => true,
        Some(typed) => serde_json::from_slice(body).is_ok_and(|input: Value| {
            typed.iter().all(|field| match &input[*field] {
                Value::Null => true,
                Value::String(text) => text.trim().is_empty(),
                Value::Array(words) => words.is_empty(),
                _ => false,
            })
        }),
    }
}

/// The plain routes whose answer is kept: who is signed in, what the workspace can do, and the catalog of files. What
/// a file holds is another route.
pub(crate) fn is_kept_route(path: &str) -> bool {
    let Some(path) = path.strip_prefix("/workspace-api/") else {
        // Where the pictures of the templates are, which are kept too.
        return path == "/starter-covers.json";
    };
    let file = |rest: &str| !rest.is_empty() && !rest.contains(['/', '?']);
    ["session", "files", "capabilities"].contains(&path)
        || path.starts_with("capabilities?availability=")
        || path.strip_prefix("files/").is_some_and(file)
}

/// Drive requires download permission to preview an upload. A mounted source
/// has its own rules and can allow a preview without allowing a download.
fn restricted(path: &str, text: &str) -> Vec<String> {
    if !path.starts_with("/workspace-api/files")
        || !(text.contains("\"protected\"") || text.contains("\"canDownload\""))
    {
        return vec![];
    }
    let answer = serde_json::from_str(text).unwrap_or_default();
    let files = match answer {
        Value::Array(files) => files,
        file => vec![file],
    };
    files
        .iter()
        .filter(|file| {
            file["protected"] == true
                || (file["kind"] == "upload"
                    && file["source"].is_null()
                    && file["capabilities"]["canDownload"] == false)
        })
        .filter_map(|file| file["id"].as_str().map(str::to_owned))
        .collect()
}

/// A conversation without what may not outlive its time: the messages of an ephemeral one, which are never written to
/// the computer, and those whose time has come since.
fn without_what_vanishes<'a>(id: &str, text: &'a str) -> Cow<'a, str> {
    if !id.starts_with("chat.")
        || !(text.contains("\"ephemeral\"") || text.contains("\"expiresAt\""))
    {
        return text.into();
    }
    let Ok(mut answer) = serde_json::from_str(text) else {
        return text.into();
    };
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_millis() as i64);
    if vanishes(&answer, now) {
        return "null".into();
    }
    take_out(&mut answer, now);
    answer.to_string().into()
}
/// Whether it is a message that is not kept, or not any more.
fn vanishes(value: &Value, now: i64) -> bool {
    let said = value.get("sentAt").is_some();
    let ephemeral = value["ephemeral"].is_object();
    let over = value["expiresAt"].as_i64().is_some_and(|at| at <= now);
    said && (ephemeral || over)
}
fn take_out(value: &mut Value, now: i64) {
    match value {
        Value::Array(all) => {
            all.retain(|one| !vanishes(one, now));
            all.iter_mut().for_each(|one| take_out(one, now));
        }
        Value::Object(fields) => {
            // The list of conversations shows the beginning of the last message.
            if fields.get("kind").is_some_and(|kind| kind == "ephemeral") {
                fields.remove("last");
            }
            fields.retain(|_, one| !vanishes(one, now));
            fields.values_mut().for_each(|one| take_out(one, now));
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn what_reads_is_kept_and_a_search_is_not() {
        let may = |id: &str, body: Value| may_be_kept(id, body.to_string().as_bytes());
        assert!(may("chat.message.list", json!({ "conversation": "a" })));
        assert!(may(
            "mail.message.search",
            json!({ "folder": "inbox", "text": "" })
        ));
        assert!(!may(
            "mail.message.search",
            json!({ "folder": "inbox", "text": "tax" })
        ));
        for id in [
            "chat.message.send",
            "office.doc.read",
            "models.key.get",
            "rtc.call.ringing",
        ] {
            assert!(!may(id, json!({})), "{id}");
        }
        for path in [
            "session",
            "files",
            "files/a-b",
            "capabilities?availability=a.b",
        ] {
            assert!(is_kept_route(&format!("/workspace-api/{path}")), "{path}");
        }
        for path in [
            "files/a/content",
            "files/a?x=1",
            "files/",
            "identity/browsers",
        ] {
            assert!(!is_kept_route(&format!("/workspace-api/{path}")), "{path}");
        }
        assert!(is_kept_route("/starter-covers.json") && !is_kept_route("/index.html"));
    }

    #[test]
    fn what_was_said_in_an_ephemeral_conversation_is_never_kept() {
        let far = i64::MAX;
        let list = json!([
            { "id": "a", "kind": "ephemeral", "ephemeral": {}, "last": { "sentAt": 1, "expiresAt": far, "snippet": "secret" } },
            { "id": "b", "kind": "direct", "last": { "sentAt": 1, "expiresAt": far, "snippet": "soon" } },
            { "id": "c", "kind": "direct", "last": { "sentAt": 1, "expiresAt": 2, "snippet": "over" } },
        ]);
        let kept = without_what_vanishes("chat.conversation.list", &list.to_string()).into_owned();
        assert!(
            !kept.contains("secret") && !kept.contains("over") && kept.contains("soon"),
            "{kept}"
        );
        assert_eq!(
            serde_json::from_str::<Value>(&kept)
                .unwrap()
                .as_array()
                .unwrap()
                .len(),
            3
        );
        let posts = json!({ "messages": [
            { "id": "1", "sentAt": 1, "text": "secret", "ephemeral": { "expiresAt": far } },
            { "id": "2", "sentAt": 1, "text": "stays" },
        ], "root": { "sentAt": 1, "text": "over", "expiresAt": 2 } });
        let kept = without_what_vanishes("chat.message.list", &posts.to_string()).into_owned();
        assert!(
            !kept.contains("secret") && !kept.contains("over") && kept.contains("stays"),
            "{kept}"
        );
        // Elsewhere the same word says something else, such as when a link ends.
        let link = json!({ "sentAt": 1, "expiresAt": 2 }).to_string();
        assert_eq!(without_what_vanishes("drive.publiclink.get", &link), link);
    }
}
