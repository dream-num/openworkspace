//! The agent programs on the person's computers (decision 0152): which are connected, what each may do, and the turns
//! that this computer does for them. It lives as long as the workspace is open, whatever is on the screen.
//!
//! The key of a connection is in the system's keychain and in memory. It goes into the calls that take it, and is
//! neither shown nor kept anywhere else. The path of a folder never leaves this computer.

mod act;
mod answerer;
mod choice;
mod connect;
mod lines;
mod programs;

pub use act::{ACTS, Act, Whole};
pub use answerer::Answerer;
use choice::in_terminal;
pub use choice::{Obstacle, obstacle};
pub use programs::Programs;

use crate::frame::is_member;
use futures_channel::mpsc;
use futures_util::StreamExt;
use gpui::{App, AppContext, Context, Entity, Global, SharedString, Subscription};
use ows_api::{
    Capability,
    copilot::{
        DeviceBind, DeviceBindInput, DeviceList, DeviceListInput, DeviceListOutput, DeviceRemove,
        DeviceRemoveInput, DeviceStartInput, DeviceUpdate, DeviceUpdateInput,
        device_list::{Allowed, Device, Version},
        device_update::Choice,
        session_read,
    },
};
use ows_client::{Api, CallError, Keychain, Secrets, Store, live::Event};
use ows_harness::{
    Kind, Limits, Problem, Program, Reason, folder_fits,
    runner::{self, Around, Bound, Checked, Kept, News, Pace, Runner, Why},
    work::{
        Desk, Key, Ruling, SEEN_ROUTE, Seen, SeenAnswer, Unheard, WORK_ROUTE, WorkAnswer, WorkAsk,
    },
};
use ows_ui::{Answer, Calls, Language, Loaded, Words, Workspace, work};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    collections::{HashMap, HashSet, VecDeque},
    path::PathBuf,
    sync::{Arc, Mutex},
    time::Duration,
};

/// What this computer remembers of its connections, among what is the person's own.
const KEPT: &str = "agents";
/// What tells this installation from others. It belongs to the computer.
const INSTALLATION: &str = "agents.installation";
/// How often the list is read again: nothing says that a computer went away, it is only no longer heard of.
const AGAIN: Duration = Duration::from_secs(60);
/// How long the client waits for a program to end when it closes.
const LEAVES: Duration = Duration::from_millis(700);

/// When the person is asked: where a program uses the network or a sign-in, or each time.
const OUTSIDE: &str = "outside";
const ALWAYS: &str = "always";

type Look = dyn Fn(&[Kind]) -> Vec<Program> + Send + Sync;

/// What it works with. The client uses the computer's programs and its keychain; a tour brings its own.
#[derive(Clone)]
pub struct Means {
    pub secrets: Arc<dyn Secrets>,
    pub look: Arc<Look>,
    /// The client's own folder for these programs.
    pub place: PathBuf,
    /// What is picked where the system would ask for a folder.
    pub picked: Option<PathBuf>,
    /// What the computer is called, until the person calls it otherwise.
    pub name: String,
}
impl Global for Means {}

impl Means {
    fn of(account: &str, cx: &App) -> Self {
        if let Some(means) = cx.try_global::<Self>() {
            return means.clone();
        }
        let system = match ows_client::SYSTEM {
            "macos" => "Mac",
            "windows" => "Windows",
            _ => "Linux",
        };
        Self {
            secrets: Arc::new(Keychain),
            look: Arc::new(ows_harness::look),
            place: Store::folder().join("agents").join(short(&[account])),
            picked: None,
            name: ows_harness::computer().unwrap_or_else(|| system.into()),
        }
    }
}

/// A name made of several words, from which none of them can be read.
fn short(words: &[&str]) -> String {
    let digest = Sha256::digest(words.join("\n"));
    digest[..16]
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}
/// Under what the key of a connection is in the keychain.
fn secret(connection: &str) -> String {
    format!("agent {connection}")
}

/// The workspace, as the turns see it. Nothing that goes or comes this way is kept on the computer.
struct Wire(Api);
impl Desk for Wire {
    fn seen(&self, seen: &Seen) -> Result<SeenAnswer, Unheard> {
        self.0
            .post(SEEN_ROUTE, seen)
            .map_err(|error| unheard(&error))
    }
    fn work(&self, ask: &WorkAsk) -> Result<WorkAnswer, Unheard> {
        self.0
            .post(WORK_ROUTE, ask)
            .map_err(|error| unheard(&error))
    }
}
fn unheard(error: &CallError) -> Unheard {
    match error {
        CallError::Offline => Unheard::Offline,
        CallError::SignedOut => Unheard::SignedOut,
        CallError::Refused(refused) => match refused.status {
            404 => Unheard::Gone,
            403 => Unheard::Refused,
            // It may work again in a moment.
            408 | 429 | 500.. => Unheard::Offline,
            _ => Unheard::Wrong,
        },
        CallError::Unreadable(_) => Unheard::Wrong,
    }
}

/// Starts a turn with a connected program. The answer is the whole run, as that of any other start.
pub struct Start;
impl Capability for Start {
    const ID: &'static str = "copilot.device.start";
    type Input = DeviceStartInput;
    type Output = session_read::Turn;
}

/// Who answers the person's next question.
pub enum Answers {
    /// It is not known yet. To ask the organization's model instead would be a change nobody was told of.
    Unread,
    Organization,
    Program(Box<Device>, Option<Key>),
}

/// What the person says of a program that they connect.
pub struct Wanted {
    pub kind: Kind,
    pub version: String,
    /// Nobody tried this client with that version.
    pub untested: bool,
    pub models: Vec<ows_harness::Model>,
    /// What it answers with, where that is not the program's own.
    pub choice: Choice,
    /// It runs as in the person's own terminal, where nothing was tried of what holds it.
    pub terminal: bool,
    pub can: ows_harness::Can,
    /// What the computer is called.
    pub name: String,
    pub folder: Option<PathBuf>,
    pub changes: bool,
    pub outside: bool,
    /// Whether the person is asked every time, and not only where it leaves their computer.
    pub always: bool,
    pub remote: bool,
    pub handover: bool,
    pub main: bool,
}

impl Wanted {
    /// Without what the organization does not allow, also where it changed its mind while the person chose. Work that
    /// is handed over begins elsewhere, as what is started from the web does.
    fn within(mut self, allowed: Option<&Allowed>) -> Self {
        let may = |of: fn(&Allowed) -> bool| allowed.is_some_and(of);
        self.changes &= may(|allowed| allowed.changes);
        self.outside &= self.changes && may(|allowed| allowed.outside);
        self.remote &= may(|allowed| allowed.remote);
        self.handover &= may(|allowed| allowed.remote);
        self
    }
}

/// Whether the workspace asks for the key of the connection: what gives a program more is turned on at its computer.
fn gives_more(update: &DeviceUpdateInput) -> bool {
    let turned_on = [
        update.changes,
        update.outside,
        update.remote,
        update.handover,
    ];
    turned_on.contains(&Some(true)) || update.asks.as_deref() == Some(OUTSIDE)
}

pub struct Computer {
    account: String,
    store: Store,
    pub means: Means,
    /// This installation, as the workspace knows it: another one at each workspace.
    pub installation: String,
    pub list: Loaded<DeviceListOutput>,
    /// Whether the organization has a model that answers, once it is known. It is asked only where a program answers.
    pub organization: Option<bool>,
    kept: Vec<Kept>,
    keys: HashMap<String, Key>,
    /// Connections whose program is being looked at because the person asked for it.
    checking: HashSet<String>,
    /// Connections whose calls were refused. The list says whether they are gone.
    refused: HashSet<String>,
    runner: Option<Arc<Runner>>,
    tell: mpsc::UnboundedSender<News>,
    language: Arc<Mutex<Language>>,
    /// Which reading of the list is the last. One that was asked for before a change says how it was before it.
    turn: usize,
    /// Changes go one after the other, so that the last one said is the one that is kept.
    changes: VecDeque<DeviceUpdateInput>,
    busy: bool,
    /// The list without the changes that are on their way.
    before: Option<DeviceListOutput>,
    /// The connection whose change was refused, and why.
    pub wrong: Option<(String, SharedString)>,
    _hub: Subscription,
}

struct Current(Entity<Computer>);
impl Global for Current {}

/// Does the turns of this computer for whoever is signed in, and ends when they leave. The client calls it once, when
/// it starts.
pub fn begin(cx: &mut App) {
    cx.observe_global::<Workspace>(|cx| {
        if Workspace::try_of(cx).is_some() {
            return drop(Computer::of(cx));
        }
        if let Some(Current(computer)) = cx.try_global::<Current>() {
            let computer = computer.clone();
            cx.remove_global::<Current>();
            computer.update(cx, |computer, _| computer.leaves());
        }
    })
    .detach();
}

impl Computer {
    /// The one of whoever is signed in now.
    pub fn of(cx: &mut App) -> Entity<Self> {
        let account = Workspace::of(cx).account();
        if let Some(Current(computer)) = cx.try_global::<Current>()
            && computer.read(cx).account == account
        {
            return computer.clone();
        }
        let computer = cx.new(|cx| Self::new(account, cx));
        cx.set_global(Current(computer.clone()));
        computer
    }

    fn new(account: String, cx: &mut Context<Self>) -> Self {
        let (tell, mut told) = mpsc::unbounded();
        cx.spawn(async move |this, cx| {
            while let Some(news) = told.next().await {
                if this.update(cx, |this, cx| this.hears(news, cx)).is_err() {
                    return;
                }
            }
        })
        .detach();
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(AGAIN).await;
                if this.update(cx, Self::looks_again).is_err() {
                    return;
                }
            }
        })
        .detach();
        cx.on_app_quit(|this, _| {
            this.quit();
            async {}
        })
        .detach();
        let hub = Workspace::hub(cx);
        let hub = cx.subscribe(&hub, |this, _, news: &ows_ui::News, cx| {
            this.heeds(news, cx)
        });
        let store = Workspace::of(cx).store.clone();
        let installation = store.choice(INSTALLATION).unwrap_or_else(|| {
            let new = ows_client::random::<16>();
            store.choose(INSTALLATION, &new);
            new
        });
        let mut this = Self {
            means: Means::of(&account, cx),
            installation: short(&[&installation, &account]),
            list: Loaded::Waiting,
            organization: None,
            kept: store.own(&account, KEPT).unwrap_or_default(),
            keys: HashMap::new(),
            checking: HashSet::new(),
            refused: HashSet::new(),
            runner: None,
            tell,
            language: Arc::new(Mutex::new(cx.language())),
            turn: 0,
            changes: VecDeque::new(),
            busy: false,
            before: None,
            wrong: None,
            _hub: hub,
            account,
            store,
        };
        this.unlocks(cx);
        this.read(cx);
        this
    }

    /// Takes the keys of this computer's connections out of the keychain, and begins with their turns.
    fn unlocks(&self, cx: &mut Context<Self>) {
        if self.kept.is_empty() {
            return;
        }
        let ids: Vec<_> = self.kept.iter().map(|kept| kept.id.clone()).collect();
        let secrets = self.means.secrets.clone();
        let keys = work::aside(move || {
            let key = |id: String| Some((id.clone(), Key::new(secrets.kept(&secret(&id)).ok()??)));
            ids.into_iter().filter_map(key).collect::<Vec<_>>()
        });
        cx.spawn(async move |this, cx| {
            let Ok(keys) = keys.await else { return };
            let _ = this.update(cx, |this, cx| {
                for (id, key) in keys {
                    this.keys.entry(id).or_insert(key);
                }
                this.serves(cx);
                cx.notify();
            });
        })
        .detach();
    }

    /// Does the turns of the connections that this computer has the keys of.
    fn serves(&mut self, cx: &App) {
        let bound = self.kept.iter().filter_map(|kept| {
            let key = self.keys.get(&kept.id)?.clone();
            let kept = kept.clone();
            (!self.refused.contains(&kept.id)).then_some(Bound { kept, key })
        });
        let bound: Vec<_> = bound.collect();
        if bound.is_empty() {
            self.runner = None;
            return;
        }
        if self.runner.is_none() {
            let (tell, language, look) = (
                self.tell.clone(),
                self.language.clone(),
                self.means.look.clone(),
            );
            self.runner = Some(Arc::new(Runner::new(Around {
                // What it does follows from what the workspace says now, and never from what it said.
                desk: Box::new(Wire(Workspace::of(cx).api.fresh())),
                place: self.means.place.clone(),
                look: Box::new(move |kinds| look(kinds)),
                words: Box::new(move |kind, why| {
                    let language = *language.lock().unwrap();
                    says(kind, why, language).to_string()
                }),
                tell: Box::new(move |news| drop(tell.unbounded_send(news))),
                limits: Limits::default(),
                pace: Pace::default(),
            })));
        }
        if let Some(runner) = &self.runner {
            runner.set(bound);
        }
    }

    /// What the turns tell.
    fn hears(&mut self, news: News, cx: &mut Context<Self>) {
        match news {
            News::Kept(mut now) => {
                self.checking.remove(&now.id);
                let Some(kept) = self.kept.iter_mut().find(|kept| kept.id == now.id) else {
                    return;
                };
                if now.folder != kept.folder {
                    // The person chose another one meanwhile.
                    now.folder.clone_from(&kept.folder);
                    now.threads.clear();
                }
                *kept = now;
                self.remembers();
            }
            // The list says whether it is gone, or only not this computer's any more.
            News::Gone(id) => {
                self.refused.insert(id);
                self.read(cx);
            }
        }
        cx.notify();
    }
    fn remembers(&self) {
        match self.kept.is_empty() {
            true => self.store.drop_own(&self.account, KEPT),
            false => self.store.keep_own(&self.account, KEPT, &self.kept),
        }
    }

    /// What the workspace tells everyone who is there.
    fn heeds(&mut self, news: &ows_ui::News, cx: &mut Context<Self>) {
        match news {
            ows_ui::News::Event(event) => self.heeds_event(event, cx),
            ows_ui::News::Reread | ows_ui::News::Online(true) => {
                *self.language.lock().unwrap() = cx.language();
                if let Some(runner) = &self.runner {
                    runner.ask();
                }
                self.read(cx);
            }
            _ => cx.notify(),
        }
    }
    fn heeds_event(&mut self, event: &Event, cx: &mut Context<Self>) {
        let connection = event.data["device"].as_str().unwrap_or_default();
        match event.kind.as_str() {
            "copilot.device.asked" => {
                let task = event.data["task"].as_str();
                if let (Some(runner), Some(task)) = (&self.runner, task) {
                    runner.asked(connection, task);
                }
            }
            "copilot.device.changed" => {
                if event.data["removed"] == true {
                    self.forgets(connection, cx);
                }
                self.read(cx);
            }
            kind if kind.starts_with("models.") => self.asks_for_model(cx),
            _ => {}
        }
    }

    /// Reads the list again, where there is something in it that changes without a word.
    fn looks_again(&mut self, cx: &mut Context<Self>) {
        if !self.refused.is_empty() {
            // The list was not read since: the connections are tried again.
            self.refused.clear();
            self.serves(cx);
        }
        if (self.list.ready()).is_none_or(|list| !list.devices.is_empty()) {
            self.read(cx);
        }
    }

    pub fn read(&mut self, cx: &mut Context<Self>) {
        if !is_member(cx) || !Workspace::of(cx).has("copilot") {
            self.list = Loaded::Ready(DeviceListOutput::default());
            return;
        }
        // What is shown is ahead of the workspace until the last change was taken. The list is read again then.
        if self.busy {
            return;
        }
        self.turn += 1;
        let turn = self.turn;
        cx.call::<DeviceList>(DeviceListInput {}, move |this, answer, cx| {
            if this.turn == turn {
                this.takes(answer, cx);
            }
        });
    }
    /// Takes the list as it was read. One that could not be read leaves what is known.
    pub fn takes(&mut self, answer: Answer<DeviceListOutput>, cx: &mut Context<Self>) {
        self.list.take(or_none(answer));
        let Some(list) = self.list.ready() else {
            return;
        };
        let there: HashSet<_> = list.devices.iter().map(|one| one.id.clone()).collect();
        let answers = !list.devices.is_empty();
        for id in std::mem::take(&mut self.refused) {
            if there.contains(&id) {
                // It is another computer's now, or was connected again. This one has to be connected anew.
                self.loses(&id);
            }
        }
        let gone = self.kept.iter().filter(|kept| !there.contains(&kept.id));
        for id in gone.map(|kept| kept.id.clone()).collect::<Vec<_>>() {
            self.forgets(&id, cx);
        }
        match answers {
            true if self.organization.is_none() => self.asks_for_model(cx),
            true => {}
            false => self.organization = None,
        }
        cx.notify();
    }
    fn asks_for_model(&self, cx: &mut Context<Self>) {
        cx.usable("copilot.run.start", |this, usable, _| {
            this.organization = Some(usable);
        });
    }

    /// Forgets the key of a connection. The keychain is asked aside: it may ask the person.
    fn loses(&mut self, id: &str) {
        self.keys.remove(id);
        let (secrets, name) = (self.means.secrets.clone(), secret(id));
        drop(work::aside(move || secrets.forget(&name)));
    }
    /// Forgets everything this computer has of a connection.
    fn forgets(&mut self, id: &str, cx: &mut Context<Self>) {
        if !self.kept.iter().any(|kept| kept.id == id) && !self.keys.contains_key(id) {
            return;
        }
        self.kept.retain(|kept| kept.id != id);
        self.remembers();
        self.loses(id);
        self.serves(cx);
        let own = runner::own(&self.means.place, id);
        drop(work::aside(move || std::fs::remove_dir_all(own)));
        cx.notify();
    }

    /// What this computer remembers of a connection, where it has its key.
    pub fn here(&self, id: &str) -> Option<&Kept> {
        self.keys.contains_key(id).then(|| self.remembered(id))?
    }
    pub fn remembered(&self, id: &str) -> Option<&Kept> {
        self.kept.iter().find(|kept| kept.id == id)
    }
    pub fn is_checking(&self, id: &str) -> bool {
        self.checking.contains(id)
    }
    pub fn allowed(&self) -> Option<&Allowed> {
        self.list.ready()?.allowed.as_ref()
    }
    /// What an administrator says of versions, as the programs are looked at with it.
    fn rulings(&self) -> Vec<Ruling> {
        let versions = self.allowed().into_iter().flat_map(|one| &one.versions);
        let ruling = |one: &Version| Ruling {
            agent: one.agent.clone(),
            version: one.version.clone(),
            allow: one.allow,
        };
        versions.map(ruling).collect()
    }

    /// The connection that answers the person's assistant.
    pub fn main(&self) -> Option<&Device> {
        self.list.ready()?.devices.iter().find(|one| one.main)
    }
    /// Why it cannot answer a question from here.
    pub fn obstacle(&self, device: &Device) -> Option<Obstacle> {
        obstacle(device, self.allowed(), self.keys.contains_key(&device.id))
    }
    /// A choice for the open conversation leaves Settings and handover permissions alone.
    pub fn answering(&self, picked: Option<&str>) -> Option<&Device> {
        let devices = &self.list.ready()?.devices;
        match picked {
            Some(id) => devices.iter().find(|one| one.id == id),
            None => self.main(),
        }
    }
    pub fn answers(&self, picked: Option<&str>) -> Answers {
        if self.list.ready().is_none() {
            return Answers::Unread;
        }
        match self.answering(picked) {
            None => Answers::Organization,
            Some(device) => {
                let key = self.keys.get(&device.id).cloned();
                Answers::Program(Box::new(device.clone()), key)
            }
        }
    }

    /// Looks at the program of a connection again, as after the person signed in.
    pub fn check(&mut self, id: &str, cx: &mut Context<Self>) {
        if let Some(runner) = &self.runner {
            self.checking.insert(id.to_owned());
            runner.check(id);
            cx.notify();
        }
    }

    /// Connects a program of this computer. `then` hears whether the workspace took it.
    pub fn bind(
        &mut self,
        wanted: Wanted,
        cx: &mut Context<Self>,
        then: impl FnOnce(Answer<()>, &mut App) + 'static,
    ) {
        let wanted = wanted.within(self.allowed());
        let models = ows_harness::work::told(&wanted.models);
        let folder = wanted.folder.as_ref();
        let input = DeviceBindInput {
            device: self.installation.clone(),
            device_name: wanted.name.clone(),
            agent: wanted.kind.id().into(),
            version: Some(wanted.version.chars().take(40).collect()),
            // Only said where it is so.
            untested: wanted.untested.then_some(true),
            folder: folder.and_then(|folder| folder_name(folder)),
            changes: Some(wanted.changes),
            outside: Some(wanted.outside),
            remote: Some(wanted.remote),
            handover: Some(wanted.handover),
            main: Some(wanted.main),
            asks: Some(if wanted.always { ALWAYS } else { OUTSIDE }.into()),
            models: serde_json::from_value(models).ok(),
            choice: Some(wanted.choice.clone()),
        };
        let secrets = self.means.secrets.clone();
        let bind = move |api: Api| -> Answer<_> {
            let answer = api.call::<DeviceBind>(&input)?;
            // Without a keychain it is known until the client closes, as the session is.
            let _ = secrets.keep(&secret(&answer.device.id), &answer.key);
            Ok((answer.device.id, Key::new(answer.key)))
        };
        cx.work(bind, move |this, bound, cx| {
            let answer = bound.map(|(id, key)| {
                let kept = Kept {
                    id: id.clone(),
                    agent: wanted.kind.id().into(),
                    folder: wanted.folder,
                    checked: Some(Checked {
                        version: wanted.version,
                        change: wanted.can.change,
                        command: wanted.can.command,
                        outside: wanted.can.outside,
                        terminal: wanted.terminal,
                        ..Checked::default()
                    }),
                    threads: vec![],
                };
                // One program has one connection here: the new one takes the place of the old.
                let old = this.kept.iter().find(|known| known.agent == kept.agent);
                if let Some(old) = old.map(|old| old.id.clone()) {
                    this.kept.retain(|known| known.id != old);
                    if old != id {
                        this.loses(&old);
                    }
                }
                this.kept.push(kept);
                this.keys.insert(id, key);
                this.remembers();
                this.serves(cx);
                // A list that was asked for before does not have it.
                this.read(cx);
            });
            cx.notify();
            // Whoever asked may look at this once it is as it will be.
            cx.defer(move |cx| then(answer, cx));
        });
    }

    /// Shows a change at once, and takes it back where it is refused.
    pub fn change(&mut self, mut update: DeviceUpdateInput, cx: &mut Context<Self>) {
        self.wrong = None;
        if gives_more(&update) {
            let key = self.keys.get(&update.id);
            update.key = key.map(|key| key.say().to_owned());
        }
        if let Some(list) = self.list.ready_mut() {
            self.before.get_or_insert_with(|| list.clone());
            shows(&mut list.devices, &update);
        }
        self.changes.push_back(update);
        self.sends(cx);
        cx.notify();
    }
    fn sends(&mut self, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let Some(update) = self.changes.pop_front() else {
            self.before = None;
            return self.read(cx);
        };
        self.busy = true;
        // A list that is on its way says how it was before.
        self.turn += 1;
        let id = update.id.clone();
        let is_level = update.outside.is_some();
        cx.call::<DeviceUpdate>(update, move |this, answer, cx| {
            this.busy = false;
            if let (Ok(_), true, Some(runner)) = (&answer, is_level, &this.runner) {
                // The program is looked at as it runs from now on.
                runner.ask();
            }
            if let Err(error) = answer {
                this.changes.clear();
                this.wrong = Some((id, cx.problem(&error)));
                if let Some(before) = this.before.take() {
                    this.list = Loaded::Ready(before);
                }
            }
            this.sends(cx);
        });
    }

    /// Gives a program another folder, or none.
    pub fn takes_folder(&mut self, id: &str, folder: Option<PathBuf>, cx: &mut Context<Self>) {
        let list = self.list.ready();
        let device = list.and_then(|list| list.devices.iter().find(|one| one.id == id));
        let terminal = device.is_some_and(|device| in_terminal(device, self.allowed()));
        let Some(kept) = self.kept.iter_mut().find(|kept| kept.id == id) else {
            return;
        };
        let name = folder.as_ref().and_then(|folder| folder_name(folder));
        let none = folder.is_none() && !terminal;
        kept.folder = folder;
        kept.threads.clear();
        self.remembers();
        self.serves(cx);
        self.checking.insert(id.to_owned());
        let update = DeviceUpdateInput {
            id: id.to_owned(),
            folder: Some(name),
            // Held to a folder it has none to change anything in. As in the terminal it does not need one.
            changes: none.then_some(false),
            outside: none.then_some(false),
            ..Default::default()
        };
        self.change(update, cx);
    }

    /// Ends a connection, here or on another computer. `then` hears whether it ended.
    pub fn remove(
        &mut self,
        id: String,
        cx: &mut Context<Self>,
        then: impl FnOnce(Answer<()>, &mut App) + 'static,
    ) {
        let input = DeviceRemoveInput { id: id.clone() };
        cx.call::<DeviceRemove>(input, move |this, answer, cx| {
            if answer.is_ok() {
                this.forgets(&id, cx);
                if let Some(list) = this.list.ready_mut() {
                    list.devices.retain(|device| device.id != id);
                }
                this.read(cx);
            }
            cx.notify();
            cx.defer(move |cx| then(answer.map(drop), cx));
        });
    }

    /// The person left the workspace. Where they signed out nothing of theirs stays, and the keys are theirs.
    fn leaves(&mut self) {
        let runner = self.runner.take();
        let kept: Option<Vec<Kept>> = self.store.own(&self.account, KEPT);
        let signed_out = kept.is_none() && !self.kept.is_empty();
        let ids: Vec<_> = self.kept.iter().map(|kept| kept.id.clone()).collect();
        let (secrets, place) = (self.means.secrets.clone(), self.means.place.clone());
        self.keys.clear();
        // A program takes a moment to end, and the window does not wait for it.
        drop(work::apart(move || {
            if let Some(runner) = runner {
                runner.leave(LEAVES);
            }
            if signed_out {
                for id in ids {
                    let _ = secrets.forget(&secret(&id));
                }
                let _ = std::fs::remove_dir_all(place);
            }
        }));
    }
    /// The client closes. It waits a moment, so that no program goes on without it and nobody waits for this computer.
    fn quit(&mut self) {
        if let Some(runner) = self.runner.take() {
            runner.leave(LEAVES);
        }
    }
}

/// Where nobody may use one, or the workspace knows none of this, there is nothing to show and nothing went wrong.
pub fn or_none(answer: Answer<DeviceListOutput>) -> Answer<DeviceListOutput> {
    const ABSENT: [&str; 5] = [
        "not_found",
        "forbidden",
        "not_enabled",
        "not_configured",
        "unsupported",
    ];
    match answer {
        Err(CallError::Refused(refused)) if ABSENT.contains(&refused.code.as_str()) => {
            Ok(DeviceListOutput::default())
        }
        answer => answer,
    }
}

/// Shows a change in the list as the workspace will answer it.
fn shows(devices: &mut [Device], update: &DeviceUpdateInput) {
    for device in devices {
        if device.id != update.id {
            // One program is the assistant, or none.
            device.main &= update.main != Some(true);
            continue;
        }
        let set = |to: &mut bool, said: Option<bool>| *to = said.unwrap_or(*to);
        set(&mut device.changes, update.changes);
        set(&mut device.outside, update.outside);
        set(&mut device.remote, update.remote);
        set(&mut device.handover, update.handover);
        set(&mut device.main, update.main);
        if let Some(asks) = &update.asks {
            device.asks.clone_from(asks);
        }
        if let Some(name) = &update.device_name {
            device.device_name.clone_from(name);
        }
        if let Some(folder) = &update.folder {
            device.folder.clone_from(folder);
        }
        if let Some(choice) = &update.choice {
            device.choice.model.clone_from(&choice.model);
            device.choice.effort.clone_from(&choice.effort);
            device.choice.speed.clone_from(&choice.speed);
        }
    }
}

/// What the workspace hears of a folder: its name.
fn folder_name(folder: &std::path::Path) -> Option<String> {
    let name = folder.file_name()?.to_string_lossy();
    let name: String = name
        .chars()
        .filter(|letter| !letter.is_control() && !matches!(letter, '/' | '\\'))
        .take(100)
        .collect();
    (!name.trim().is_empty()).then(|| name.trim().to_owned())
}

/// Whether the folder of a connection is still one that a program is given.
pub fn folder_stands(kept: &Kept) -> bool {
    kept.folder
        .as_ref()
        .is_none_or(|folder| folder_fits(folder))
}

/// Why a program did not answer, in the person's words.
pub fn says(kind: Kind, why: &Why, language: Language) -> SharedString {
    let is_out = matches!(
        why,
        Why::Problem(Problem::SignedOut) | Why::Reason(Reason::SignedOut)
    );
    if is_out && kind.has_key() {
        let given = [("name", kind.name().into())];
        return language.text_with("copilot.computer.noKey", &given);
    }
    let id = match why {
        Why::Problem(Problem::Missing) => "missing",
        Why::Problem(Problem::SignedOut) | Why::Reason(Reason::SignedOut) => "signedOut",
        Why::Problem(Problem::Busy) => "busy",
        Why::Problem(Problem::Folder) => "folder",
        Why::Problem(Problem::Unfit) | Why::Reason(Reason::Unfit) => "unfit",
        Why::Problem(Problem::Slow) => "slow",
        Why::Problem(Problem::Loose) => "loose",
        Why::Reason(Reason::Limit) => "limit",
        Why::Reason(Reason::Unreachable) => "unreachable",
        Why::Reason(Reason::TooLong) => "tooLong",
        Why::Reason(Reason::TooMuch) => "tooMuch",
        Why::Reason(Reason::Broke | Reason::Forgot) => "broke",
        Why::Reason(Reason::Silent) => "silent",
        Why::Leaves => "leaves",
        Why::Cut(missing) => {
            let given = [("name", kind.name().into()), ("count", (*missing).into())];
            return language.text_with("copilot.computer.askCut", &given);
        }
        Why::Reason(Reason::Said(words)) => {
            let given = [("name", kind.name().into()), ("words", words.into())];
            return language.text_with("copilot.computer.wrong.said", &given);
        }
    };
    let given = [("name", kind.name().into())];
    language.text_with(&format!("copilot.computer.wrong.{id}"), &given)
}

/// What a program asks to do on a computer, by the capability under which it asks.
pub fn act_of(capability: &str, input: &Value) -> Option<Act> {
    ACTS.contains(&capability).then(|| Act::of(input)).flatten()
}

#[cfg(test)]
mod tests;
