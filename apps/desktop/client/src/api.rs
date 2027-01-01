//! Calls as the person who is signed in. Each blocks; the application makes them off its main thread. The session's
//! cookie goes to its own address alone, and a path never leaves that address.

use crate::{
    Address, Client, Session,
    kept::{self, Kept},
};
use flate2::read::GzDecoder;
use ows_api::Capability;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::Value;
use std::{fmt, io::Read, sync::Arc, time::Duration};
use ureq::{
    Agent, Body, SendBody,
    http::{Request, Response},
};

/// The most a JSON answer may hold. A list is asked for in pages; whatever is larger is a file.
const MOST: u64 = 64 * 1024 * 1024;

/// Why a call has no answer, for the application to say in the person's language.
#[derive(Clone, Debug, PartialEq)]
pub enum CallError {
    /// Nothing answered. What was shown last still can be.
    Offline,
    /// The session ended, or the organization no longer lets the desktop in.
    SignedOut,
    Refused(Box<Refused>),
    /// An answer this client cannot read.
    Unreadable(String),
}

/// The workspace's refusal: `WorkspaceErrorBody` of platform/core/src/errors.ts.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct Refused {
    #[serde(skip)]
    pub status: u16,
    pub code: String,
    /// In the person's language where the server has it, and English otherwise.
    pub message: String,
    pub detail: Value,
    pub retryable: bool,
    /// The capabilities that help further, such as the one that asks for access.
    #[serde(rename = "hintCapabilities")]
    pub hint_capabilities: Vec<String>,
}

impl CallError {
    pub fn code(&self) -> &str {
        match self {
            Self::Refused(refused) => &refused.code,
            _ => "",
        }
    }
    /// Whether the same call may work later without anyone changing anything.
    pub fn passes(&self) -> bool {
        match self {
            Self::Offline => true,
            Self::Refused(refused) => refused.retryable || refused.status >= 502,
            _ => false,
        }
    }
    /// Whether nothing of the workspace answered: no connection, or a proxy that found nobody behind it. The workspace
    /// itself always says a code.
    pub fn is_out_of_reach(&self) -> bool {
        match self {
            Self::Offline => true,
            Self::Refused(refused) => {
                (502..=504).contains(&refused.status) && refused.code.is_empty()
            }
            _ => false,
        }
    }
}

impl fmt::Display for CallError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Offline => out.write_str("the workspace does not answer"),
            Self::SignedOut => out.write_str("nobody is signed in"),
            Self::Refused(refused) => write!(out, "{}: {}", refused.code, refused.message),
            Self::Unreadable(what) => write!(out, "an answer that cannot be read: {what}"),
        }
    }
}

pub type Answer<T> = Result<T, CallError>;

/// An in-process workspace. There is no transport fallback, even for an unknown request.
pub trait Offline: Send + Sync {
    fn answer(&self, name: &str, input: &Value) -> Answer<Value>;
    fn file(&self, path: &str) -> Answer<(String, Vec<u8>)>;
    fn listen(&self, tell: Box<dyn FnMut(crate::live::Live) -> bool + Send>);
}

/// The session's `Set-Cookie`. It has no `Debug`, so that no log can hold it.
pub struct ViewCookie(pub(crate) String);
impl ViewCookie {
    pub fn header(&self) -> &str {
        &self.0
    }
}

/// How long a connection may bring nothing before it counts as broken.
pub(crate) const STALLED: Duration = Duration::from_secs(if cfg!(test) { 2 } else { 60 });
/// How long a page waits for a connection.
const CONNECT: Duration = Duration::from_secs(8);

/// The workspace, as the person who is signed in. Cheap to clone.
#[derive(Clone)]
pub struct Api(Arc<Inner>);
#[derive(Clone)]
struct Inner {
    agent: Agent,
    offline: Option<Arc<dyn Offline>>,
    address: Address,
    cookie: Option<String>,
    language: String,
    kept: Option<Kept>,
    /// The person left this workspace: it is asked nothing anymore.
    left: bool,
}

impl fmt::Debug for Api {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "Api({})", self.0.address)
    }
}

impl Api {
    /// `session` is none where the workspace has no accounts. `language` is the one the server answers in.
    pub fn new(
        client: &Client,
        address: Address,
        session: Option<&Session>,
        language: impl Into<String>,
    ) -> Self {
        Self(Arc::new(Inner {
            agent: client.agent().clone(),
            offline: None,
            address,
            cookie: session.map(|session| session.cookie().to_owned()),
            language: language.into(),
            kept: None,
            left: false,
        }))
    }

    /// An isolated address gives in-memory caches their own account key.
    pub fn offline(client: &Client, language: &str, workspace: impl Offline + 'static) -> Self {
        let address = Address::parse("https://demo.invalid").expect("the demo address");
        let api = Self::new(client, address, None, language);
        Self(Arc::new(Inner {
            offline: Some(Arc::new(workspace)),
            ..Inner::clone(&api.0)
        }))
    }

    pub fn is_offline(&self) -> bool {
        self.0.offline.is_some()
    }

    pub(crate) fn can_connect(&self) -> bool {
        !self.0.left && !self.is_offline()
    }

    pub(crate) fn local_source(&self) -> Option<&dyn Offline> {
        self.0.offline.as_deref()
    }

    /// For trying the client against a workspace of one's own, with a session made elsewhere.
    #[cfg(any(test, debug_assertions, feature = "testing"))]
    pub fn with_cookie(client: &Client, address: Address, cookie: &str, language: &str) -> Self {
        Self(Arc::new(Inner {
            agent: client.agent().clone(),
            offline: None,
            address,
            cookie: Some(cookie.to_owned()),
            language: language.to_owned(),
            kept: None,
            left: false,
        }))
    }

    /// The language it is answered in, by its tag.
    pub fn language(&self) -> &str {
        &self.0.language
    }
    /// The same, answered in another language.
    pub fn speaking(&self, language: &str) -> Self {
        Self(Arc::new(Inner {
            language: language.to_owned(),
            ..Inner::clone(&self.0)
        }))
    }
    /// The same, which keeps what it reads and gives it again where the workspace cannot be reached.
    pub fn keeping(&self, kept: Kept) -> Self {
        Self(Arc::new(Inner {
            kept: Some(kept),
            ..Inner::clone(&self.0)
        }))
    }
    /// The same without what was kept, for whoever acts on what it reads and not only shows it, as the sync folder.
    pub fn fresh(&self) -> Self {
        Self(Arc::new(Inner {
            kept: None,
            ..Inner::clone(&self.0)
        }))
    }
    /// What stays of it once the person left: it knows no session, and answers whatever is still asked, without asking
    /// anybody, that nobody is signed in.
    pub fn left(&self) -> Self {
        Self(Arc::new(Inner {
            cookie: None,
            kept: None,
            offline: None,
            left: true,
            ..Inner::clone(&self.0)
        }))
    }
    /// Where its answers are kept.
    pub fn kept(&self) -> Option<&Kept> {
        self.0.kept.as_ref()
    }

    pub fn address(&self) -> &Address {
        &self.0.address
    }
    pub(crate) fn cookie(&self) -> Option<&str> {
        self.0.cookie.as_deref()
    }
    /// The session as the cookie a server would set, for the cookie store of a web view that shows this workspace:
    /// kept from scripts, and gone with the store. It goes nowhere else.
    pub fn view_cookie(&self) -> Option<ViewCookie> {
        let encrypted = self.0.address.at("").starts_with("https:");
        let secure = if encrypted { "; Secure" } else { "" };
        self.cookie()
            .map(|cookie| ViewCookie(format!("{cookie}; Path=/; HttpOnly; SameSite=Lax{secure}")))
    }

    pub fn call<C: Capability>(&self, input: &C::Input) -> Answer<C::Output> {
        self.call_as(C::ID, input, None)
    }

    /// A read whose answer is kept under a name of its own, for an input that is another one each time, as one with the
    /// time in it. Names of different things differ.
    pub fn read<C: Capability>(&self, name: &str, input: &C::Input) -> Answer<C::Output> {
        let body = body_of(C::ID, input)?;
        json(C::ID, self.ask(C::ID, body, None, Some(named(C::ID, name))))
    }
    /// The answer that such a read had last, without asking.
    pub fn last<C: Capability>(&self, name: &str) -> Option<C::Output> {
        let kept = self.0.kept.as_ref()?;
        json(C::ID, Ok(kept.last(C::ID, &named(C::ID, name))?)).ok()
    }
    /// Read a delta against the exact snapshot given to the view. Only the reconstructed
    /// answer can go into the offline store. The transfer itself bypasses the response cache.
    pub fn reconcile<C: Capability>(
        &self,
        name: &str,
        input: C::Input,
        previous: Option<C::Output>,
        update: impl FnOnce(&Api, C::Input, Option<C::Output>) -> Answer<C::Output>,
        retain: fn(&C::Output) -> bool,
    ) -> Answer<C::Output>
    where
        C::Output: Serialize,
    {
        let body = body_of(C::ID, &input)?;
        let answer = update(&self.fresh(), input, previous);
        if let Some(kept) = self.kept()
            && kept::may_be_kept(C::ID, &body)
        {
            let name = named(C::ID, name);
            match &answer {
                Ok(value) if retain(value) => {
                    if let Ok(text) = serde_json::to_string(value) {
                        kept.heard(C::ID, &name, &text);
                    }
                }
                Err(error) if error.passes() => {}
                _ => kept.store().drop_answer(kept.account(), &name),
            }
        }
        answer
    }

    /// The last answer of a plain route, without asking.
    pub fn last_of<T: DeserializeOwned>(&self, path: &str) -> Option<T> {
        json(path, Ok(self.0.kept.as_ref()?.last("", path)?)).ok()
    }

    /// A call that may be sent again after a break: the server carries it out once for one `key`.
    pub fn call_once<C: Capability>(&self, input: &C::Input, key: &str) -> Answer<C::Output> {
        self.call_as(C::ID, input, Some(key))
    }

    /// A capability this client has no types for, as one a chat message or a flow names.
    pub fn call_value(&self, id: &str, input: &Value) -> Answer<Value> {
        let named = |part: &str| {
            !part.is_empty()
                && part
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || b"-_".contains(&byte))
        };
        if !id.split('.').all(named) {
            return Err(CallError::Unreadable(format!("{id} names no capability")));
        }
        self.call_as(id, input, None)
    }

    fn call_as<T: DeserializeOwned>(
        &self,
        id: &str,
        input: &impl Serialize,
        key: Option<&str>,
    ) -> Answer<T> {
        json(id, self.ask(id, body_of(id, input)?, key, None))
    }
    /// What stands from here on without an answer's type is there once, and not for every capability.
    fn ask(
        &self,
        id: &str,
        body: Vec<u8>,
        key: Option<&str>,
        name: Option<String>,
    ) -> Answer<String> {
        match &self.0.kept {
            Some(kept) if key.is_none() && kept::may_be_kept(id, &body) => {
                let name = name.unwrap_or_else(|| kept::name_of(id, &body));
                kept.or_last(id, &name, || self.ask_it(id, body, None))
            }
            _ => self.ask_it(id, body, key),
        }
    }
    fn ask_it(&self, id: &str, body: Vec<u8>, key: Option<&str>) -> Answer<String> {
        if let Some(source) = self.local_source() {
            let input = serde_json::from_slice(&body).map_err(|error| unreadable(id, &error))?;
            return source.answer(id, &input).map(|answer| answer.to_string());
        }
        let path = format!("/workspace-api/capabilities/{id}");
        let mut request = self
            .request("POST", &path)
            .header("Content-Type", "application/json");
        if let Some(key) = key {
            request = request.header("Idempotency-Key", key);
        }
        text(self.send(request, SendBody::from_owned_reader(io_of(body)))?)
    }

    /// One of the workspace's plain routes, such as `/workspace-api/session`.
    pub fn get<T: DeserializeOwned>(&self, path: &str) -> Answer<T> {
        if self.is_offline() {
            return self.call_as(path, &Value::Null, None);
        }
        let ask = || {
            self.send(self.request("GET", path), SendBody::none())
                .and_then(text)
        };
        let answer = match &self.0.kept {
            Some(kept) if kept::is_kept_route(path) => kept.or_last("", path, ask),
            _ => ask(),
        };
        json(path, answer)
    }

    pub fn post<T: DeserializeOwned>(&self, path: &str, input: &impl Serialize) -> Answer<T> {
        self.plain("POST", path, input)
    }
    /// Changes what a plain route holds, and leaves what `input` does not name.
    pub fn patch<T: DeserializeOwned>(&self, path: &str, input: &impl Serialize) -> Answer<T> {
        self.plain("PATCH", path, input)
    }
    /// Puts what a plain route holds in the place of what it held.
    pub fn put<T: DeserializeOwned>(&self, path: &str, input: &impl Serialize) -> Answer<T> {
        self.plain("PUT", path, input)
    }
    pub fn delete<T: DeserializeOwned>(&self, path: &str) -> Answer<T> {
        let answer = self.send(self.request("DELETE", path), SendBody::none());
        json(path, answer.and_then(text))
    }

    /// Sends what is no JSON to a plain route, as a recording that is to become text.
    pub fn send_bytes<T: DeserializeOwned>(
        &self,
        path: &str,
        media_type: &str,
        bytes: Vec<u8>,
    ) -> Answer<T> {
        let request = self.request("POST", path);
        let request = request.header("Content-Type", media_type);
        let answer = self.send(request, SendBody::from_owned_reader(io_of(bytes)));
        json(path, answer.and_then(text))
    }

    fn plain<T: DeserializeOwned>(
        &self,
        method: &str,
        path: &str,
        input: &impl Serialize,
    ) -> Answer<T> {
        let request = self
            .request(method, path)
            .header("Content-Type", "application/json");
        let body =
            serde_json::to_vec(input).map_err(|error| CallError::Unreadable(error.to_string()))?;
        let answer = self.send(request, SendBody::from_owned_reader(io_of(body)));
        json(path, answer.and_then(text))
    }

    /// A small file at once, such as a picture, and its media type. `most` is the most bytes that are taken.
    pub fn bytes(&self, path: &str, most: u64) -> Answer<(String, Vec<u8>)> {
        let answer = self.whole(path, most)?;
        Ok((answer.kind, answer.bytes))
    }
    /// The same, kept for the time without a network as far as the server lets it: a portrait is, and so are the content
    /// and the cover of a file that nothing protects, of which the server says so.
    pub fn small_file(&self, path: &str, most: u64) -> Answer<(String, Vec<u8>)> {
        let Some(kept) = &self.0.kept else {
            return self.bytes(path, most);
        };
        kept.bytes_or_last(path, || self.whole(path, most))
    }
    fn whole(&self, path: &str, most: u64) -> Answer<kept::Bytes> {
        if let Some(source) = self.local_source() {
            let (kind, bytes) = source.file(path)?;
            if bytes.len() as u64 > most {
                return Err(CallError::Unreadable(path.to_owned()));
            }
            return Ok(kept::Bytes {
                kind,
                bytes,
                may: false,
            });
        }
        let mut response = self.send(self.request("GET", path), SendBody::none())?;
        let kind = header(&response, "content-type").unwrap_or_default();
        let rule = header(&response, "cache-control").unwrap_or_default();
        let bytes = response
            .body_mut()
            .with_config()
            .limit(most)
            .read_to_vec()
            .map_err(|_| CallError::Unreadable(path.to_owned()))?;
        let may = header(&response, "x-content-may-keep").as_deref() == Some("1")
            || rule.contains("max-age") && !rule.contains("no-store");
        Ok(kept::Bytes { kind, bytes, may })
    }

    /// A file of the page that is asked for again now and then, by the mark it had the last time: the file and its mark,
    /// or nothing where it is still the same. It comes compressed, for it is one of many words.
    pub fn newer(
        &self,
        path: &str,
        mark: Option<&str>,
        most: u64,
    ) -> Answer<Option<(String, Vec<u8>)>> {
        let request = self.request("GET", path).header("Accept-Encoding", "gzip");
        let request = match mark {
            Some(mark) => request.header("If-None-Match", mark),
            None => request,
        };
        let response = match self.send(request, SendBody::none()) {
            Err(CallError::Refused(refused)) if refused.status == 304 => return Ok(None),
            answer => answer?,
        };
        let mark = header(&response, "etag").unwrap_or_default();
        let is_small = header(&response, "content-encoding").as_deref() == Some("gzip");
        let body = response.into_body().into_reader();
        let mut bytes = vec![];
        let read = match is_small {
            true => GzDecoder::new(body).take(most).read_to_end(&mut bytes),
            false => body.take(most).read_to_end(&mut bytes),
        };
        read.map_err(|_| CallError::Offline)?;
        Ok(Some((mark, bytes)))
    }

    /// A picture that lies outside of the workspace, as a form or a message names one. It is asked for as a browser
    /// asks: without the session, and wherever it has moved to.
    pub fn outside(&self, address: &str, most: u64) -> Answer<(String, Vec<u8>)> {
        if !self.can_connect() {
            return Err(CallError::Offline);
        }
        let unreadable = || CallError::Unreadable("a picture outside".to_owned());
        if !address.starts_with("https://") && !address.starts_with("http://") {
            return Err(unreadable());
        }
        let request = self.0.agent.get(address).header("Accept", "image/*");
        let request = request.config().max_redirects(4).build();
        let mut response = request.call().map_err(|_| CallError::Offline)?;
        if !response.status().is_success() {
            return Err(unreadable());
        }
        let kind = header(&response, "content-type").unwrap_or_default();
        let body = response.body_mut().with_config().limit(most);
        let bytes = body.read_to_vec().map_err(|_| unreadable())?;
        Ok((kind, bytes))
    }

    /// A file as it arrives, and its length where the server says it.
    pub fn open(&self, path: &str) -> Answer<(Option<u64>, Box<dyn Read + Send>)> {
        if let Some(source) = self.local_source() {
            let (_, bytes) = source.file(path)?;
            return Ok((
                Some(bytes.len() as u64),
                Box::new(std::io::Cursor::new(bytes)),
            ));
        }
        let request = self.request("GET", path);
        let request = request.header("Accept-Encoding", "identity");
        let response = self.send(request, SendBody::none())?;
        let length = header(&response, "content-length").and_then(|length| length.parse().ok());
        Ok((length, Box::new(response.into_body().into_reader())))
    }

    pub(crate) fn request(&self, method: &str, path: &str) -> ureq::http::request::Builder {
        // A path of the workspace, never an address: what a message or a file names cannot take the cookie elsewhere.
        let path = if path.starts_with('/') && !path.starts_with("//") {
            path
        } else {
            "/"
        };
        let request = Request::builder()
            .method(method)
            .uri(self.0.address.at(path))
            .header("Accept-Language", &self.0.language);
        match &self.0.cookie {
            Some(cookie) => request.header("Cookie", cookie),
            None => request,
        }
    }

    pub(crate) fn send(
        &self,
        request: ureq::http::request::Builder,
        body: SendBody<'_>,
    ) -> Answer<Response<Body>> {
        self.send_for(request, body, None)
    }

    /// Whatever the workspace says to a question of its page, as it is: the page understands a refusal itself. `patience`
    /// is for one that there is another answer to. Fails only where nothing answered.
    pub(crate) fn pass_on(
        &self,
        agent: &Agent,
        asked: ureq::http::request::Builder,
        body: SendBody<'_>,
        patience: Option<Duration>,
    ) -> Result<Response<Body>, ()> {
        if !self.can_connect() {
            return Err(());
        }
        let asked = match self.cookie() {
            Some(cookie) => asked.header("Cookie", cookie),
            None => asked,
        };
        let waits = Some(patience.unwrap_or(STALLED));
        let request = agent
            .configure_request(asked.body(body).map_err(drop)?)
            .allow_non_standard_methods(true)
            .timeout_global(None)
            .timeout_connect(Some(patience.unwrap_or(CONNECT)))
            .timeout_recv_response(waits)
            .timeout_per_read(waits)
            .timeout_per_write(Some(STALLED))
            .build();
        agent.run(request).map_err(drop)
    }

    /// The same with the longest its answer may take to arrive, for one that is silent in between.
    pub(crate) fn send_for(
        &self,
        request: ureq::http::request::Builder,
        body: SendBody<'_>,
        longest: Option<Duration>,
    ) -> Answer<Response<Body>> {
        if self.0.left {
            return Err(CallError::SignedOut);
        }
        if self.is_offline() {
            return Err(CallError::Offline);
        }
        let request = request
            .body(body)
            .map_err(|error| CallError::Unreadable(error.to_string()))?;
        // A file may take long; what must not is the wait for its next byte. A computer that slept finds its connections
        // dead, and nothing else would tell.
        let stalls = longest.is_none().then_some(STALLED);
        let request = self
            .0
            .agent
            .configure_request(request)
            .timeout_global(None)
            .timeout_recv_response(Some(STALLED))
            .timeout_recv_body(longest)
            .timeout_per_read(stalls)
            .timeout_per_write(Some(STALLED))
            .build();
        let mut response = self.0.agent.run(request).map_err(|_| CallError::Offline)?;
        let status = response.status();
        if status.is_success() {
            return Ok(response);
        }
        let text = response
            .body_mut()
            .with_config()
            .limit(1024 * 1024)
            .read_to_string()
            .unwrap_or_default();
        let mut refused: Refused = serde_json::from_str(&text).unwrap_or_default();
        refused.status = status.as_u16();
        Err(if status == 401 || refused.code == "unauthenticated" {
            CallError::SignedOut
        } else {
            CallError::Refused(Box::new(refused))
        })
    }
}

pub(crate) fn header(response: &Response<Body>, name: &str) -> Option<String> {
    Some(response.headers().get(name)?.to_str().ok()?.to_owned())
}

fn body_of(id: &str, input: &impl Serialize) -> Answer<Vec<u8>> {
    serde_json::to_vec(input).map_err(|error| CallError::Unreadable(format!("{id}: {error}")))
}
/// The name of an answer that its reader names. `name_of` puts a `#` there.
fn named(id: &str, name: &str) -> String {
    format!("{id} {name}")
}

fn io_of(bytes: Vec<u8>) -> std::io::Cursor<Vec<u8>> {
    std::io::Cursor::new(bytes)
}

fn text(mut response: Response<Body>) -> Answer<String> {
    let read = response.body_mut().with_config().limit(MOST);
    read.read_to_string().map_err(|_| CallError::Offline)
}

fn json<T: DeserializeOwned>(what: &str, answer: Answer<String>) -> Answer<T> {
    let text = answer?;
    let text = if text.is_empty() { "null" } else { &text };
    serde_json::from_str(text).map_err(|error| unreadable(what, &error))
}
fn unreadable(what: &str, error: &serde_json::Error) -> CallError {
    CallError::Unreadable(format!("{what}: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{answer, workspace};
    use ows_api::notifications::{NotificationCount, NotificationCountInput};

    fn api(answers: Vec<String>) -> (Api, std::sync::mpsc::Receiver<String>) {
        let (address, asked) = workspace(answers);
        let person =
            serde_json::from_str(r#"{"user":{"id":"ada","name":"Ada"},"endsAt":1}"#).unwrap();
        let session = Session::new(address.clone(), "ow_session=token".into(), person);
        (
            Api::new(&Client::default(), address, Some(&session), "zh-CN"),
            asked,
        )
    }

    #[test]
    fn a_capability_is_called_as_the_person_and_later_fields_are_ignored() {
        let (api, asked) = api(vec![answer("200 OK", "", r#"{"unread":3,"later":[1]}"#)]);
        let answer = api
            .call::<NotificationCount>(&NotificationCountInput::default())
            .unwrap();
        assert_eq!(answer.unread, 3);
        let asked = asked.recv().unwrap();
        assert!(
            asked.starts_with("POST /workspace-api/capabilities/notifications.notification.count "),
            "{asked}"
        );
        for header in ["cookie: ow_session=token\r\n", "accept-language: zh-CN\r\n"] {
            assert!(asked.contains(header), "{asked}");
        }
    }

    #[test]
    fn a_file_is_read_again_only_where_it_changed() {
        let (api, asked) = api(vec![
            answer("200 OK", "ETag: \"one\"\r\n", "[1]"),
            answer("304 Not Modified", "ETag: \"one\"\r\n", ""),
        ]);
        let first = api.newer("/desktop-texts/ja-JP.json", None, 100);
        assert_eq!(first.unwrap(), Some(("\"one\"".into(), b"[1]".to_vec())));
        let request = asked.recv().unwrap();
        assert!(request.starts_with("GET /desktop-texts/ja-JP.json "));
        assert!(request.contains("accept-encoding: gzip\r\n"), "{request}");
        let again = api.newer("/desktop-texts/ja-JP.json", Some("\"one\""), 100);
        assert_eq!(again.unwrap(), None);
        let request = asked.recv().unwrap();
        assert!(request.contains("if-none-match: \"one\"\r\n"), "{request}");
    }

    #[test]
    fn what_was_read_comes_again_where_nothing_answers() {
        use crate::Store;
        use std::sync::atomic::{AtomicUsize, Ordering};
        let (api, asked) = api(vec![
            answer("200 OK", "", r#"{"unread":3}"#),
            answer(
                "200 OK",
                "Content-Type: image/png\r\nCache-Control: private, max-age=60\r\n",
                "face",
            ),
            answer(
                "200 OK",
                "Content-Type: image/png\r\nCache-Control: private, no-store\r\nX-Content-May-Keep: 1\r\n",
                "cover",
            ),
            answer(
                "200 OK",
                "Content-Type: image/png\r\nCache-Control: private, no-store\r\n",
                "protected",
            ),
            answer("200 OK", "", "[1]"),
            answer("200 OK", "", "[2]"),
        ]);
        let (store, told) = (Store::in_memory(), Arc::new(AtomicUsize::new(0)));
        let old = told.clone();
        let kept = Kept::new(store.clone(), "a 1".into(), move || {
            old.fetch_add(1, Ordering::Relaxed);
        });
        let api = api.keeping(kept);
        let input = NotificationCountInput::default();
        assert_eq!(api.last::<NotificationCount>("bell"), None);
        api.read::<NotificationCount>("bell", &input).unwrap();
        api.small_file("/face", 100).unwrap();
        api.small_file("/cover", 100).unwrap();
        api.small_file("/protected", 100).unwrap();
        api.get::<Value>("/workspace-api/files").unwrap();
        api.get::<Value>("/workspace-api/files/a/content").unwrap();
        assert_eq!(asked.iter().take(6).count(), 6);
        // From here on nobody answers.
        let unread = |answer: Answer<ows_api::notifications::NotificationCountOutput>| {
            answer.map(|answer| answer.unread)
        };
        assert_eq!(unread(api.read::<NotificationCount>("bell", &input)), Ok(3));
        assert_eq!(
            api.small_file("/face", 100).unwrap(),
            ("image/png".to_owned(), b"face".to_vec())
        );
        assert_eq!(api.get::<Value>("/workspace-api/files").unwrap()[0], 1);
        assert_eq!(api.small_file("/cover", 100).unwrap().1, b"cover");
        assert_eq!(told.load(Ordering::Relaxed), 4);
        // What was not kept says so, and so does the workspace to whoever must not act on what was.
        assert_eq!(
            unread(api.call::<NotificationCount>(&input)),
            Err(CallError::Offline)
        );
        assert!(api.small_file("/protected", 100).is_err());
        assert!(api.get::<Value>("/workspace-api/files/a/content").is_err());
        assert!(api.fresh().get::<Value>("/workspace-api/files").is_err());
        assert_eq!(told.load(Ordering::Relaxed), 4);
    }

    #[test]
    fn what_becomes_protected_leaves_the_computer() {
        let file = |may: &str| answer("200 OK", &format!("Content-Type: text/plain\r\n{may}"), "x");
        let may = "X-Content-May-Keep: 1\r\n";
        let list = r#"[{"id":"b","protected":true},{"id":"c"}]"#;
        let (api, _asked) = api(vec![
            file(may),
            file(may),
            file(may),
            file(""),
            answer("200 OK", "", list),
        ]);
        let store = crate::Store::in_memory();
        let api = api.keeping(Kept::new(store.clone(), "a 1".into(), || {}));
        let path = |id: &str| format!("/workspace-api/files/{id}/content?v=1");
        let held = || {
            ["a", "b", "c"].map(|id| store.bytes("a 1", &format!("bytes {}", path(id))).is_some())
        };
        for id in ["a", "b", "c"] {
            api.small_file(&path(id), 10).unwrap();
        }
        assert_eq!(held(), [true, true, true]);
        // The content itself says so, and the list of files does.
        api.small_file(&path("a"), 10).unwrap();
        api.get::<Value>("/workspace-api/files").unwrap();
        assert_eq!(held(), [false, false, true]);
    }

    #[test]
    fn an_answer_that_stalls_is_given_up() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = Address::parse(&listener.local_addr().unwrap().to_string()).unwrap();
        let held = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let begun = "HTTP/1.1 200 OK\r\nContent-Length: 90\r\n\r\n{\"unread\"";
            std::io::Write::write_all(&mut stream, begun.as_bytes()).unwrap();
            stream
        });
        let api = Api::new(&Client::default(), address, None, "en-US");
        let answer = api.call::<NotificationCount>(&NotificationCountInput::default());
        assert!(answer.is_err());
        drop(held.join());
    }

    #[test]
    fn a_refusal_says_what_and_an_ended_session_is_told_apart() {
        let (api, _asked) = api(vec![
            answer(
                "409 Conflict",
                "",
                r#"{"code":"conflict","message":"Someone was faster.","retryable":true}"#,
            ),
            answer("401 Unauthorized", "", r#"{"code":"unauthenticated"}"#),
            answer("502 Bad Gateway", "", "<html>"),
        ]);
        let ask = || {
            api.call::<NotificationCount>(&Default::default())
                .unwrap_err()
        };
        let refused = ask();
        assert!(
            refused.code() == "conflict" && refused.passes(),
            "{refused}"
        );
        assert_eq!(ask(), CallError::SignedOut);
        assert!(ask().passes());
        assert_eq!(ask(), CallError::Offline);
    }

    #[test]
    fn bytes_are_sent_as_what_they_are() {
        let (api, asked) = api(vec![answer("200 OK", "", r#"{"text":"hello"}"#)]);
        let path = "/workspace-api/models/voice/transcriptions?use=a";
        let text: Value = api
            .send_bytes(path, "audio/L16;rate=16000", vec![1, 2, 3, 4])
            .unwrap();
        assert_eq!(text["text"], "hello");
        let asked = asked.recv().unwrap().to_ascii_lowercase();
        assert!(
            asked.contains("content-type: audio/l16;rate=16000"),
            "{asked}"
        );
        assert!(
            asked.contains("content-length: 4") || asked.contains("chunked"),
            "{asked}"
        );
    }

    #[test]
    fn a_plain_route_is_changed_and_deleted() {
        let (api, asked) = api(vec![
            answer("200 OK", "", r#"{"ok":true}"#),
            answer("204 No Content", "", ""),
        ]);
        let changed: Value = api
            .patch(
                "/workspace-api/files/a",
                &serde_json::json!({"starred": true}),
            )
            .unwrap();
        assert_eq!(changed["ok"], true);
        api.delete::<Value>("/workspace-api/files/a").unwrap();
        let (changed, deleted) = (asked.recv().unwrap(), asked.recv().unwrap());
        assert!(
            changed.starts_with("PATCH /workspace-api/files/a ")
                && changed.contains(r#"{"starred":true}"#),
            "{changed}"
        );
        assert!(
            deleted.starts_with("DELETE /workspace-api/files/a "),
            "{deleted}"
        );
    }

    #[test]
    fn a_view_gets_the_session_as_a_cookie_no_script_reads() {
        for (typed, header) in [
            (
                "https://work.example.com",
                "ow_session=token; Path=/; HttpOnly; SameSite=Lax; Secure",
            ),
            (
                "localhost:3010",
                "ow_session=token; Path=/; HttpOnly; SameSite=Lax",
            ),
        ] {
            let address = Address::parse(typed).unwrap();
            let api = Api::with_cookie(&Client::default(), address, "ow_session=token", "en-US");
            assert_eq!(api.view_cookie().unwrap().header(), header);
        }
    }

    #[test]
    fn a_path_never_leaves_the_address() {
        let (api, asked) = api(vec![answer("200 OK", "", "{}")]);
        let _ = api.bytes("//elsewhere.example/picture", 10);
        assert!(asked.recv().unwrap().starts_with("GET / "));
        assert!(matches!(
            api.call_value("../session", &Value::Null),
            Err(CallError::Unreadable(_))
        ));
    }
}
