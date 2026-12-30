//! Adding a mailbox the person already has, and connecting one again: Gmail and Microsoft 365 by signing in there, any
//! other by its servers, and one that is shared with them or delegated to them. The page's is
//! `modules/mail/client/AddMailbox.tsx`.
//!
//! Whoever signs in does so in their own browser, which has their sign-ins and shows whose page it is. The dialog waits
//! for the mailbox meanwhile. A password goes into the one call that needs it and is taken out of its field with it.

pub mod brands;

use crate::{Mail, known::Mailbox, mailboxes::waits};
use brands::{KINDS, Pair, Server};
use gpui::{
    AnyElement, App, AppContext, Context, Div, Entity, IntoElement, Render, SharedString,
    Subscription, Task, WeakEntity, Window, div, prelude::*, px,
};
use gpui_component::{
    Disableable, Selectable, WindowExt,
    button::{Button, ButtonVariants},
    input::{InputEvent, InputState},
    scroll::ScrollableElement,
};
use ows_api::mail::{
    AccountConnect, AccountConnectInput, AccountImapAdd, AccountImapAddInput, AccountImapConnect,
    AccountImapConnectInput, AccountSharedAdd, AccountSharedAddInput, AccountSharedFind,
    AccountSharedFindInput, MailboxList, MailboxListInput, StatusGetOutput,
    account_imap_add::Imap as Wired, account_shared_find::Mailbox as Candidate,
    status_get::ConnectItem as Way,
};
use ows_ui::{
    CallError, Calls, Named, News, Off, Paints, Sides, Words, Workspace, open_link,
    parts::{
        Waits, Worded, banner, bare, button, column, field, input, quiet, row, small_button,
        symbol, tonal, waiting,
    },
    pick::choice_field,
    pieces::pill,
    radio::{Radio, RadioGroup},
};
use std::time::Duration;

/// How wide the dialog is.
const WIDE: f32 = 560.;
/// How long the dialog waits for a sign-in in the browser, and how often it looks.
const SIGN_IN: Duration = Duration::from_secs(600);
const LOOK: Duration = Duration::from_secs(2);
/// The usual ports of the two servers, over TLS and where TLS begins later.
const FETCH: (&str, &str) = ("993", "143");
const SEND: (&str, &str) = ("465", "587");

/// Whether the organization lets the person connect a mailbox of any kind.
pub fn offered(status: &StatusGetOutput) -> bool {
    status.connect.iter().flatten().any(|way| way.available)
}

/// Shows the dialog, for a new mailbox or to connect one again.
pub fn open(
    mail: &Mail,
    again: Option<&Mailbox>,
    this: WeakEntity<Mail>,
    window: &mut Window,
    cx: &mut App,
) {
    let Some(status) = mail.status.ready() else {
        return;
    };
    let known = Known::of(status, mail.known(), again, cx);
    // It is opened from a menu that closes, and from the middle of Mail's own work.
    window.defer(cx, move |window, cx| {
        ows_ui::said::done(window, cx);
        let view = cx.new(|cx| AddMailbox::new(this, known, window, cx));
        window.open_dialog(cx, move |dialog, _, cx| {
            let entered = view.clone();
            crate::framed(dialog, view.read(cx).title(cx), WIDE)
                .child(view.clone())
                .on_ok(move |_, window, cx| {
                    entered.update(cx, |this, cx| this.submit(window, cx));
                    false
                })
        });
    });
}

/// A service the administrators set up for the domain of an organization.
#[derive(Clone, PartialEq)]
struct Service {
    provider: String,
    domain: String,
    name: String,
    pair: Option<Pair>,
}
/// What was so when the dialog opened: the ways in, the mailboxes that are there, and which one is connected again.
struct Known {
    ways: Vec<Way>,
    services: Vec<Service>,
    mailboxes: Vec<Mailbox>,
    again: Option<Mailbox>,
    email: String,
}
impl Known {
    fn of(status: &StatusGetOutput, all: &[Mailbox], again: Option<&Mailbox>, cx: &App) -> Self {
        let ways = status.connect.clone().unwrap_or_default();
        let services = ways.iter().filter(|way| way.available).flat_map(|way| {
            let services = way.services.iter().flatten();
            services.map(|service| Service {
                provider: way.provider.clone(),
                domain: service.domain.clone().unwrap_or_default(),
                name: service.name.clone().unwrap_or_default(),
                pair: service.preset.as_ref().map(Pair::of),
            })
        });
        Self {
            services: services.collect(),
            ways,
            mailboxes: all.to_vec(),
            again: again.cloned(),
            email: Workspace::of(cx).me.user.email.clone().unwrap_or_default(),
        }
    }
    fn way(&self, provider: &str) -> Option<&Way> {
        self.ways.iter().find(|way| way.provider == provider)
    }
    /// Whether the servers let people in who sign in at the organization's own page.
    fn signs_in(&self) -> bool {
        self.way("imap").is_some_and(|way| way.oauth == Some(true))
    }
    /// The service of the domain the mailbox or the person is of.
    fn own(&self) -> Option<&Service> {
        let address = self.again.as_ref().map_or(&self.email, |one| &one.address);
        let domain = address.rsplit_once('@')?.1.to_lowercase();
        self.services
            .iter()
            .find(|service| service.domain == domain)
    }
    /// The servers the organization recommends, and the name it gives them.
    fn recommended(&self, service: Option<&Service>) -> Option<(Pair, Option<String>)> {
        if let Some(service) = service
            && let Some(pair) = &service.pair
        {
            return Some((pair.clone(), Some(service.name.clone())));
        }
        let way = self.way("imap").filter(|way| way.available)?;
        let preset = way.preset.as_ref()?;
        Some((Pair::of(preset), preset.display_name.clone()))
    }
    /// Which service is taken from the start: the person's own, or the only one there is for a first mailbox.
    fn first(&self) -> Option<&Service> {
        self.own().or(match self.services.as_slice() {
            [only] if self.mailboxes.is_empty() => Some(only),
            _ => None,
        })
    }
    /// The recommended servers where nothing has to be chosen: for the first mailbox with one way in, or for one of
    /// them that is connected again.
    fn at_once(&self) -> Option<Pair> {
        let only = match &self.again {
            Some(again) => again.provider == "imap" && self.own().is_some(),
            None => {
                let other = self
                    .ways
                    .iter()
                    .any(|way| way.available && way.provider != "imap");
                self.mailboxes.is_empty() && self.services.len() <= 1 && !other
            }
        };
        let pair = only.then(|| self.recommended(self.first())).flatten()?;
        Some(pair.0)
    }
    /// The person's own mailboxes at a provider, through which others are opened there.
    fn through(&self, provider: &str) -> Vec<String> {
        let own = self.mailboxes.iter().filter(|mailbox| {
            mailbox.provider == provider
                && mailbox.kind == "personal"
                && mailbox.rights.read == Some(true)
                && !waits(mailbox)
        });
        own.map(|mailbox| mailbox.address.clone()).collect()
    }
}

/// What the dialog asks for.
#[derive(Clone, Copy, Debug, PartialEq)]
enum At {
    /// Which kind of mailbox it is.
    Choose,
    /// Its servers, and how the person signs in to them.
    Servers,
    /// One that Microsoft 365 shares with the person.
    Shared,
    /// One that is delegated to them in Gmail.
    Delegated,
}

/// The fields of one server.
struct Fields {
    host: Entity<InputState>,
    port: Entity<InputState>,
    security: &'static str,
}
impl Fields {
    fn port(state: &Entity<InputState>, cx: &App) -> Option<u16> {
        let value = written(state, cx);
        if value.len() > 5 || !value.bytes().all(|byte| byte.is_ascii_digit()) {
            return None;
        }
        value.parse::<u16>().ok().filter(|value| *value > 0)
    }
    fn written(&self, cx: &App) -> Option<Server> {
        let host = written(&self.host, cx);
        if host.is_empty() {
            return None;
        }
        Some(Server {
            host,
            port: i64::from(Self::port(&self.port, cx)?),
            security: self.security,
        })
    }
    fn fill(
        &mut self,
        host: &str,
        port: &str,
        security: &'static str,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.security = security;
        for (field, value) in [(&self.host, host), (&self.port, port)] {
            let value = value.to_owned();
            field.update(cx, |field, cx| field.set_value(value, window, cx));
        }
    }
}

/// A sign-in that goes on in the browser.
struct Waiting {
    /// The mailboxes before it, with whether each waited to be connected again.
    before: Vec<(String, bool)>,
    _looks: Task<()>,
}

pub struct AddMailbox {
    mail: WeakEntity<Mail>,
    known: Known,
    at: At,
    /// The organization's service that is taken, and whether its servers are filled in and out of the way.
    service: Option<Service>,
    guided: bool,
    /// Whether the person signs in on a page instead of with a password.
    signs_in: bool,
    address: Entity<InputState>,
    name: Entity<InputState>,
    user: Entity<InputState>,
    password: Entity<InputState>,
    imap: Fields,
    smtp: Fields,
    /// Whether what is filled in shows as well.
    advanced: bool,
    /// The person's own mailbox through which another is opened, and that other's address.
    through: String,
    other: Entity<InputState>,
    found: Option<Vec<Candidate>>,
    busy: bool,
    waiting: Option<Waiting>,
    problem: Option<SharedString>,
    _heard: Vec<Subscription>,
}

fn written(field: &Entity<InputState>, cx: &App) -> String {
    field.read(cx).value().trim().to_owned()
}
/// What a field for an address takes: something on both sides of the sign.
fn is_address(text: &str) -> bool {
    let halves = text.split_once('@');
    halves.is_some_and(|(name, domain)| {
        !name.is_empty()
            && !domain.is_empty()
            && !domain.contains('@')
            && !text.contains(char::is_whitespace)
    })
}
fn wired(server: &Server) -> Wired {
    Wired {
        host: server.host.clone(),
        port: server.port,
        security: server.security.into(),
    }
}

impl AddMailbox {
    fn new(
        mail: WeakEntity<Mail>,
        known: Known,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut line = |secret: bool| cx.new(|cx| InputState::new(window, cx).masked(secret));
        let [address, name, user, other] = [(); 4].map(|()| line(false));
        let password = line(true);
        let mut server = || Fields {
            host: line(false),
            port: line(false),
            security: "tls",
        };
        let (imap, smtp) = (server(), server());
        let mut heard: Vec<_> = [
            &name, &user, &password, &other, &imap.host, &imap.port, &smtp.host, &smtp.port,
        ]
        .map(|field| cx.observe(field, |_, _, cx| cx.notify()))
        .into();
        heard.push(
            cx.subscribe_in(&address, window, |this, _, event, window, cx| {
                if matches!(event, InputEvent::Change) {
                    this.guess(window, cx);
                }
            }),
        );
        let hub = Workspace::hub(cx);
        heard.push(cx.subscribe_in(&hub, window, |this, _, news, window, cx| {
            this.hear(news, window, cx);
        }));
        let service = known.first().cloned();
        let at_once = known.at_once();
        let by_servers = known
            .again
            .as_ref()
            .is_some_and(|one| one.provider == "imap");
        let own = known.own().is_some() || service.is_none();
        let signs_in = at_once.is_some() && known.signs_in();
        let start = match &known.again {
            Some(again) => again.address.clone(),
            None if at_once.is_some() && own => known.email.clone(),
            None => String::new(),
        };
        let mut this = Self {
            mail,
            known,
            at: At::Choose,
            service,
            guided: at_once.is_some(),
            signs_in,
            address,
            name,
            user,
            password,
            imap,
            smtp,
            advanced: false,
            through: String::new(),
            other,
            found: None,
            busy: false,
            waiting: None,
            problem: None,
            _heard: heard,
        };
        this.fill(at_once.as_ref(), window, cx);
        if at_once.is_some() || by_servers {
            this.enter(&start, window, cx);
        }
        this
    }
    fn title(&self, cx: &App) -> SharedString {
        cx.text(if self.known.again.is_some() {
            "mail.add.reconnectTitle"
        } else if self.known.ways.iter().any(|way| way.available) {
            "mail.add.title"
        } else {
            "mail.web.setupRequirements"
        })
    }

    /// Writes the servers into their fields, or empties them.
    fn fill(&mut self, pair: Option<&Pair>, window: &mut Window, cx: &mut Context<Self>) {
        let ports = [FETCH.0, SEND.0];
        let servers = pair.map(|pair| [&pair.imap, &pair.smtp]);
        for (at, fields) in [&mut self.imap, &mut self.smtp].into_iter().enumerate() {
            match servers.map(|servers| servers[at]) {
                Some(server) => fields.fill(
                    &server.host,
                    &server.port.to_string(),
                    server.security,
                    window,
                    cx,
                ),
                None => fields.fill("", ports[at], "tls", window, cx),
            }
        }
        cx.notify();
    }
    /// Shows the form for a mailbox on servers, with the cursor in the first field that is empty.
    fn enter(&mut self, address: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.at = At::Servers;
        self.advanced = false;
        for field in [&self.name, &self.user, &self.password] {
            field.update(cx, |field, cx| field.set_value("", window, cx));
        }
        let given = address.to_owned();
        self.address
            .update(cx, |field, cx| field.set_value(given, window, cx));
        self.say_user(window, cx);
        let first = if address.is_empty() || self.signs_in {
            &self.address
        } else {
            &self.password
        };
        first
            .clone()
            .update(cx, |field, cx| field.focus(window, cx));
        cx.notify();
    }
    /// Without a name of its own, the address is what the servers know the person by.
    fn say_user(&self, window: &mut Window, cx: &mut Context<Self>) {
        let address = written(&self.address, cx);
        self.user
            .update(cx, |field, cx| field.set_placeholder(address, window, cx));
    }
    /// Fills in the servers of the service an address belongs to, as long as none is written.
    fn guess(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.say_user(window, cx);
        let empty = |fields: &Fields| written(&fields.host, cx).is_empty();
        if empty(&self.imap)
            && empty(&self.smtp)
            && let Some(pair) = brands::servers_of(&written(&self.address, cx))
        {
            self.fill(Some(&pair), window, cx);
        }
        cx.notify();
    }

    /// Takes the servers of the organization, of one of its services or of all.
    fn take(&mut self, service: Option<Service>, window: &mut Window, cx: &mut Context<Self>) {
        let Some((pair, _)) = self.known.recommended(service.as_ref()) else {
            return;
        };
        let own = service.is_none() || service.as_ref() == self.known.own();
        let address = if own {
            self.known.email.clone()
        } else {
            String::new()
        };
        self.service = service;
        self.guided = true;
        self.signs_in = self.known.signs_in();
        self.fill(Some(&pair), window, cx);
        self.enter(&address, window, cx);
    }
    fn go_back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.problem = None;
        self.waiting = None;
        self.password
            .update(cx, |field, cx| field.set_value("", window, cx));
        if self.guided {
            self.guided = false;
            self.signs_in = false;
            self.fill(None, window, cx);
        }
        self.at = At::Choose;
        cx.notify();
    }
    fn choose_other(&mut self, at: At, window: &mut Window, cx: &mut Context<Self>) {
        let own = self.known.through(at.provider());
        self.at = at;
        self.other.update(cx, |field, cx| {
            field.set_value("", window, cx);
            field.focus(window, cx);
        });
        self.go_through(own.into_iter().next().unwrap_or_default(), cx);
    }
    /// Asks through one of the person's mailboxes which others are shared with them.
    fn go_through(&mut self, address: String, cx: &mut Context<Self>) {
        self.through = address.clone();
        self.problem = None;
        self.found = None;
        cx.notify();
        if self.at != At::Shared {
            return;
        }
        let input = AccountSharedFindInput {
            mailbox: address.clone(),
        };
        cx.call::<AccountSharedFind>(input, move |this, answer, cx| {
            if this.at != At::Shared || this.through != address {
                return;
            }
            match answer {
                Ok(answer) => this.found = Some(answer.mailboxes),
                Err(error) => {
                    this.found = Some(vec![]);
                    this.problem = Some(cx.problem(&error));
                }
            }
        });
    }

    fn begin_call(&mut self, cx: &mut Context<Self>) {
        self.busy = true;
        self.problem = None;
        cx.notify();
    }
    /// The dialog has what it asked for, or the reason why not.
    fn finish(
        &mut self,
        answer: Result<String, CallError>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.busy = false;
        match answer {
            Ok(address) => self.done(address, window, cx),
            Err(error) => {
                self.problem = Some(cx.problem(&error));
                cx.notify();
            }
        }
    }
    /// Closes the dialog, and shows the mailbox that is there now.
    fn done(&mut self, address: String, window: &mut Window, cx: &mut Context<Self>) {
        self.waiting = None;
        window.close_dialog(cx);
        let mail = self.mail.clone();
        window.defer(cx, move |_, cx| {
            let _ = mail.update(cx, |mail, cx| mail.arrived(&address, cx));
        });
    }

    fn sign_in(&mut self, provider: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        let again = self.known.again.as_ref();
        let again = again.filter(|again| again.provider == provider);
        let input = AccountConnectInput {
            provider: provider.into(),
            login_hint: again.map(|again| again.address.clone()),
        };
        self.begin_call(cx);
        cx.call_in::<AccountConnect>(window, input, |this, answer, window, cx| {
            this.go_on(answer.map(|answer| answer.authorization_url), window, cx);
        });
    }
    /// The rest is between the person and the service, in their browser.
    fn go_on(
        &mut self,
        address: Result<String, CallError>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.busy = false;
        match address {
            Ok(address) => {
                open_link(&address, window, cx);
                self.wait(window, cx);
            }
            Err(error) => self.problem = Some(cx.problem(&error)),
        }
        cx.notify();
    }
    /// Looks until the mailbox is there. The workspace tells of it as well, and at once.
    fn wait(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // One that is signed in to a second time is waited for from what was so at first.
        let before = match self.waiting.take() {
            Some(waiting) => waiting.before,
            None => {
                let all = self.known.mailboxes.iter();
                all.map(|one| (one.address.clone(), waits(one))).collect()
            }
        };
        let looks = cx.spawn_in(window, async move |this, cx| {
            for _ in 0..SIGN_IN.as_secs() / LOOK.as_secs() {
                cx.background_executor().timer(LOOK).await;
                let looks = this.update_in(cx, |_, window, cx| {
                    cx.call_in::<MailboxList>(window, MailboxListInput {}, Self::look);
                });
                if looks.is_err() {
                    return;
                }
            }
            let _ = this.update(cx, |this, cx| {
                this.waiting = None;
                this.problem = Some(cx.text("mail.web.connect.expired"));
                cx.notify();
            });
        });
        self.waiting = Some(Waiting {
            before,
            _looks: looks,
        });
    }
    fn look(
        &mut self,
        answer: Result<ows_api::mail::MailboxListOutput, CallError>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // One that does not answer is asked again.
        let (Some(waiting), Ok(answer)) = (&self.waiting, answer) else {
            return;
        };
        if let Some(address) = came(&waiting.before, &answer.mailboxes) {
            self.done(address, window, cx);
        }
    }
    fn hear(&mut self, news: &News, window: &mut Window, cx: &mut Context<Self>) {
        let News::Event(event) = news else { return };
        let changed = event.kind.strip_prefix("mail.account.") == Some("changed");
        if self.waiting.is_none() || !changed {
            return;
        }
        let told = |name: &str| event.data[name].as_str().unwrap_or_default();
        let own = told("user") == Workspace::of(cx).me.user.id;
        if own && told("state") == "connected" {
            self.done(told("address").to_owned(), window, cx);
        }
    }

    /// The two servers as they are written, once both are.
    fn servers(&self, cx: &App) -> Option<(Server, Server)> {
        Some((self.imap.written(cx)?, self.smtp.written(cx)?))
    }
    fn ready(&self, cx: &App) -> bool {
        let is_there = |field| is_address(&written(field, cx));
        match self.at {
            At::Choose => false,
            At::Servers => {
                let known = self.signs_in || !self.password.read(cx).value().is_empty();
                is_there(&self.address) && known && self.servers(cx).is_some()
            }
            At::Shared | At::Delegated => is_there(&self.other),
        }
    }
    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.busy || !self.ready(cx) {
            return;
        }
        if self.at != At::Servers {
            return self.open_other(written(&self.other, cx), window, cx);
        }
        let Some((imap, smtp)) = self.servers(cx) else {
            return;
        };
        let given = |field| Some(written(field, cx)).filter(|value| !value.is_empty());
        let (address, name, user) = (
            written(&self.address, cx),
            given(&self.name),
            given(&self.user),
        );
        let (imap, smtp) = (wired(&imap), wired(&smtp));
        self.begin_call(cx);
        if self.signs_in {
            let input = AccountImapConnectInput {
                address,
                name,
                user,
                imap,
                smtp,
            };
            return cx.call_in::<AccountImapConnect>(window, input, |this, answer, window, cx| {
                this.go_on(answer.map(|answer| answer.authorization_url), window, cx);
            });
        }
        let input = AccountImapAddInput {
            address,
            name,
            user,
            password: self.password.read(cx).value().to_string(),
            imap,
            smtp,
        };
        cx.call_in::<AccountImapAdd>(window, input, |this, answer, window, cx| {
            // The server has it, or said that it is wrong.
            if answer.is_ok() {
                this.password
                    .update(cx, |field, cx| field.set_value("", window, cx));
            }
            this.finish(answer.map(|answer| answer.account.address), window, cx);
        });
    }
    fn open_other(&mut self, address: String, window: &mut Window, cx: &mut Context<Self>) {
        let input = AccountSharedAddInput {
            mailbox: self.through.clone(),
            address,
            name: None,
        };
        self.begin_call(cx);
        cx.call_in::<AccountSharedAdd>(window, input, |this, answer, window, cx| {
            this.finish(answer.map(|answer| answer.account.address), window, cx);
        });
    }
}
impl At {
    fn provider(self) -> &'static str {
        if self == Self::Delegated {
            "gmail"
        } else {
            "microsoft"
        }
    }
}
/// The mailbox that was not there before, or that waited to be connected again and does no longer.
fn came(before: &[(String, bool)], now: &[Mailbox]) -> Option<String> {
    let new = now.iter().filter(|one| !waits(one)).find(|one| {
        let was = before.iter().find(|(address, _)| *address == one.address);
        was.is_none_or(|(_, waited)| *waited)
    });
    new.map(|one| one.address.clone())
}

impl AddMailbox {
    /// A way in, as wide as the dialog, with the reason under it where the organization does not offer it.
    fn way(
        &self,
        id: &'static str,
        mark: AnyElement,
        words: SharedString,
        why: Option<SharedString>,
        cx: &mut Context<Self>,
    ) -> (Button, Option<Div>) {
        let button = button(id)
            .w_full()
            .h(px(40.))
            .disabled(self.busy || why.is_some())
            .accessibility_label(words.clone())
            .child(row().gap(px(10.)).child(mark).says(words));
        (button, why.map(|why| quiet(why, cx)))
    }
    fn draw_choice(&self, cx: &mut Context<Self>) -> Div {
        let known = &self.known;
        let line = |(button, why): (Button, Option<Div>), id: &str| {
            column()
                .gap(px(6.))
                .child(button.named(id.to_owned()))
                .children(why)
        };
        let letter = || symbol("mail").size(px(20.)).into_any_element();
        let mut all = column().gap(px(12.));
        if known.again.is_none() {
            // The person's own organization stands first, and is the one that is meant.
            let own = known.own();
            let mut services: Vec<_> = known.services.iter().collect();
            services.sort_by_key(|service| Some(*service) != own);
            for service in services {
                let words = format!("{} · {}", service.name, service.domain);
                let (button, _) = self.way("service", letter(), words.into(), None, cx);
                let button = if Some(service) == own {
                    tonal(button, cx)
                } else {
                    button
                };
                let (id, taken) = (format!("service {}", service.domain), service.clone());
                let button = button.on_click(cx.listener(move |this, _, window, cx| {
                    match taken.provider.as_str() {
                        "gmail" => this.sign_in("gmail", window, cx),
                        "microsoft" => this.sign_in("microsoft", window, cx),
                        _ => this.take(Some(taken.clone()), window, cx),
                    }
                }));
                // Each is an element of its own, for the buttons have one name.
                all = all.child(
                    div()
                        .id(SharedString::from(id.clone()))
                        .child(line((button, None), &id)),
                );
            }
            if known.services.is_empty()
                && let Some((pair, name)) = known.recommended(None)
            {
                let (mark, name) = recommended(&pair, name, cx);
                let host = [("host", (&pair.imap.host).into())];
                let hint = quiet(cx.text_with("mail.setup.workHint", &host), cx);
                let (button, _) = self.way("work-mail", mark, name, None, cx);
                let button = tonal(button, cx)
                    .on_click(cx.listener(|this, _, window, cx| this.take(None, window, cx)));
                all = all.child(line((button, Some(hint)), "work-mail"));
            }
        }
        let refused = |provider: &str| {
            let way = known.way(provider);
            let offered = way.is_some_and(|way| way.available);
            (!offered).then(|| match way.and_then(|way| way.reason.clone()) {
                Some(reason) => reason.into(),
                None => cx.text("mail.add.notOffered"),
            })
        };
        let managed = |provider: &str| {
            let way = known.way(provider);
            way.is_some_and(|way| way.managed_only == Some(true))
        };
        let shown = |provider: &str| match &known.again {
            Some(again) => again.provider == provider,
            None => !managed(provider),
        };
        let reasons = ["gmail", "microsoft", "imap"].map(refused);
        let [gmail, microsoft, by_servers] = reasons;
        for (provider, words, why) in [
            ("gmail", "mail.add.gmail", gmail),
            ("microsoft", "mail.add.microsoft", microsoft),
        ] {
            if !shown(provider) {
                continue;
            }
            let mark = brands::mark(provider, 20.);
            let (button, why) = self.way(provider, mark, cx.text(words), why, cx);
            let button = button.on_click(
                cx.listener(move |this, _, window, cx| this.sign_in(provider, window, cx)),
            );
            all = all.child(line((button, why), &format!("way {provider}")));
        }
        if known.again.is_some() {
            return all;
        }
        if !managed("imap") {
            let offered = by_servers.is_none();
            let words = cx.text("mail.add.imap");
            let (button, why) = self.way("imap", letter(), words, by_servers, cx);
            let button =
                button.on_click(cx.listener(|this, _, window, cx| this.enter("", window, cx)));
            let marks = offered.then(|| {
                row()
                    .justify_center()
                    .gap(px(10.))
                    .children(brands::SHOWN.map(|brand| brands::mark(brand, 16.)))
            });
            all = all.child(line((button, why.or(marks)), "way imap"));
        }
        for (at, words) in [
            (At::Shared, "mail.add.shared"),
            (At::Delegated, "mail.add.delegated"),
        ] {
            if known.through(at.provider()).is_empty() {
                continue;
            }
            let id = if at == At::Shared {
                "shared"
            } else {
                "delegated"
            };
            let mark = brands::mark(at.provider(), 18.);
            let (button, _) = self.way(id, mark, cx.text(words), None, cx);
            let button = button.on_click(
                cx.listener(move |this, _, window, cx| this.choose_other(at, window, cx)),
            );
            all = all.child(line((button, None), &format!("way {id}")));
        }
        all
    }

    fn line(
        &self,
        id: &'static str,
        words: &str,
        state: &Entity<InputState>,
        cx: &mut Context<Self>,
    ) -> Div {
        let input = input(state, cx).off(self.busy, cx);
        let input = if id == "add-password" {
            input.mask_toggle()
        } else {
            input
        };
        let input = if matches!(id, "imap-port" | "smtp-port") {
            let error = Fields::port(state, cx)
                .is_none()
                .then(|| cx.text("mail.add.portRange"));
            ows_ui::parts::validated_input(state, input, error, cx)
        } else {
            input.into_any_element()
        };
        let input = div().relative().child(input).named(id);
        field(cx.text(words), input, cx)
    }
    /// One of the two servers: its name, its port and how it is reached.
    fn draw_server(&self, fetches: bool, cx: &mut Context<Self>) -> Div {
        let (fields, ids, title, ports) = if fetches {
            let ids = ["imap-host", "imap-port", "imap-security"];
            (&self.imap, ids, "mail.add.imapServer", FETCH)
        } else {
            let ids = ["smtp-host", "smtp-port", "smtp-security"];
            (&self.smtp, ids, "mail.add.smtpServer", SEND)
        };
        let kinds = KINDS.map(|(kind, words)| (kind, cx.text(words)));
        let view = cx.entity();
        let security = choice_field(
            ids[2],
            &fields.security,
            kinds.into(),
            move |security, window, cx| {
                view.update(cx, |this, cx| {
                    let fields = if fetches {
                        &mut this.imap
                    } else {
                        &mut this.smtp
                    };
                    fields.security = security;
                    let port = match security {
                        "tls" => Some(ports.0),
                        "starttls" => Some(ports.1),
                        _ => None,
                    };
                    if let Some(port) = port {
                        fields
                            .port
                            .update(cx, |field, cx| field.set_value(port, window, cx));
                    }
                    cx.notify();
                });
            },
        );
        let host = self.line(ids[0], "mail.add.host", &fields.host, cx);
        let port = self.line(ids[1], "mail.add.port", &fields.port, cx);
        column()
            .gap(px(8.))
            .pt(px(12.))
            .border_t_1()
            .border_color(cx.paint().soft_line())
            .child(div().font_weight(ows_ui::MEDIUM).says(cx.text(title)))
            .child(
                row()
                    .gap(px(8.))
                    .child(host.flex_1().min_w_0())
                    .child(port.w(px(80.)).flex_none())
                    .child(
                        field(cx.text("mail.add.security"), security, cx)
                            .w(px(220.))
                            .flex_none(),
                    ),
            )
    }
    /// The services whose servers a press fills in.
    fn draw_filled(&self, cx: &mut Context<Self>) -> Div {
        let now = written(&self.imap.host, cx).to_lowercase();
        let pills = brands::FILLED.map(|brand| {
            let pair = brands::servers(brand);
            let on = pair.as_ref().is_some_and(|pair| pair.imap.host == now);
            let words = cx.text(brands::name(brand));
            pill(brand, on, cx)
                .selected(on)
                .accessibility_label(words.clone())
                .child(
                    row()
                        .gap(px(6.))
                        .child(brands::mark(brand, 16.))
                        .child(div().text_size(px(12.)).line_height(px(16.)).says(words)),
                )
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.fill(pair.as_ref(), window, cx);
                }))
                .named(format!("fill {brand}"))
        });
        column()
            .gap(px(6.))
            .child(quiet(cx.text("mail.add.presets"), cx))
            .child(row().flex_wrap().gap(px(6.)).children(pills))
    }
    fn draw_servers(&self, cx: &mut Context<Self>) -> Div {
        let servers = self.servers(cx);
        let recommended = self
            .guided
            .then(|| self.known.recommended(self.service.as_ref()));
        // The servers the organization recommends, as long as nobody changed them.
        let recommended = recommended.flatten().filter(|(pair, _)| {
            let same = |(imap, smtp): &(Server, Server)| *imap == pair.imap && *smtp == pair.smtp;
            servers.as_ref().is_some_and(same)
        });
        let has_mark = recommended
            .as_ref()
            .is_some_and(|(pair, _)| brands::at_work(pair).is_some());
        let head = recommended.map(|(pair, name)| {
            let (mark, name) = self::recommended(&pair, name, cx);
            strip(mark, name, cx).named("recommended")
        });
        let hosts = [&self.imap.host, &self.smtp.host].map(|host| written(host, cx));
        let host = if hosts[0].is_empty() {
            &hosts[1]
        } else {
            &hosts[0]
        };
        let brand = (!self.guided)
            .then(|| brands::of(&written(&self.address, cx), host))
            .flatten();
        let brand = brand.map(|brand| {
            let provider = [("provider", cx.text(brands::name(brand)).into())];
            let words = cx.text_with("mail.add.detectedProvider", &provider);
            strip(brands::mark(brand, 20.), words, cx).named("detected")
        });
        let again = self.known.again.is_some();
        let mut form = column().gap(px(12.)).children(head);
        if self.guided {
            let hint = if self.signs_in {
                "mail.setup.login"
            } else {
                "mail.setup.code"
            };
            form = form.child(quiet(cx.text(hint), cx));
        } else if !again {
            form = form.child(self.draw_filled(cx));
        }
        let address = input(&self.address, cx).off(self.busy || again, cx);
        let address = div().relative().child(address).named("add-address");
        form = form
            .children(brand)
            .child(field(cx.text("mail.add.address"), address, cx));
        let who = |this: &Self, cx: &mut Context<Self>| {
            let name = (!again).then(|| this.line("add-name", "mail.add.name", &this.name, cx));
            let user = this.line("add-user", "mail.add.user", &this.user, cx);
            [name, Some(user)].into_iter().flatten()
        };
        if !self.guided {
            form = form.children(who(self, cx));
        }
        if self.known.signs_in() {
            form = form.child(self.draw_method(cx));
        }
        if !self.signs_in {
            let words = if self.guided {
                "mail.setup.appPassword"
            } else {
                "mail.add.password"
            };
            form = form.child(self.line("add-password", words, &self.password, cx));
        }
        if !self.guided {
            let hint = if self.signs_in {
                "mail.add.oauthHint"
            } else {
                "mail.add.passwordHint"
            };
            return form
                .child(quiet(cx.text(hint), cx))
                .child(self.draw_server(true, cx))
                .child(self.draw_server(false, cx));
        }
        // What is missing among them is shown, for the button waits for it.
        let shown = self.advanced || servers.is_none();
        let mut words = cx.text("mail.setup.advanced").to_string();
        if !has_mark {
            words = format!("{words} · {} / {}", hosts[0], hosts[1]);
        }
        let turn = crate::fold("advanced", words, shown, cx)
            .on_click(cx.listener(|this, _, _, cx| {
                this.advanced = !this.advanced;
                cx.notify();
            }))
            .named("advanced");
        form = form.child(row().child(turn));
        if shown {
            form = form
                .children(who(self, cx))
                .child(self.draw_server(true, cx))
                .child(self.draw_server(false, cx));
        }
        form
    }
    fn draw_method(&self, cx: &mut Context<Self>) -> Div {
        let kinds = [
            ("by-password", "mail.add.methodPassword"),
            ("by-sign-in", "mail.add.methodOAuth"),
        ];
        let radios = kinds.map(|(id, words)| Radio::new(id).label(cx.text(words)));
        let radios = RadioGroup::vertical("method")
            .children(radios)
            .disabled(self.busy)
            .selected_index(Some(usize::from(self.signs_in)))
            .on_click(cx.listener(|this, at: &usize, _, cx| {
                this.signs_in = *at == 1;
                cx.notify();
            }));
        let radios = div().relative().child(radios).named("method");
        field(cx.text("mail.add.method"), radios, cx)
    }

    fn draw_other(&self, cx: &mut Context<Self>) -> Div {
        let shared = self.at == At::Shared;
        let (hint, words) = if shared {
            ("mail.add.sharedHint", "mail.add.sharedAddress")
        } else {
            ("mail.add.delegatedHint", "mail.add.delegatedAddress")
        };
        let own = self.known.through(self.at.provider());
        let own = own.into_iter().map(|one| (one.clone(), one.into()));
        let view = cx.entity();
        let through = choice_field("through", &self.through, own.collect(), move |to, _, cx| {
            view.update(cx, |this, cx| this.go_through(to, cx));
        });
        let found = shared.then(|| match self.found.as_deref() {
            None => column()
                .gap(px(8.))
                .child(quiet(cx.text("mail.add.finding"), cx))
                .child(div().h(px(4.)).child(waiting(cx))),
            Some([]) => quiet(cx.text("mail.add.foundNone"), cx),
            Some(found) => {
                let lines = found.iter().map(|one| self.draw_found(one, cx));
                let lines: Vec<_> = lines.collect();
                column()
                    .gap(px(4.))
                    .child(quiet(cx.text("mail.add.found"), cx).text_size(px(13.)))
                    .children(lines)
            }
        });
        column()
            .gap(px(12.))
            .child(quiet(cx.text(hint), cx))
            .child(field(cx.text("mail.add.through"), through, cx))
            .children(found)
            .child(self.line("other-address", words, &self.other, cx))
    }
    fn draw_found(&self, one: &Candidate, cx: &mut Context<Self>) -> Div {
        let name = one.name.clone().unwrap_or_else(|| one.address.clone());
        let end = if one.opened {
            quiet(cx.text("mail.add.opened"), cx).into_any_element()
        } else {
            let (address, words) = (one.address.clone(), cx.text("mail.add.open"));
            bare(
                small_button(SharedString::from(format!("open {address}"))),
                cx,
            )
            .disabled(self.busy)
            .worded(words.clone())
            .accessibility_label(format!("{words} {address}"))
            .on_click(cx.listener(move |this, _, window, cx| {
                this.open_other(address.clone(), window, cx);
            }))
            .named(format!("open {}", one.address))
            .into_any_element()
        };
        row()
            .relative()
            .min_h(px(36.))
            .gap(px(8.))
            .child(
                row()
                    .flex_1()
                    .min_w_0()
                    .gap(px(8.))
                    .child(
                        div()
                            .min_w_0()
                            .font_weight(ows_ui::MEDIUM)
                            .child(ows_ui::cut::cut(name)),
                    )
                    .children(
                        one.name
                            .is_some()
                            .then(|| ows_ui::parts::quiet_cut(one.address.clone(), cx)),
                    ),
            )
            .child(end)
            .named(format!("found {}", one.address))
    }

    fn draw_actions(&self, cx: &mut Context<Self>) -> Div {
        // One that is connected again has nothing to go back to.
        let back = self.known.again.is_none().then(|| {
            bare(button("back"), cx)
                .disabled(self.busy)
                .label(cx.text("mail.add.back"))
                .on_click(cx.listener(|this, _, window, cx| this.go_back(window, cx)))
                .named("back")
        });
        let words = match self.at {
            At::Shared | At::Delegated => "mail.add.open",
            _ if self.busy => "mail.add.checking",
            _ if self.signs_in => "mail.add.signIn",
            _ if self.known.again.is_some() => "mail.add.reconnect",
            _ => "mail.add.add",
        };
        let submit = button("submit")
            .primary()
            .waits(self.busy || !self.ready(cx), cx)
            .label(cx.text(words))
            .on_click(cx.listener(|this, _, window, cx| this.submit(window, cx)))
            .named("submit");
        row()
            .justify_to_end()
            .gap(px(8.))
            .children(back)
            .child(submit)
    }
}
/// The mark and the name of the servers an organization recommends.
fn recommended(pair: &Pair, name: Option<String>, cx: &App) -> (AnyElement, SharedString) {
    let known = brands::at_work(pair);
    let mark = match known {
        Some((brand, _)) => brands::mark(brand, 20.),
        None => symbol("mail").size(px(20.)).into_any_element(),
    };
    let name = name.filter(|name| !name.is_empty()).map(SharedString::from);
    let own = || cx.text(known.map_or("mail.setup.work", |(_, name)| name));
    (mark, name.unwrap_or_else(own))
}
/// A line that says which service it is.
fn strip(mark: AnyElement, words: SharedString, cx: &App) -> Div {
    row()
        .relative()
        .min_h(px(40.))
        .gap(px(8.))
        .px(px(12.))
        .py(px(6.))
        .rounded(px(8.))
        .bg(cx.paint().surface_container)
        .text_size(px(13.))
        .line_height(px(18.))
        .font_weight(ows_ui::MEDIUM)
        .child(mark)
        .child(div().min_w_0().says(words))
}

impl Render for AddMailbox {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let hint = self.known.again.as_ref().map(|again| {
            let address = [("address", (&again.address).into())];
            cx.text_with("mail.add.reconnectHint", &address)
        });
        let inside = match self.at {
            At::Choose => self.draw_choice(cx),
            At::Servers => self.draw_servers(cx),
            At::Shared | At::Delegated => self.draw_other(cx),
        };
        let waits = self.waiting.is_some().then(|| {
            banner("open_in_new", cx.text("mail.add.inBrowser"), cx)
                .relative()
                .rounded(px(8.))
                .named("signing-in")
        });
        let ink = cx.paint().error;
        let problem = self.problem.clone().map(|problem| {
            div()
                .relative()
                .text_color(ink)
                .says(problem)
                .named("add-problem")
        });
        let actions = (self.at != At::Choose).then(|| self.draw_actions(cx));
        // What is asked for scrolls, and what is said about it and its buttons stay in the window.
        let said =
            if waits.is_some() { 70. } else { 0. } + if problem.is_some() { 80. } else { 0. };
        let room = (window.viewport_size().height - px(230. + said)).max(px(160.));
        column()
            .gap(px(16.))
            .children(waits)
            .child(
                div()
                    .max_h(room)
                    .overflow_y_scrollbar()
                    .child(column().gap(px(12.)).children(hint).child(inside)),
            )
            .children(problem)
            .children(actions)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mailbox(address: &str, state: &str) -> Mailbox {
        Mailbox {
            address: address.into(),
            provider: "gmail".into(),
            kind: "personal".into(),
            state: Some(state.into()),
            ..Default::default()
        }
    }
    fn known(ways: &str, email: &str) -> Known {
        let status: StatusGetOutput =
            serde_json::from_str(&format!(r#"{{"connect":{ways}}}"#)).unwrap();
        let ways = status.connect.unwrap_or_default();
        let services = ways.iter().flat_map(|way| {
            way.services.iter().flatten().map(|service| Service {
                provider: way.provider.clone(),
                domain: service.domain.clone().unwrap(),
                name: service.name.clone().unwrap(),
                pair: service.preset.as_ref().map(Pair::of),
            })
        });
        Known {
            services: services.collect(),
            ways,
            mailboxes: vec![],
            again: None,
            email: email.into(),
        }
    }
    const SERVERS: &str = r#"{"imap":{"host":"imap.acme.example","port":993,"security":"tls"},
        "smtp":{"host":"smtp.acme.example","port":465,"security":"tls"}}"#;

    #[test]
    fn a_mailbox_has_come_when_it_is_new_or_waits_no_longer() {
        let before = [("old@a".into(), false), ("waits@a".into(), true)];
        let (old, waits) = (mailbox("old@a", "active"), mailbox("waits@a", "reconnect"));
        assert_eq!(came(&before, &[old.clone(), waits.clone()]), None);
        let again = mailbox("waits@a", "active");
        assert_eq!(came(&before, &[old, again]).as_deref(), Some("waits@a"));
        let new = mailbox("new@a", "active");
        assert_eq!(came(&before, &[waits, new]).as_deref(), Some("new@a"));
    }

    #[test]
    fn the_only_way_in_is_taken_at_once() {
        let only = format!(r#"[{{"provider":"imap","available":true,"preset":{SERVERS}}}]"#);
        let mut one = known(&only, "ann@acme.example");
        assert_eq!(one.at_once().unwrap().imap.host, "imap.acme.example");
        // With another mailbox there, or another way in, the person chooses.
        one.mailboxes = vec![mailbox("a@a", "active")];
        assert!(one.at_once().is_none());
        let two = format!(
            r#"[{{"provider":"gmail","available":true}},
                {{"provider":"imap","available":true,"preset":{SERVERS}}}]"#
        );
        assert!(known(&two, "").at_once().is_none());
    }

    #[test]
    fn the_service_of_the_own_domain_is_the_one_that_is_meant() {
        let ways = format!(
            r#"[{{"provider":"imap","available":true,"services":[
                {{"domain":"other.example","name":"Other","preset":{SERVERS}}},
                {{"domain":"acme.example","name":"Acme","preset":{SERVERS}}}]}}]"#
        );
        let some = known(&ways, "ann@ACME.example");
        assert_eq!(some.own().unwrap().name, "Acme");
        assert_eq!(some.recommended(some.first()).unwrap().1.unwrap(), "Acme");
        assert!(known(&ways, "ann@home.example").first().is_none());
    }

    #[test]
    fn an_address_has_something_on_both_sides() {
        assert!(is_address("ann@acme.example"));
        for wrong in ["", "ann", "ann@", "@acme", "a@b@c", "an n@acme"] {
            assert!(!is_address(wrong), "{wrong}");
        }
    }
}
