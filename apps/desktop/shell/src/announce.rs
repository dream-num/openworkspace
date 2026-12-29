//! What is new for the person goes to the system's own notifications, wherever they are on their computer: at the top
//! right of a Mac, at the bottom right of Windows, where the desktop of a Linux puts it. A click brings the client to
//! the front and opens the thing. The number of what is unread stands on the client's icon.
//!
//! The server decides who is told what, by the person's preferences. Here is only what of it interrupts them now, and
//! where. In the window something comes up by itself only while the system shows nothing of the client: then the card of
//! the notifications app does (`apps/notices/src/card.rs`).

use gpui::{AnyWindowHandle, App, Context, Entity, Global, Subscription, Task, Window, prelude::*};
use ows_api::{
    Value,
    notifications::{
        AttentionGet, AttentionGetInput, AttentionPreferencesGet, AttentionPreferencesGetInput,
        AttentionPreferencesGetOutput, NotificationList, NotificationListInput, NotificationRead,
        NotificationReadInput, attention_get::Item, notification_list::Notification,
    },
};
use ows_client::{Api, Store};
use ows_computer::notify::{self, Allowed, Answer, Center, Done, Note, Reply};
use ows_ui::{
    Calls, Language, News, Route, When, Words, Workspace,
    announce::{Comes, Teller, Tells, Told, is_in_place, telling},
    beside, open_link,
    said::{self, Kind, Said},
    workspace::overs,
};
use std::{collections::VecDeque, sync::Arc};

/// Whether this computer shows the client's notifications, whether they say what they are about, and whether the icon
/// carries the number. People change it in the client's settings.
pub const CHOICE: &str = "systemNotifications";
pub const WORDS: &str = "notificationWords";
pub const NUMBER: &str = "iconNumber";
/// Whether the person was offered them and did not want to be asked.
const DECLINED: &str = "notificationsDeclined";
/// The name of the offer in the window.
const OFFER: &str = "shell.notices";
/// Among how many of the newest the one that was just told is looked for.
const NEWEST: i64 = 30;
/// How many are held in mind. An older one is not taken out when it was read elsewhere, and is not told again either.
const MOST: usize = 200;

/// The system's notifications, for as long as the client runs. There is one, whichever workspace is open.
pub struct System {
    center: Option<Center>,
    id: &'static str,
    /// The client's own, for a note that says nothing else.
    name: String,
    /// None until the system has said.
    allowed: Option<Allowed>,
    /// What the person did with them, until the workspace that it is about is open.
    answers: Vec<Answer>,
    _hears: Task<()>,
}
struct Kept(Entity<System>);
impl Global for Kept {}

/// Begins with the system's notifications, before a window opens: a click on one may be why the client was started.
/// After GPUI's own components, which would hear the clicks otherwise.
pub fn begin(id: &'static str, name: &str, cx: &mut App) {
    let (heard, hears) = answers();
    use_center(Center::open(id, name, heard), hears, id, name, cx);
}
type Answers = futures_channel::mpsc::UnboundedReceiver<Answer>;
/// What a center tells of the clicks, and where they are read.
pub fn answers() -> (notify::Heard, Answers) {
    let (send, hears) = futures_channel::mpsc::unbounded();
    let heard = Arc::new(move |answer| {
        let _ = send.unbounded_send(answer);
    });
    (heard, hears)
}
/// The same with a center that is there already, as a walk's pretended one.
pub fn use_center(
    center: Option<Center>,
    mut hears: Answers,
    id: &'static str,
    name: &str,
    cx: &mut App,
) -> Entity<System> {
    use futures_util::StreamExt;
    let system = cx.new(|cx| {
        let _hears = cx.spawn(async move |this, cx| {
            while let Some(answer) = hears.next().await {
                let told = this.update(cx, |this: &mut System, cx| {
                    this.answers.push(answer);
                    cx.notify();
                });
                if told.is_err() {
                    break;
                }
            }
        });
        let mut this = System {
            center,
            id,
            name: name.to_owned(),
            allowed: None,
            answers: vec![],
            _hears,
        };
        this.look(cx);
        this
    });
    cx.set_global(Kept(system.clone()));
    system
}
/// The client ends.
pub fn end(cx: &App) {
    let kept = cx.try_global::<Kept>();
    if let Some(center) = kept.and_then(|kept| kept.0.read(cx).center.as_ref()) {
        center.end();
    }
}

impl System {
    /// `None` in a program that began without them, as a walk through one app.
    pub fn of(cx: &App) -> Option<Entity<Self>> {
        cx.try_global::<Kept>().map(|kept| kept.0.clone())
    }
    /// Whether the system would show the client's notifications. `None` where there are none to show.
    pub fn allowed(&self) -> Option<Allowed> {
        self.center.as_ref().and(self.allowed)
    }
    /// Asks the system how it stands: the person may have changed it there.
    pub fn look(&mut self, cx: &mut Context<Self>) {
        if let Some(center) = &self.center {
            let (tell, told) = futures_channel::oneshot::channel();
            center.allowed(move |allowed| {
                let _ = tell.send(allowed);
            });
            Self::hear(told, cx);
        }
    }
    /// Has the system put its question, where the person was not asked before.
    pub fn ask(&mut self, cx: &mut Context<Self>) {
        if let Some(center) = &self.center {
            let (tell, told) = futures_channel::oneshot::channel();
            center.ask(move |allowed| {
                let _ = tell.send(allowed);
            });
            Self::hear(told, cx);
        }
    }
    fn hear(told: futures_channel::oneshot::Receiver<Allowed>, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let Ok(allowed) = told.await else { return };
            let _ = this.update(cx, |this, cx| {
                if this.allowed != Some(allowed) {
                    this.allowed = Some(allowed);
                    cx.notify();
                }
            });
        })
        .detach();
    }
    /// Whether the person is told by the system: it lets the client, and they want it on this computer.
    fn tells(&self, store: &Store) -> bool {
        self.allowed() == Some(Allowed::Yes) && store.choice(CHOICE).unwrap_or(true)
    }
    /// Tells that the workspace on this computer is ready, to somebody who went on with something else meanwhile. It is
    /// of no workspace yet: a click only brings the client to the front.
    pub fn local_is_ready(&self, store: &Store, language: Language) {
        let Some(center) = self.center.as_ref().filter(|_| self.tells(store)) else {
            return;
        };
        center.show(Note {
            id: "local".into(),
            group: "local".into(),
            title: language.text("shell.local.ready").into(),
            body: language.text("shell.local.ready.lead").into(),
            link: String::new(),
            open: language.text("shell.notices.open").into(),
            of: String::new(),
            sounds: false,
            read: None,
            reply: None,
        });
    }
    /// Whether there is a place of the system to change it in.
    pub fn has_settings(&self) -> bool {
        self.center.is_some() && notify::settings(self.id).is_some()
    }
    pub fn is_there(&self) -> bool {
        self.center.is_some()
    }
    pub fn open_settings(&self, cx: &App) {
        match notify::settings(self.id) {
            Some(notify::Settings::Address(address)) => cx.open_url(&address),
            Some(notify::Settings::Program(program, given)) => {
                let _ = std::process::Command::new(program).args(given).spawn();
            }
            None => {}
        }
    }
}

/// What is decided about something new.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Way {
    /// It is in the list behind the bell, and does not interrupt.
    Nothing,
    /// The person does not want to be disturbed now. It is told when that is over.
    Later,
    System,
    /// The system shows nothing of the client: the card in the window does.
    Window,
}
/// What the decision is made from.
#[derive(Clone, Debug, Default)]
struct Case<'a> {
    level: Option<&'a str>,
    kind: Option<&'a str>,
    /// The server holds it back, as what is urgent beyond so many a day.
    silent: bool,
    /// The person does not want to hear of this kind.
    muted: bool,
    /// Do not disturb, or a focus time of the calendar.
    held: bool,
    /// They are in a meeting, or it is outside of their hours: only what is urgent comes then, and what people say to
    /// them, as on the page.
    away: bool,
    /// Somebody says something to them, as in a conversation.
    speaks: bool,
    /// A window of the client is in front.
    front: bool,
    /// What it is about is open there.
    open: bool,
    /// It is a call that rings, which the client shows over whichever app is open, with its answer.
    rings: bool,
    system: bool,
}
impl Case<'_> {
    fn way(&self) -> Way {
        // The one that the person sends themself to try it shows, whatever its level.
        let tried = self.kind == Some("notifications.test");
        if self.silent
            || self.level == Some("P3") && !tried
            || self.muted && self.level != Some("P0")
        {
            return Way::Nothing;
        }
        let waits = self.level != Some("P0") && !self.speaks && !self.rings && !tried;
        if self.held || self.away && waits {
            return Way::Later;
        }
        if self.front && (self.open || self.rings) {
            return Way::Nothing;
        }
        if self.system {
            Way::System
        } else {
            Way::Window
        }
    }
}

/// Something new, from the list or from what waited.
#[derive(Clone, Debug, Default)]
struct New {
    id: String,
    app: String,
    title: String,
    body: String,
    link: String,
    /// What it is about, by which the system puts notes together: the messages of one conversation.
    about: Option<String>,
    level: Option<String>,
    kind: Option<String>,
    rings: bool,
    urgent: bool,
    /// Whether the server holds it back. The list does not say.
    silent: Option<bool>,
}
impl From<Notification> for New {
    fn from(of: Notification) -> Self {
        let urgent = of.urgency == "high";
        Self {
            rings: of.category == "call" && urgent,
            id: of.id,
            app: of.app,
            title: of.title,
            body: of.body.unwrap_or_default(),
            link: of.link.unwrap_or_default(),
            about: of.resource.map(|about| about.id),
            level: of.level,
            kind: of.kind,
            urgent,
            silent: None,
        }
    }
}
impl From<Item> for New {
    fn from(of: Item) -> Self {
        Self {
            urgent: matches!(of.level.as_str(), "P0" | "P1"),
            id: of.id,
            app: of.app,
            title: of.title,
            body: of.body.unwrap_or_default(),
            link: of.link.unwrap_or_default(),
            about: of.resource.map(|about| about.id),
            level: Some(of.level),
            kind: Some(of.kind),
            rings: false,
            silent: Some(of.popup_suppressed == Some(true)),
        }
    }
}

/// Tells the person of what is new in the workspace that is open.
pub struct Announcer {
    system: Option<Entity<System>>,
    teller: Entity<Teller>,
    window: AnyWindowHandle,
    /// What was told, or decided about, the newest at the end, with where it leads.
    told: VecDeque<(String, String)>,
    /// The one that waits for the person to let the system show it.
    first: Option<New>,
    /// The notes that give back an answer that was not sent. No list of the server has them.
    unsent: Vec<String>,
    /// When the client began here. What is older stands in the list, and is not told one after the other.
    began: f64,
    unread: usize,
    _subscriptions: Vec<Subscription>,
}

impl Announcer {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let hub = Workspace::hub(cx);
        let teller = Teller::of(cx);
        let system = System::of(cx);
        let mut _subscriptions = vec![
            cx.subscribe(&hub, |this, _, news: &News, cx| match news {
                News::Reread => this.compare(cx),
                News::Event(event) => this.happened(&event.kind, &event.data, cx),
                _ => {}
            }),
            cx.subscribe(&teller, |this, _, comes: &Comes, cx| {
                this.waited(comes.0.clone(), false, cx);
            }),
            // The person may come from the settings of the system.
            cx.observe_window_activation(window, |this, window, cx| {
                if let Some(system) = this.system.as_ref().filter(|_| window.is_window_active()) {
                    system.update(cx, |system, cx| system.look(cx));
                }
            }),
            // Nothing of a workspace stays once it is left, neither on the icon nor in the notification center.
            cx.on_release(|this, cx| this.leave(cx)),
        ];
        if let Some(system) = &system {
            _subscriptions.push(cx.observe(system, |this, _, cx| this.stands(cx)));
        }
        let mut this = Self {
            system,
            teller,
            window: window.window_handle(),
            told: VecDeque::new(),
            first: None,
            unsent: vec![],
            began: now(cx),
            unread: 0,
            _subscriptions,
        };
        this.compare(cx);
        // The answer that started the client may wait already. The workspace is not all there yet.
        let own = cx.weak_entity();
        cx.defer(move |cx| {
            let _ = own.update(cx, |this, cx| this.stands(cx));
        });
        this
    }

    fn center(&self, cx: &App) -> Option<Center> {
        self.system.as_ref()?.read(cx).center.clone()
    }
    fn by_system(&self, cx: &App) -> bool {
        let store = &Workspace::of(cx).store;
        let system = self.system.as_ref();
        system.is_some_and(|system| system.read(cx).tells(store))
    }

    /// Something about the system's notifications changed: whether they show, what the person did with one, or a
    /// choice in the settings.
    pub fn stands(&mut self, cx: &mut Context<Self>) {
        let by_system = self.by_system(cx);
        self.teller.update(cx, |teller, cx| {
            if teller.by_system != by_system {
                teller.by_system = by_system;
                cx.notify();
            }
        });
        if by_system {
            let window = self.window;
            cx.defer(move |cx| {
                let _ = window.update(cx, |_, window, cx| said::over(OFFER, window, cx));
            });
            if let Some(first) = self.first.take() {
                self.decide(first, cx);
            }
        }
        self.number(cx);
        if let Some(system) = self.system.clone() {
            let answers = system.update(cx, |system, _| std::mem::take(&mut system.answers));
            for answer in answers {
                self.answered(answer, cx);
            }
        }
    }

    /// How many are unread: the number behind the bell, and on the icon.
    pub fn count(&mut self, unread: usize, cx: &mut Context<Self>) {
        self.unread = unread;
        self.number(cx);
    }
    fn number(&self, cx: &mut Context<Self>) {
        let wanted = Workspace::of(cx).store.choice(NUMBER).unwrap_or(true);
        let (count, window) = (if wanted { self.unread } else { 0 }, self.window);
        let Some(center) = self.center(cx) else {
            return;
        };
        cx.defer(move |cx| {
            let handle = window.update(cx, |_, window, _| handle(window));
            center.count(count, handle.ok().flatten());
        });
    }

    fn happened(&mut self, kind: &str, data: &Value, cx: &mut Context<Self>) {
        let word = |name: &str| data[name].as_str().map(str::to_owned);
        match kind {
            "notifications.notification.created" => {
                if let Some(id) = word("notification") {
                    self.new_one(id, cx);
                }
            }
            "notifications.notification.read" if data["state"] != "unread" => {
                match data["notifications"].as_array() {
                    Some(read) => {
                        let read = read.iter().filter_map(|id| id.as_str().map(str::to_owned));
                        self.take(read.collect(), cx);
                    }
                    // Without names it was all of them.
                    None => self.keep(vec![], cx),
                }
            }
            "notifications.attention.updated" => {
                let Some(id) = word("itemId") else { return };
                match word("state").as_deref() {
                    // Put aside for a while: it is told again then.
                    Some("snoozed") => {
                        self.told.retain(|(known, _)| *known != id);
                        self.take(vec![id], cx);
                    }
                    // The while is over. A card that was closed is new again too, and says that it was one.
                    Some("new") if word("via").is_none() => self.waited(id, true, cx),
                    Some("new" | "presented") => {}
                    _ => self.take(vec![id], cx),
                }
            }
            // Somebody answered, elsewhere or here, or nobody did in time.
            "rtc.invitation.answered" | "rtc.invitation.closed" => {
                let Some(call) = word("call") else { return };
                let rang = |link: &str| link.split(['/', '?']).any(|part| part == call);
                let told = self.told.iter().filter(|(_, link)| rang(link));
                self.take(told.map(|(id, _)| id.clone()).collect(), cx);
            }
            _ => {}
        }
    }

    /// Takes these out of the notification center: they were read, decided or put aside.
    fn take(&self, ids: Vec<String>, cx: &App) {
        if let Some(center) = self.center(cx) {
            center.remove(ids);
        }
    }
    fn keep(&self, mut ids: Vec<String>, cx: &App) {
        if let Some(center) = self.center(cx) {
            ids.extend(self.unsent.iter().cloned());
            center.keep(ids);
        }
    }
    /// Takes out what was read while nobody told the client: before it was started, or while it had no connection.
    fn compare(&mut self, cx: &mut Context<Self>) {
        if self.center(cx).is_none() || !Workspace::of(cx).has("notifications") {
            return;
        }
        let input = NotificationListInput {
            unread: Some(true),
            limit: Some(100),
            ..Default::default()
        };
        cx.call::<NotificationList>(input, |this, answer, cx| {
            if let Ok(answer) = answer {
                let unread = answer.notifications.into_iter().map(|notice| notice.id);
                this.keep(unread.collect(), cx);
            }
        });
    }
    fn leave(&self, cx: &mut App) {
        if let Some(center) = self.center(cx) {
            center.keep(vec![]);
            center.count(0, None);
        }
        self.teller.update(cx, |teller, cx| {
            teller.by_system = false;
            cx.notify();
        });
    }

    /// Holds in mind that this one is dealt with. Says whether it was already.
    fn hold(&mut self, id: &str) -> bool {
        if self.told.iter().any(|(known, _)| known == id) {
            return true;
        }
        if self.told.len() >= MOST {
            self.told.pop_front();
        }
        self.told.push_back((id.to_owned(), String::new()));
        false
    }
    fn forget(&mut self, id: &str) {
        self.told.retain(|(known, _)| known != id);
    }

    fn new_one(&mut self, id: String, cx: &mut Context<Self>) {
        if self.hold(&id) {
            return;
        }
        let input = NotificationListInput {
            limit: Some(NEWEST),
            ..Default::default()
        };
        cx.call::<NotificationList>(input, move |this, answer, cx| {
            let Ok(answer) = answer else { return };
            let mut newest = answer.notifications.into_iter();
            let new = newest.find(|notice| notice.id == id);
            if let Some(new) = new.filter(|notice| notice.read_at.is_none()) {
                this.decide(new.into(), cx);
            }
        });
    }
    /// The same for one that waited, which may be older than what the list begins with.
    /// `asked` where the person said when it was to come.
    fn waited(&mut self, id: String, asked: bool, cx: &mut Context<Self>) {
        if self.hold(&id) {
            return;
        }
        let input = AttentionGetInput { id };
        cx.call::<AttentionGet>(input, move |this, answer, cx| {
            let Ok(answer) = answer else { return };
            let item = answer.item;
            let asked = asked || item.state == "snoozed";
            let there = item.read_at.is_none() && item.decided_at.is_none();
            if there && (asked || item.level == "P0" || item.at >= this.began) {
                this.decide(item.into(), cx);
            }
        });
    }

    fn decide(&mut self, new: New, cx: &mut Context<Self>) {
        let (id, silent) = (new.id.clone(), new.silent);
        let asks = move |api: Api| {
            let input = AttentionPreferencesGetInput::default();
            let wanted = api.call::<AttentionPreferencesGet>(&input);
            let silent = silent.unwrap_or_else(|| {
                let item = api.call::<AttentionGet>(&AttentionGetInput { id });
                item.is_ok_and(|answer| answer.item.popup_suppressed == Some(true))
            });
            (wanted.unwrap_or_default(), silent)
        };
        cx.work(asks, move |this, (wanted, silent), cx| {
            let (front, open) = in_front(&new.link, this.window, cx);
            let case = Case {
                level: new.level.as_deref(),
                kind: new.kind.as_deref(),
                silent,
                muted: (new.kind.as_ref()).is_some_and(|kind| wanted.muted_kinds.contains(kind)),
                held: held(&wanted, cx),
                away: this.teller.read(cx).busy,
                speaks: telling(&new.app).is_some(),
                front,
                open,
                rings: new.rings && !overs().is_empty(),
                system: this.by_system(cx),
            };
            match case.way() {
                Way::Nothing => {}
                Way::Later => this.forget(&new.id),
                Way::System => this.show(new, cx),
                Way::Window => this.offer(new, cx),
            }
        });
    }

    fn show(&mut self, new: New, cx: &mut Context<Self>) {
        if let Some((_, link)) = self.told.iter_mut().find(|(id, _)| *id == new.id) {
            link.clone_from(&new.link);
        }
        let worded = Workspace::of(cx).store.choice(WORDS).unwrap_or(true);
        let route = route(&new.link, cx);
        let app = telling(&new.app).filter(|_| worded && !new.rings);
        let reads = app.zip(route).map(|(app, route)| (app.reads)(&route, cx));
        cx.spawn(async move |this, cx| {
            let told = match reads {
                Some(reads) => reads.await,
                None => None,
            };
            let _ = this.update(cx, |this, cx| {
                // It may have been turned off in between.
                if let Some(center) = this.center(cx).filter(|_| this.by_system(cx)) {
                    center.show(note(new, told, worded, cx));
                }
            });
        })
        .detach();
    }

    /// Offers the system's notifications the first time there is something to tell, where the person was not asked: they
    /// see then what they are for. The system puts its own question after that.
    fn offer(&mut self, new: New, cx: &mut Context<Self>) {
        let store = Workspace::of(cx).store.clone();
        let system = self.system.as_ref();
        let unasked = system.filter(|system| {
            system.read(cx).allowed() == Some(Allowed::Unasked)
                && store.choice(CHOICE).unwrap_or(true)
                && !store.choice(DECLINED).unwrap_or(false)
        });
        let Some(system) = unasked.cloned() else {
            return;
        };
        self.first = Some(new);
        let window = self.window;
        cx.defer(move |cx| {
            let _ = window.update(cx, |_, window, cx| {
                Said::new(Kind::Note, cx.text("shell.notices.offer"))
                    .only(OFFER)
                    .action(cx.text("shell.notices.allow"), move |_, cx| {
                        system.update(cx, |system, cx| system.ask(cx));
                    })
                    .stays()
                    .on_closed(move |_, _| store.choose(DECLINED, &true))
                    .say(window, cx);
            });
        });
    }

    /// The person pressed a note of the system, or one of its buttons.
    fn answered(&mut self, answer: Answer, cx: &mut Context<Self>) {
        let ours = answer.of == Workspace::of(cx).account();
        match answer.done {
            Done::Opened => {
                let window = self.window;
                cx.defer(move |cx| {
                    let _ = window.update(cx, |_, window, cx| {
                        cx.activate(true);
                        // A place that has a window of its own comes to the front by itself, over this one.
                        window.activate_window();
                        if !ours {
                        } else if answer.link.is_empty() {
                            ows_ui::open(Route::of(["notifications"]), window, cx);
                        } else {
                            open_link(&answer.link, window, cx);
                        }
                    });
                });
                if ours {
                    self.read(answer.id, cx);
                }
            }
            Done::Read if ours => {
                if let Some((app, route)) = telling_of(&answer.link, cx) {
                    // Where it does not come through, what it is about stays unread as well.
                    (app.marks)(&route, cx).detach();
                }
                self.read(answer.id, cx);
            }
            Done::Replied(text) if ours && !text.trim().is_empty() => {
                self.reply(answer.id, answer.link, text, cx);
            }
            Done::Read | Done::Replied(_) => {}
        }
    }
    fn read(&mut self, id: String, cx: &mut Context<Self>) {
        if let Some(at) = self.unsent.iter().position(|unsent| *unsent == id) {
            self.unsent.remove(at);
            return;
        }
        let input = NotificationReadInput {
            ids: Some(vec![id]),
            ..Default::default()
        };
        // Where it does not come through, it stays unread in the list.
        cx.call::<NotificationRead>(input, |_, _, _| {});
    }
    fn reply(&mut self, id: String, link: String, text: String, cx: &mut Context<Self>) {
        let Some((app, route)) = telling_of(&link, cx) else {
            return;
        };
        let sent = (app.replies)(&route, text.clone(), cx);
        cx.spawn(async move |this, cx| {
            let sent = sent.await;
            let _ = this.update(cx, |this, cx| match sent {
                Ok(()) => this.read(id, cx),
                // The field is gone with what was written in it: it is given back where the person looks.
                Err(error) => {
                    let Some(center) = this.center(cx) else {
                        return;
                    };
                    let id = format!("{id} reply");
                    center.show(Note {
                        id: id.clone(),
                        title: cx.text("shell.notices.notSent").into(),
                        body: format!("{}\n{text}", cx.problem(&error)),
                        of: Workspace::of(cx).account(),
                        link,
                        open: cx.text("shell.notices.open").into(),
                        ..Note::default()
                    });
                    this.unsent.push(id);
                }
            });
        })
        .detach();
    }
}

fn held(wanted: &AttentionPreferencesGetOutput, cx: &App) -> bool {
    let until = [wanted.paused_until, wanted.focus_until];
    until.into_iter().flatten().any(|until| until > now(cx))
}
fn now(cx: &App) -> f64 {
    cx.clock().now().timestamp().as_millisecond() as f64
}
fn route(link: &str, cx: &App) -> Option<Route> {
    Route::parse(link, &Workspace::of(cx).api.address().to_string())
}

/// The app that knows more of the notice that leads to `link`.
fn telling_of(link: &str, cx: &App) -> Option<(Tells, Route)> {
    let route = route(link, cx)?;
    Some((telling(route.part(0)?)?, route))
}

/// What the system shows. Without words it says only which app it is from, and there is nothing to answer or to say
/// that it was read.
fn note(new: New, told: Option<Told>, worded: bool, cx: &App) -> Note {
    let app = cx.language().text_if(&format!("shell.told.{}", new.app));
    let answers = told.as_ref().is_some_and(|told| told.answers);
    let told = told.unwrap_or_else(|| Told {
        title: new.title.into(),
        body: new.body.into(),
        answers: false,
    });
    let (title, body) = if worded {
        (told.title.into(), told.body.into())
    } else {
        let name = || System::of(cx).map(|system| system.read(cx).name.clone());
        let app = app.map(String::from).or_else(name);
        (app.unwrap_or_default(), cx.text("shell.notices.new").into())
    };
    Note {
        id: new.id,
        group: new.about.unwrap_or(new.app),
        title,
        body,
        link: new.link,
        open: cx.text("shell.notices.open").into(),
        of: Workspace::of(cx).account(),
        // A call sounds by itself.
        sounds: new.urgent && !new.rings,
        read: (worded && !new.rings).then(|| cx.text("shell.notices.read").into()),
        reply: (worded && answers).then(|| Reply {
            label: cx.text("shell.notices.reply").into(),
            hint: cx.text("shell.notices.reply.hint").into(),
            send: cx.text("shell.notices.reply.send").into(),
        }),
    }
}

/// Whether what is told of is open in front of the person already: the same place, or the conversation a message of it
/// is in.
fn is_open(link: &Route, at: &Route) -> bool {
    let conversation = |route: &Route| match &route.path[..] {
        [chat, sort, id, ..] if chat == "chat" && sort == "c" => Some(id.clone()),
        _ => None,
    };
    match (conversation(link), conversation(at)) {
        (Some(told), Some(open)) => told == open,
        _ => link.path.len() > 1 && link.path == at.path,
    }
}
/// Whether a request is asked where the person sees it, as under their message.
fn is_asked(link: &Route) -> bool {
    matches!(&link.path[..], [requests, id] if requests == "requests" && is_in_place(id))
}
/// Whether a window of the client is in front, and whether it shows what `link` leads to. A file or a conversation may
/// have a window of its own.
fn in_front(link: &str, own: AnyWindowHandle, cx: &mut App) -> (bool, bool) {
    let link = route(link, cx);
    let client = Workspace::now(cx);
    for window in cx.windows() {
        let at = window.update(cx, |_, window, cx| {
            window.is_window_active().then(|| beside::now(window, cx))
        });
        let Ok(Some(now)) = at else { continue };
        // Another window without a place of its own, as that of a call, says where the client's is.
        let knows = window == own || now != client;
        let at = now.read(cx).at.clone().filter(|_| knows);
        let asked = link.as_ref().is_some_and(is_asked);
        let open = link.zip(at).is_some_and(|(link, at)| is_open(&link, &at));
        return (true, asked || open);
    }
    (false, false)
}

/// The window's own handle, which the taskbar of Windows asks for.
#[cfg(windows)]
fn handle(window: &Window) -> Option<isize> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    match HasWindowHandle::window_handle(window).ok()?.as_raw() {
        RawWindowHandle::Win32(handle) => Some(handle.hwnd.get()),
        _ => None,
    }
}
#[cfg(not(windows))]
fn handle(_: &Window) -> Option<isize> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_open_is_not_announced() {
        let route = |link: &str| Route::parse(link, "").expect("a place");
        let open = |link: &str, at: &str| is_open(&route(link), &route(at));
        // A message of the conversation that is read, whatever else of it is open.
        assert!(open("/#/chat/c/one/m/two", "#/chat/c/one"));
        assert!(open("/#/chat/c/one/m/two", "#/chat/c/one/t/three"));
        assert!(!open("/#/chat/c/one/m/two", "#/chat/c/other"));
        assert!(!open("/#/chat/c/one", "#/chat"));
        assert!(open("/#/tasks/item/one", "#/tasks/item/one"));
        assert!(!open("/#/tasks/item/one", "#/tasks/item/other"));
        // The first page of an app is no thing of its own.
        assert!(!open("/#/calendar?event=one", "#/calendar"));
    }

    #[test]
    fn what_is_new_is_told_in_one_place() {
        let message = Case {
            level: Some("P1"),
            kind: Some("chat.direct"),
            system: true,
            ..Case::default()
        };
        // Wherever the person is, unless they look at it.
        assert_eq!(message.way(), Way::System);
        let front = |open| Case {
            front: true,
            open,
            ..message.clone()
        };
        assert_eq!(front(false).way(), Way::System);
        assert_eq!(front(true).way(), Way::Nothing);
        // It is open in a window that is behind another program's.
        let behind = Case {
            open: true,
            ..message.clone()
        };
        assert_eq!(behind.way(), Way::System);
        // Where the system shows nothing, the window does.
        let refused = Case {
            system: false,
            ..front(false)
        };
        assert_eq!(refused.way(), Way::Window);
    }

    #[test]
    fn a_ringing_call_is_told_once() {
        let call = Case {
            level: Some("P0"),
            rings: true,
            system: true,
            ..Case::default()
        };
        assert_eq!(call.way(), Way::System);
        let front = Case {
            front: true,
            ..call.clone()
        };
        // It rings over the window, with its buttons.
        assert_eq!(front.way(), Way::Nothing);
    }

    #[test]
    fn quiet_times_are_kept() {
        let of = |level: &'static str| Case {
            level: Some(level),
            system: true,
            ..Case::default()
        };
        // What is only for information waits in the list, and so does a kind that was muted, unless it is urgent.
        assert_eq!(of("P3").way(), Way::Nothing);
        let muted = |level| Case {
            muted: true,
            ..of(level)
        };
        assert_eq!(muted("P1").way(), Way::Nothing);
        assert_eq!(muted("P0").way(), Way::System);
        // Nor does what the server itself holds back.
        let silent = Case {
            silent: true,
            ..of("P0")
        };
        assert_eq!(silent.way(), Way::Nothing);
        let held = |level| Case {
            held: true,
            ..of(level)
        };
        assert_eq!(held("P0").way(), Way::Later);
        assert_eq!(held("P3").way(), Way::Nothing);
        // A meeting holds back all but what is urgent, and what somebody writes to them.
        let away = |level, speaks| Case {
            away: true,
            speaks,
            ..of(level)
        };
        assert_eq!(away("P1", false).way(), Way::Later);
        assert_eq!(away("P0", false).way(), Way::System);
        assert_eq!(away("P2", true).way(), Way::System);
        // A person who tries it sees it, though it is no more than information.
        let tried = Case {
            kind: Some("notifications.test"),
            ..of("P3")
        };
        assert_eq!(tried.way(), Way::System);
    }
}
