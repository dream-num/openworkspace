//! What of the page's questions is kept on the computer, and under which name.

use super::{
    Gate, documents,
    http::{Content, Question, Reply},
};
use crate::kept;
use std::borrow::Cow;
use ureq::http::HeaderMap;

/// `CONTENT_MAY_KEEP` in `platform/core/src/api.ts`: what a protected place holds comes without it.
const MAY_KEEP: &str = "X-Content-May-Keep";
/// By which the page knows whose it is (`CLIENT_META` in `platform/core/src/client-line.ts`).
const META: &str = "open-workspace-client";

#[derive(Debug, PartialEq)]
pub(super) enum Keep {
    No,
    /// The page itself and what it is made of. It is the same for everybody, so it lies under the workspace's address and
    /// stays when a person clears what is theirs. `true` for what never changes under its name.
    Page(String, bool),
    /// What a document holds beside its content. It is kept only where the workspace says so.
    Content(String, bool),
    /// What an editor cannot open without.
    Last(String),
    /// What the client reads too, by the names that it has there.
    Read(String, String),
}

impl Keep {
    pub fn of(asked: &Question) -> Self {
        let (parts, path) = (asked.parts(), asked.path.as_str());
        let reads = asked.method == "GET";
        let hash = |what: &str| kept::name_of(what, &asked.body);
        match parts[..] {
            ["workspace-api", "capabilities", id] if asked.method == "POST" => {
                let may =
                    asked.header("Idempotency-Key").is_none() && kept::may_be_kept(id, &asked.body);
                if may {
                    Self::Read(id.to_owned(), hash(id))
                } else {
                    Self::No
                }
            }
            ["workspace-api", ..] if reads && kept::is_kept_route(path) => {
                Self::Read(String::new(), path.to_owned())
            }
            ["workspace-api", "server"] | ["workspace-api", "office", "license"] if reads => {
                Self::Last(format!("page {path}"))
            }
            ["workspace-api", "files", file, "unit"] if asked.method == "POST" => {
                Self::Last(documents::names_of(file) + "unit")
            }
            // What a person may do in a document. The question names it in its body.
            ["universer-api", "authz", ..] if asked.method == "POST" => {
                match unit_of(&asked.body) {
                    Some(unit) => Self::Last(documents::names_of(&unit) + &hash(asked.plain())),
                    None => Self::No,
                }
            }
            // The cells of a sheet, which the document itself only names. Changed ones get another name.
            [
                "universer-api",
                "snapshot",
                "block",
                _,
                "unit",
                unit,
                "block",
                _,
            ] if reads => Self::Content(documents::names_of(unit) + asked.plain(), true),
            ["universer-api", "snapshot", _, "unit", unit, "resources"] if reads => {
                Self::Content(documents::names_of(unit) + path, false)
            }
            // An uploaded file as it is. A player that seeks in a film asks for a part of it, and gets that from there.
            ["workspace-api", "files", file, "content"]
                if reads && !path.contains('?') && asked.header("Range").is_none() =>
            {
                Self::Content(documents::whole(file), false)
            }
            // A picture, and where it is. Its address names the document it is in.
            ["universer-api", "file", _, what @ ("download" | "sign-url")] if reads => {
                match asked.value("unitID") {
                    Some(unit) => Self::Content(
                        documents::names_of(&unit) + asked.plain(),
                        what == "download",
                    ),
                    None => Self::No,
                }
            }
            ["universer-api", "comment", "unit", unit, ..] if reads => {
                Self::Content(documents::names_of(unit) + path, false)
            }
            ["workspace-api" | "universer-api" | "client", ..] => Self::No,
            // The one page is the same whatever its address asks of it.
            [""] if reads => Self::Page("page /".into(), false),
            ["assets", ..] if reads => Self::Page(format!("page {}", asked.plain()), true),
            _ if reads => Self::Page(format!("page {path}"), false),
            _ => Self::No,
        }
    }

    pub fn is_for_good(&self) -> bool {
        matches!(self, Self::Page(_, true) | Self::Content(_, true))
    }

    fn is_entry(&self) -> bool {
        matches!(self, Self::Page(name, _) if name == "page /")
    }

    /// Older caches contain the web view's negotiated response. An upstream proxy can
    /// also compress a fresh page. Decode before storing or inserting the client meta tag.
    pub(super) fn readable(&self, mut reply: Reply) -> Result<Reply, ()> {
        if !self.is_entry() || reply.status != 200 {
            return Ok(reply);
        }
        let decoded = reply.decoded().ok_or(())?;
        std::str::from_utf8(&decoded).map_err(drop)?;
        if let Cow::Owned(bytes) = decoded {
            reply.body = Content::Whole(bytes);
            reply
                .headers
                .retain(|(key, _)| !key.eq_ignore_ascii_case("content-encoding"));
        }
        Ok(reply)
    }
}

/// The document that a question about rights is about: `unitID`, alone or in each of several.
fn unit_of(body: &[u8]) -> Option<String> {
    let body: serde_json::Value = serde_json::from_slice(body).ok()?;
    let unit = body["unitID"].as_str();
    let unit = unit.or_else(|| body["requests"][0]["unitID"].as_str())?;
    Some(unit.to_owned())
}

/// Whether the workspace lets this computer keep what it sent.
pub(super) fn may_keep(reply: &Reply) -> bool {
    reply.header(MAY_KEEP) == Some("1")
}
/// Whether a refusal only says to come again later.
pub(super) fn waited(status: u16) -> bool {
    [408, 425, 429].contains(&status)
}

/// What of a question's head goes on to the workspace. The page's cookie and its origin are of this computer.
pub(super) fn goes_on(header: &str) -> bool {
    let header = header.to_ascii_lowercase();
    header.starts_with("x-")
        || [
            "accept",
            "accept-encoding",
            "accept-language",
            "authorization",
            "content-type",
            "idempotency-key",
            "if-none-match",
            "if-range",
            "last-event-id",
            "range",
            "user-agent",
        ]
        .contains(&header.as_str())
}
/// What of an answer's head goes on to the page: all but what is of the connection, of the session or of the
/// workspace's own address.
pub(super) fn headers(all: &HeaderMap) -> Vec<(String, String)> {
    let stays = |name: &str| {
        [
            "connection",
            "keep-alive",
            "transfer-encoding",
            "set-cookie",
            "strict-transport-security",
        ]
        .contains(&name)
    };
    let all = all.iter().filter(|(name, _)| !stays(name.as_str()));
    all.filter_map(|(name, value)| Some((name.to_string(), value.to_str().ok()?.to_owned())))
        .collect()
}

impl Gate {
    /// Whose it is in the store, and its name there.
    fn place<'a>(&'a self, keep: &'a Keep) -> Option<(String, &'a str)> {
        let account = self.0.kept.account().to_owned();
        match keep {
            Keep::No => None,
            Keep::Page(name, _) => Some((self.0.api.address().to_string(), name)),
            Keep::Content(name, _) | Keep::Last(name) | Keep::Read(_, name) => {
                Some((account, name))
            }
        }
    }
    pub(super) fn is_kept(&self, keep: &Keep) -> bool {
        let place = self.place(keep);
        place.is_some_and(|(account, name)| self.0.kept.store().has(&account, name))
    }
    pub(super) fn kept_reply(&self, keep: &Keep) -> Option<Reply> {
        if let Keep::Read(id, name) = keep {
            return Some(Reply::json(self.0.kept.last(id, name)?.into_bytes()));
        }
        let (account, name) = self.place(keep)?;
        let mut kept = self.0.kept.store().bytes(&account, name)?;
        let end = kept.iter().position(|byte| *byte == b'\n')?;
        let headers = serde_json::from_slice(&kept[..end]).ok()?;
        kept.drain(..=end);
        let reply = Reply {
            status: 200,
            headers,
            body: Content::Whole(kept),
        };
        Some(self.dressed(keep, keep.readable(reply).ok()?))
    }
    /// Keeps an answer, or takes away what was kept where the person may not have it any more.
    pub(super) fn keep_reply(&self, keep: &Keep, reply: &Reply) {
        let Some((account, name)) = self.place(keep) else {
            return;
        };
        let store = self.0.kept.store();
        if [403, 404, 410].contains(&reply.status) {
            if matches!(keep, Keep::Read(..)) {
                return self.0.kept.refused(name);
            }
            return store.drop_answer(&account, name);
        }
        // A new original can be too large to keep, or no longer available in full.
        // Do not silently preview the older copy the next time the line is down.
        if matches!(keep, Keep::Content(..))
            && (200..300).contains(&reply.status)
            && (reply.status != 200
                || matches!(reply.body, Content::Comes(_))
                || reply.header("Content-Range").is_some())
        {
            return store.drop_answer(&account, name);
        }
        // What is too large is handed on as it comes, and never here as a whole.
        if reply.status != 200 || matches!(reply.body, Content::Comes(_)) {
            return;
        }
        let control = reply.header("Cache-Control").unwrap_or_default();
        let may = match keep {
            Keep::Content(..) => documents::keeps_documents(store) && may_keep(reply),
            Keep::Page(..) => !control.contains("no-store"),
            _ => true,
        };
        if !may {
            return store.drop_answer(&account, name);
        }
        if let Keep::Read(id, name) = keep {
            if let Some(bytes) = reply.decoded()
                && let Ok(text) = std::str::from_utf8(&bytes)
            {
                self.0.kept.heard(id, name, text);
            }
            return;
        }
        let mut kept = serde_json::to_vec(&reply.headers).expect("they are texts");
        kept.push(b'\n');
        kept.extend_from_slice(reply.whole());
        store.keep_bytes(&account, name, &kept);
    }
    /// The page learns that the client stands behind it, and at which address other people find what it links to. A view
    /// asks for it each time: it could not tell that the page is another one by now. What the page is made of it asks for
    /// again after a week, which is how the store knows that somebody still uses it.
    pub(super) fn dressed(&self, keep: &Keep, mut reply: Reply) -> Reply {
        if reply.status == 200 && matches!(keep, Keep::Page(_, true)) {
            reply.set("Cache-Control", "private, max-age=604800");
        }
        let Content::Whole(body) = &mut reply.body else {
            return reply;
        };
        if keep.is_entry() && reply.status == 200 {
            let there = self.0.api.address();
            let head = b"<head>";
            if let Some(start) = body.windows(head.len()).position(|part| part == head) {
                let at = start + head.len();
                let meta = format!("<meta name=\"{META}\" content=\"{there}\">");
                body.splice(at..at, meta.bytes());
            }
            let goes = ["etag", "last-modified", "accept-ranges"];
            let goes = |name: &str| goes.iter().any(|one| name.eq_ignore_ascii_case(one));
            reply.headers.retain(|(name, _)| !goes(name));
            reply.set("Cache-Control", "no-store");
        }
        reply
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asked(method: &str, path: &str, body: &str) -> Keep {
        Keep::of(&Question {
            method: method.into(),
            path: path.into(),
            headers: vec![],
            body: body.into(),
        })
    }

    #[test]
    fn each_question_has_its_name() {
        let page = |name: &str, good| Keep::Page(name.into(), good);
        assert_eq!(
            asked("GET", "/?pack=slack&client=a", ""),
            page("page /", false)
        );
        assert_eq!(
            asked("GET", "/assets/x-1.js?a", ""),
            page("page /assets/x-1.js", true)
        );
        assert_eq!(
            asked("GET", "/favicon.svg?v=3", ""),
            page("page /favicon.svg?v=3", false)
        );
        // The names the client itself has for them.
        assert_eq!(
            asked("GET", "/workspace-api/files/a", ""),
            Keep::Read("".into(), "/workspace-api/files/a".into())
        );
        let body = r#"{"id":"a"}"#;
        assert_eq!(
            asked(
                "POST",
                "/workspace-api/capabilities/chat.conversation.list",
                body
            ),
            Keep::Read(
                "chat.conversation.list".into(),
                kept::name_of("chat.conversation.list", body.as_bytes())
            )
        );
        for (method, path) in [
            ("POST", "/workspace-api/capabilities/chat.message.send"),
            ("PATCH", "/workspace-api/files/a"),
            ("GET", "/workspace-api/files/a/content?version=2"),
            ("POST", "/universer-api/user/session-ticket"),
            ("GET", "/universer-api/history/a/list"),
            ("GET", "/universer-api/file/p/download"),
        ] {
            assert_eq!(asked(method, path, "{}"), Keep::No, "{method} {path}");
        }
    }

    #[test]
    fn what_is_of_a_document_goes_with_it() {
        for (method, path, body) in [
            ("GET", "/universer-api/snapshot/block/2/unit/a/block/b1", ""),
            ("GET", "/universer-api/snapshot/2/unit/a/resources?x=1", ""),
            ("GET", "/universer-api/file/p/download?unitID=a", ""),
            ("GET", "/universer-api/comment/unit/a/list?x=1", ""),
            ("GET", "/workspace-api/files/a/content", ""),
            ("POST", "/workspace-api/files/a/unit", ""),
            (
                "POST",
                "/universer-api/authz/-/object/-/batch_allowed",
                r#"{"requests":[{"unitID":"a"}]}"#,
            ),
        ] {
            let name = match asked(method, path, body) {
                Keep::Content(name, _) | Keep::Last(name) => name,
                other => panic!("{path}: {other:?}"),
            };
            assert!(name.starts_with(&documents::names_of("a")), "{name}");
        }
    }
}
