//! Mail: the person's mailboxes with their folders and labels, the list, the conversation that is open beside it, and
//! what is being written. The page's app is `modules/mail/client/WebMail.tsx`.

mod act;
mod add;
mod assist;
mod body;
mod cache;
mod compose;
mod desk;
mod help;
mod known;
mod list;
mod mailboxes;
mod outbox;
mod pages;
mod reading;
mod search;
mod settings;
mod side;
#[cfg(test)]
mod tests;
mod told;

use crate::known::{Folder, Label, Mailbox};
use assist::Offered;
use compose::{Composer, Start};
use gpui::{
    AnyElement, AnyWindowHandle, App, AppContext, Context, Div, Entity, FocusHandle, IntoElement,
    MouseDownEvent, Render, SharedString, Stateful, Subscription, Task, WeakEntity, Window, div,
    prelude::*, px,
};
use gpui_component::{
    VirtualListScrollHandle,
    dialog::Dialog,
    input::{InputEvent, InputState},
};
use help::panel::Panel;
use mailboxes::{ALL, can_read, can_send, waits};
use ows_api::mail::{
    FolderList, FolderListInput, FolderListOutput, MailboxList, MailboxListInput, MailboxWatch,
    MailboxWatchInput, MessageSearch, MessageSearchInput, StatusGet, StatusGetInput,
    StatusGetOutput,
};
use ows_client::Api;
use ows_ui::{
    Answer, CallError, Calls, Entry, Loaded, News, Page, Paints, Route, Sides, When, Words,
    Workspace,
    apart::{Kind, Pressed, open_apart},
    collect::ask_collects,
    count::{Count, count},
    lists::Lists,
    page,
    pane::{Pane, Room},
    parts::{column, row, symbol, toast, toast_note},
    workspace::{Opened, REREAD_DELAY},
};
use pages::{FirstPages, Key, Pages};
use reading::{Reading, cited::Cited};
use std::{
    collections::{BTreeSet, HashMap, HashSet},
    ops::Range,
    time::{Duration, Instant},
};

pub fn entry() -> Entry {
    ows_ui::texts::add(
        include_str!("../texts/en.json"),
        include_str!("../texts/zh-CN.json"),
    );
    ows_ui::desk::offer(&[ows_ui::desk::Widget {
        id: "mail.inbox",
        app: "mail",
        icon: "mail",
        color: 0xd93025ff,
        label: "mail.widget.inbox.label",
        about: "mail.widget.inbox.description",
        view: ows_ui::tile!(desk::Inbox),
    }]);
    ows_ui::offer::prepare("mail", cache::inbox);
    count(Count {
        app: "mail",
        ask: unread,
        changes: &["mail."],
    });
    Entry {
        id: "mail",
        name: "mail.name",
        module: "mail",
        routes: &["mail"],
        pinned: true,
        page: page!(Mail),
    }
}

/// How many unread messages wait in the inbox of a mailbox.
fn unread_in(answer: &FolderListOutput) -> i64 {
    let inbox = answer.folders.iter().find(|one| one.folder == "inbox");
    inbox.map_or(0, |inbox| inbox.unread)
}
/// The same for everything the person reads. A mailbox that does not answer has none.
fn unread(api: &Api) -> Answer<usize> {
    let all = api.call::<MailboxList>(&MailboxListInput {})?.mailboxes;
    let open = all.into_iter().filter(|one| can_read(one) && !waits(one));
    let each = open.map(|one| {
        let mailbox = one.address;
        let folders = api.call::<FolderList>(&FolderListInput { mailbox });
        folders.map_or(0, |folders| unread_in(&folders) as usize)
    });
    Ok(each.sum())
}

/// Under which name the client remembers the mailbox that was open last.
const LAST: &str = "mail/mailbox";

/// What the list shows of a mailbox.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum View {
    Inbox,
    Sent,
    Drafts,
    All,
    Spam,
    Trash,
    Search(String),
    Label(String),
}
impl View {
    const FOLDERS: [(Self, &'static str, &'static str); 6] = [
        (Self::Inbox, "inbox", "mail"),
        (Self::Sent, "sent", "send"),
        (Self::Drafts, "drafts", "description"),
        (Self::All, "all", "mail"),
        (Self::Spam, "spam", "warning"),
        (Self::Trash, "trash", "delete"),
    ];
    /// The folder's name in addresses and calls. A search and a label have none.
    fn folder(&self) -> Option<&'static str> {
        let found = Self::FOLDERS.iter().find(|(view, ..)| view == self)?;
        Some(found.1)
    }
    fn of_folder(name: &str) -> Option<Self> {
        let found = Self::FOLDERS
            .iter()
            .find(|(_, folder, _)| *folder == name)?;
        Some(found.0.clone())
    }
}

pub struct Mail {
    /// One conversation in a window of its own, without the folders and the list around it: the mail it came from.
    from: Option<WeakEntity<Mail>>,
    /// What a press in the list has just opened, and what was open before.
    pressed: Option<Pressed<Key>>,
    status: Loaded<StatusGetOutput>,
    mailboxes: Loaded<Vec<Mailbox>>,
    /// The address of the mailbox that is open, or `ALL`.
    mailbox: String,
    view: View,
    folders: Vec<Folder>,
    labels: Vec<Label>,
    /// How many unread messages wait in the inbox of each mailbox.
    unread: HashMap<String, i64>,
    pages: Pages,
    first_pages: FirstPages,
    /// Why the list could not be read.
    problem: Option<CallError>,
    chosen: BTreeSet<Key>,
    /// The row the keys act on.
    cursor: Option<usize>,
    search: Entity<InputState>,
    options: Option<Entity<search::Options>>,
    reading: Option<Entity<Reading>>,
    recent_pictures: reading::letter::Recent,
    /// The folders, the list beside a conversation and the assistant's panel are each as wide as the person draws them.
    folders_at: Lists,
    list_at: Pane,
    panel_at: Pane,
    composer: Option<Entity<Composer>>,
    /// Where questions are answered, in a pane of Mail's own.
    panel: Option<(Entity<Panel>, Subscription)>,
    /// Whether the workspace's assistant can stand beside Mail. The same questions open in it then.
    within: bool,
    tool: Option<Entity<Panel>>,
    offered: Option<Offered>,
    sending: Option<outbox::Sending>,
    /// Drafts that are on their way out: until then they are still among the drafts, and not shown.
    held: HashSet<String>,
    /// Whether the person has a project that takes a paragraph of a mail.
    collects: bool,
    /// Where a link led before the mailboxes were known.
    asked: Option<Route>,
    /// The mailbox whose provider is asked at the moment.
    syncing: Option<String>,
    scroll: VirtualListScrollHandle,
    /// How high each row is, as the list was last drawn.
    heights: list::Heights,
    /// The messages all of whose files show in the list.
    unrolled: HashSet<Key>,
    focus: FocusHandle,
    /// The window it is in, for what is said there later.
    window: AnyWindowHandle,
    /// Raised whenever another list is asked for, so that an answer that comes late is left alone.
    turn: usize,
    accounts: Option<Subscription>,
    _subscriptions: Vec<Subscription>,
}

impl Mail {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut this = Self::make(None, window, cx);
        this.keep_watched(cx);
        this.ask_after_kept(cx);
        this
    }
    fn make(from: Option<WeakEntity<Mail>>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let hint = cx.text("mail.web.searchMail");
        let search = cx.new(|cx| InputState::new(window, cx).placeholder(hint));
        let subscriptions = vec![
            cx.subscribe_in(&search, window, |this, search, event, window, cx| {
                let text = search.read(cx).value().trim().to_owned();
                match event {
                    InputEvent::PressEnter { .. } => this.search_for(&text, window, cx),
                    // Emptied, the field gives the folder back.
                    InputEvent::Change if text.is_empty() => {
                        if matches!(this.view, View::Search(_)) {
                            this.show(this.mailbox.clone(), View::Inbox, window, cx);
                        }
                    }
                    _ => {}
                }
            }),
            // The questions are opened and closed in the assistant as well.
            cx.observe(&ows_ui::beside::now(window, cx), |_, _, cx| cx.notify()),
            // The first project may come later than Mail, and so may the line.
            cx.follow(&["projects."], Self::ask_collects),
            cx.subscribe(&Workspace::hub(cx), |this, _, news, cx| {
                if matches!(news, News::Reread | News::Online(false)) {
                    this.start_accounts(cx);
                }
                if matches!(news, News::Online(true)) {
                    this.ask_collects(cx);
                }
            }),
        ];
        let mut this = Self {
            from,
            pressed: None,
            status: Loaded::Waiting,
            mailboxes: Loaded::Waiting,
            mailbox: String::new(),
            view: View::Inbox,
            folders: vec![],
            labels: vec![],
            unread: HashMap::new(),
            pages: Pages::default(),
            first_pages: FirstPages::default(),
            problem: None,
            chosen: BTreeSet::new(),
            cursor: None,
            search,
            options: None,
            reading: None,
            recent_pictures: Default::default(),
            folders_at: Lists::kept("mail", 640., cx),
            list_at: Pane::kept("mail-list", Room::LIST, cx).at_left(),
            panel_at: Pane::kept("mail-assistant", list::PANEL, cx),
            composer: None,
            panel: None,
            within: false,
            tool: None,
            offered: None,
            sending: None,
            held: HashSet::new(),
            collects: false,
            asked: None,
            syncing: None,
            scroll: VirtualListScrollHandle::new(),
            heights: list::Heights::default(),
            unrolled: HashSet::new(),
            focus: cx.focus_handle(),
            window: window.window_handle(),
            turn: 0,
            accounts: None,
            _subscriptions: subscriptions,
        };
        // The initial subscription asks every open page to read again. Use that signal
        // for the first read, with a bounded fallback when a proxy stalls the connection.
        if Workspace::hub(cx).read(cx).connecting {
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(REREAD_DELAY).await;
                let _ = this.update(cx, Self::start_accounts);
            })
            .detach();
        } else {
            this.start_accounts(cx);
        }
        this.ask_collects(cx);
        compose::draw::keys(cx);
        this
    }

    /// Opens a conversation in a window of its own.
    pub(crate) fn take_out(&mut self, key: &Key, window: &mut Window, cx: &mut Context<Self>) {
        let from = cx.entity().downgrade();
        let page = |window: &mut Window, cx: &mut App| -> Box<dyn Opened> {
            Box::new(cx.new(|cx| Self::make(Some(from), window, cx)))
        };
        let place = Route::of(["mail", "message", &key.1]).with("mailbox", &key.0);
        open_apart(place, cx.text("mail.name"), Kind::LETTER, page, window, cx);
        if self
            .reading
            .as_ref()
            .is_some_and(|one| one.read(cx).is_of(key))
        {
            self.close_reading(window, cx);
        }
    }
    /// A message was pressed in the list. It opens beside it, and a second press takes it into its own window.
    pub(crate) fn press_message(&mut self, key: Key, window: &mut Window, cx: &mut Context<Self>) {
        self.pressed = Some(Pressed::now(key.clone()));
        self.open_message(key, window, cx);
    }
    fn press_again(&mut self, press: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let Some(key) = Pressed::again(&mut self.pressed, press) else {
            return;
        };
        cx.stop_propagation();
        // A draft is written on, and has no window of its own.
        if self.view == View::Drafts {
            return;
        }
        self.take_out(&key, window, cx);
    }

    fn start_accounts(&mut self, cx: &mut Context<Self>) {
        if self.accounts.is_some() {
            return;
        }
        self.accounts = Some(cx.follow(
            &["mail.account.", "mail.binding.", "mail.external."],
            Self::read,
        ));
        self.read(cx);
        // A restored list already owns its rows. Start its first delta once the live
        // subscription is listening, just as for a newly opened mailbox.
        if !self.mailbox.is_empty() {
            self.follow_mail(cx);
            self.refresh(cx);
        }
    }

    fn follow_mail(&mut self, cx: &mut Context<Self>) {
        self._subscriptions
            .push(cx.follow(&["mail."], |this, cx| this.refresh(cx)));
    }

    fn read(&mut self, cx: &mut Context<Self>) {
        cx.read::<StatusGet>("", StatusGetInput {}, |this, answer, cx| {
            this.status.take(answer);
            this.soon(Self::add_asked, cx);
        });
        self.read_mailboxes(cx);
    }
    fn read_mailboxes(&mut self, cx: &mut Context<Self>) {
        cx.read::<MailboxList>("", MailboxListInput {}, |this, answer, cx| {
            let previous = this.current().and_then(cache::scope).map(str::to_owned);
            match answer {
                Err(error) if !error.passes() => this.mailboxes = Loaded::Failed(error),
                answer => this.mailboxes.take(answer.map(|answer| answer.mailboxes)),
            }
            // A new connection can have the same address as the one that was removed.
            if previous.as_deref() != this.current().and_then(cache::scope) {
                this.turn += 1;
                this.first_pages = FirstPages::default();
                this.pages = Pages::default();
                this.reading = None;
                this.recent_pictures = Default::default();
                this.chosen.clear();
                this.folders.clear();
                this.labels.clear();
            }
            // The mailbox to open is chosen with the window, for what the link that waits may open in it.
            this.soon(Self::begin, cx);
        });
    }
    /// Does with the window what an answer allows, which comes without one.
    fn soon(&self, then: fn(&mut Self, &mut Window, &mut Context<Self>), cx: &mut Context<Self>) {
        let (window, this) = (self.window, cx.entity());
        cx.defer(move |cx| {
            let _ = window.update(cx, |_, window, cx| {
                this.update(cx, |this, cx| then(this, window, cx));
            });
        });
    }

    fn ask_collects(&mut self, cx: &mut Context<Self>) {
        if !self.collects {
            ask_collects(cx, |this, collects, cx| {
                this.collects = collects;
                cx.notify();
            });
        }
    }

    /// Opens a mailbox once they are known, or where the link leads that waited.
    fn begin(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.add_asked(window, cx);
        let last = Workspace::of(cx).store.choice::<String>(LAST);
        let Some(mailbox) = mailboxes::to_open(self.known(), &self.mailbox, last.as_deref()) else {
            return;
        };
        let asked = mailboxes::asked(self.known(), &mailbox);
        if mailbox != self.mailbox {
            self.show(mailbox, self.view.clone(), window, cx);
        } else if self.pages.parts.iter().map(|part| &part.mailbox).ne(&asked) {
            // One was added, or waits no longer to be connected again. What is read stays open.
            self.pages = Pages::of(asked);
            self.refresh(cx);
        }
        if let Some(route) = self.asked.take() {
            self.go(&route, window, cx);
        }
    }

    /// Shows how a mailbox is added where a link asked for it, once it is known what the organization offers.
    fn add_asked(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let asks = |route: &mut Route| route.get("setup").is_some();
        let (Some(status), Some(_)) = (self.status.ready(), self.mailboxes.ready()) else {
            return;
        };
        let offered = add::offered(status);
        if self.asked.take_if(asks).is_some() && offered {
            self.add_mailbox(None, window, cx);
        }
    }
    /// Asks which mailbox to add, or connects one again.
    pub(crate) fn add_mailbox(
        &self,
        again: Option<&Mailbox>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        add::open(self, again, cx.weak_entity(), window, cx);
    }
    /// Opens a mailbox that has just been added, once it is among those that are there.
    pub(crate) fn arrived(&mut self, address: &str, cx: &mut Context<Self>) {
        self.asked = Some(Route::of(["mail", address, "inbox"]));
        self.read_mailboxes(cx);
    }

    /// Every mailbox the person has, also what they cannot read at the moment.
    fn known(&self) -> &[Mailbox] {
        self.mailboxes.ready().map_or(&[], Vec::as_slice)
    }
    fn readable(&self) -> impl Iterator<Item = &Mailbox> {
        self.known().iter().filter(|mailbox| can_read(mailbox))
    }
    fn mailbox_of(&self, address: &str) -> Option<&Mailbox> {
        self.known()
            .iter()
            .find(|mailbox| mailbox.address == address)
    }
    /// The mailbox that is open, or none where all inboxes are.
    fn current(&self) -> Option<&Mailbox> {
        self.mailbox_of(&self.mailbox)
    }
    /// The mailbox a new message is written from.
    fn sender(&self) -> Option<&Mailbox> {
        if self.mailbox == ALL {
            return mailboxes::primary(self.known());
        }
        self.current().filter(|mailbox| can_send(mailbox))
    }

    pub(crate) fn show(
        &mut self,
        mailbox: String,
        view: View,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.uncover();
        // A live reconnect before the first list read is covered by that read. Subscribing
        // sooner would queue a second read after the live channel's debounce period.
        if self.mailbox.is_empty() && !mailbox.is_empty() && self.accounts.is_some() {
            self.follow_mail(cx);
        }
        let changed = self.mailbox != mailbox;
        let personal = !changed
            && self
                .current()
                .is_some_and(|one| one.kind == "personal" && can_read(one) && !waits(one));
        let same_folder =
            personal && self.view == view && view.folder().is_some() && self.problem.is_none();
        if changed {
            self.folders.clear();
            self.labels.clear();
            if self.from.is_none() {
                Workspace::of(cx).store.choose(LAST, &mailbox);
            }
        } else if same_folder
            && self.reading.is_none()
            && self.options.is_none()
            && self.search.read(cx).value().is_empty()
        {
            cx.notify();
            return;
        }
        if !same_folder {
            if !personal {
                self.first_pages = FirstPages::default();
            } else if self.problem.is_none()
                && let Some(folder) = self.view.folder()
            {
                self.first_pages
                    .keep(folder, std::mem::take(&mut self.pages));
            }
            self.pages = view
                .folder()
                .and_then(|folder| self.first_pages.open(folder, Instant::now()))
                .unwrap_or_else(|| Pages::of(mailboxes::asked(self.known(), &mailbox)));
            self.turn += 1;
        }
        self.mailbox = mailbox;
        let typed = match &view {
            View::Search(query) => query.clone(),
            _ => String::new(),
        };
        if self.search.read(cx).value() != typed.as_str() {
            self.search
                .update(cx, |search, cx| search.set_value(typed, window, cx));
        }
        self.view = view;
        self.problem = None;
        self.chosen.clear();
        self.cursor = None;
        self.unrolled.clear();
        self.options = None;
        self.reading = None;
        self.scroll.scroll_to_item(0, gpui::ScrollStrategy::Top);
        self.read_rows(0..0, cx);
        if changed {
            self.read_folders(cx);
        }
        cx.notify();
    }
    pub(crate) fn search_for(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        let mailbox = match self.current() {
            Some(mailbox) => mailbox.address.clone(),
            // A search is one mailbox's: the first stands for all of them.
            None => match self.readable().next() {
                Some(mailbox) => mailbox.address.clone(),
                None => return,
            },
        };
        let view = if text.is_empty() {
            View::Inbox
        } else {
            View::Search(text.to_owned())
        };
        self.show(mailbox, view, window, cx);
        self.focus.focus(window, cx);
    }

    /// Reads again what is counted on the left and shown in the list. What is there stays until the answer.
    pub(crate) fn refresh(&mut self, cx: &mut Context<Self>) {
        if self.mailbox.is_empty() {
            return;
        }
        self.first_pages = FirstPages::default();
        self.turn += 1;
        self.pages.age();
        self.read_rows(0..0, cx);
        self.read_folders(cx);
        if let Some(reading) = &self.reading {
            reading.clone().update(cx, |reading, cx| reading.read(cx));
        }
        cx.notify();
    }

    fn read_folders(&mut self, cx: &mut Context<Self>) {
        let mailboxes: Vec<_> = self
            .readable()
            .filter(|mailbox| !waits(mailbox))
            .map(|mailbox| mailbox.address.clone())
            .collect();
        for mailbox in mailboxes {
            let input = FolderListInput {
                mailbox: mailbox.clone(),
            };
            cx.read::<FolderList>(&mailbox.clone(), input, move |this, answer, _| {
                let Ok(answer) = answer else { return };
                this.unread.insert(mailbox.clone(), unread_in(&answer));
                if this.mailbox == mailbox {
                    this.folders = answer.folders;
                    this.labels = answer.labels;
                }
            });
        }
    }

    fn query(&self, mailbox: &str, cx: &Context<Self>) -> MessageSearchInput {
        let mut query = match &self.view {
            View::Search(text) => search::parse(text, &cx.clock().zone),
            View::Label(label) => MessageSearchInput {
                label: Some(label.clone()),
                ..Default::default()
            },
            view => MessageSearchInput {
                folder: view.folder().map(str::to_owned),
                ..Default::default()
            },
        };
        query.mailbox = mailbox.to_owned();
        query
    }

    /// Asks for the pages of the list that are in view and not here.
    fn read_rows(&mut self, seen: Range<usize>, cx: &mut Context<Self>) {
        for (part, page) in self.pages.wanted(seen) {
            let mailbox = self.pages.parts[part].mailbox.clone();
            let mut input = self.query(&mailbox, cx);
            input.limit = Some(pages::PAGE as i64);
            input.position = Some((page * pages::PAGE) as i64);
            let turn = self.turn;
            let folder = self.view.folder();
            if page == 0 {
                self.pages.turn = turn;
            }
            let scope = self.current().and_then(cache::scope).zip(folder);
            let then = move |this: &mut Self,
                             local: bool,
                             answer: Answer<ows_api::mail::MessageSearchOutput>,
                             cx: &mut Context<Self>| {
                if page == 0 && this.pages.turn != turn {
                    if let Some(folder) = folder {
                        this.first_pages.finish(folder, turn, answer.ok());
                    }
                    return;
                }
                if page != 0 && this.turn != turn {
                    return;
                }
                match answer {
                    Ok(answer) => {
                        if local && this.pages.has_page(part, page) {
                            return;
                        }
                        this.problem = None;
                        if !local {
                            this.tell_new(part, page, &answer, cx);
                        }
                        this.pages.take(part, page, answer);
                    }
                    Err(error) => {
                        if error.passes() && this.pages.has_page(part, page) {
                            return;
                        }
                        if page == 0 && !error.passes() && this.current().is_some() {
                            this.first_pages = FirstPages::default();
                            this.pages = Pages::of(mailboxes::asked(this.known(), &this.mailbox));
                        }
                        this.pages.missed(part, page);
                        this.problem = Some(error);
                    }
                }
            };
            if let Some((scope, folder)) = scope {
                let name = cache::page_name(scope, folder, page);
                cx.read_delta::<MessageSearch>(name, input, cache::keep_page, cache::page, then);
            } else {
                let name = format!("{mailbox} {:?} {page}", self.view);
                cx.read::<MessageSearch>(&name, input, move |this, answer, cx| {
                    then(this, false, answer, cx)
                });
            }
        }
    }

    /// Says that mail arrived while the inbox was looked at. Whoever writes is not interrupted: the words would stand over
    /// the composer's buttons, and the list has the mail already.
    fn tell_new(
        &self,
        part: usize,
        page: usize,
        answer: &ows_api::mail::MessageSearchOutput,
        cx: &mut Context<Self>,
    ) {
        let known = &self.pages.parts[part];
        let first = known.known.then(|| self.pages.get(0)).flatten();
        let newest = answer.messages.first().filter(|newest| newest.unread);
        let (Some((_, first)), Some(newest)) = (first, newest) else {
            return;
        };
        let looks = self.view == View::Inbox && page == 0 && self.composer.is_none();
        if looks && newest.received_at > first.received_at {
            let text = cx.text("mail.web.newMail");
            cx.defer(move |cx| {
                if let Some(window) = cx.active_window() {
                    let _ = window.update(cx, |_, window, cx| toast(text, window, cx));
                }
            });
        }
    }

    /// The mail server tells of new mail as long as somebody watches the mailbox, and a watch ends by itself.
    fn keep_watched(&self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            loop {
                let watched = this.update(cx, |this, cx| {
                    let mailboxes: Vec<_> = this
                        .pages
                        .parts
                        .iter()
                        .map(|part| part.mailbox.clone())
                        .collect();
                    for mailbox in &mailboxes {
                        let input = MailboxWatchInput {
                            mailbox: mailbox.clone(),
                        };
                        cx.call::<MailboxWatch>(input, |_, _, _| {});
                    }
                    !mailboxes.is_empty()
                });
                let Ok(watched) = watched else { return };
                let wait = if watched { 240 } else { 2 };
                cx.background_executor()
                    .timer(Duration::from_secs(wait))
                    .await;
            }
        })
        .detach();
    }

    /// Opens a conversation beside the list, or a draft to write on.
    /// What a person goes to is seen, also where the assistant's panel stood in its place.
    fn uncover(&mut self) {
        if self.panel_at.is_alone() {
            self.panel = None;
        }
    }
    pub(crate) fn open_message(&mut self, key: Key, window: &mut Window, cx: &mut Context<Self>) {
        self.open_cited(key, None, window, cx);
    }
    /// Opens a message, at one of its paragraphs where a link named it.
    fn open_cited(
        &mut self,
        key: Key,
        cited: Option<Cited>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.uncover();
        self.cursor = self.pages.place(&key).or(self.cursor);
        if self.view == View::Drafts {
            return self.compose(Start::Draft(key.1), Some(key.0), window, cx);
        }
        let (this, status) = (cx.entity().downgrade(), self.status.ready().cloned());
        let scope = self
            .mailbox_of(&key.0)
            .and_then(cache::scope)
            .map(str::to_owned);
        let recent = scope.map(|scope| self.recent_pictures.for_scope(scope));
        let reading = cx.new(|cx| Reading::new(this, key, recent, cited, status, window, cx));
        cx.observe(&reading, |this, _, cx| this.heed(cx)).detach();
        self.reading = Some(reading);
        cx.notify();
    }
    pub(crate) fn close_reading(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.reading = None;
        if self.from.is_some() && self.composer.is_none() {
            // Its window showed nothing else.
            return cx.on_next_frame(window, |_, window, _| window.remove_window());
        }
        self.focus.focus(window, cx);
        cx.notify();
    }

    pub(crate) fn compose(
        &mut self,
        start: Start,
        mailbox: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let mailbox = mailbox.or_else(|| Some(self.sender()?.address.clone()));
        let Some(mailbox) = mailbox else { return };
        if self
            .composer
            .as_ref()
            .is_some_and(|before| before.read(cx).copying())
        {
            return toast_note(cx.text("mail.compose.attaching"), window, cx);
        }
        let (this, before) = (cx.entity(), self.composer.take());
        // A composer asks the mail about its mailbox: that waits until it is done here.
        window.defer(cx, move |window, cx| {
            // What was being written is among the drafts, and the new message takes its place.
            if let Some(before) = before {
                before.update(cx, |before, cx| before.leave(cx));
            }
            let mail = this.downgrade();
            let composer = cx.new(|cx| Composer::new(mail, mailbox, start, window, cx));
            this.update(cx, |this, cx| {
                cx.observe(&composer, |this, _, cx| this.heed(cx)).detach();
                this.composer = Some(composer);
                cx.notify();
            });
        });
    }
}

impl Page for Mail {
    fn shown(&mut self, shown: bool, window: &mut Window, cx: &mut Context<Self>) {
        if shown && self.composer.is_none() {
            self.focus.focus(window, cx);
        }
    }
    fn go(&mut self, route: &Route, window: &mut Window, cx: &mut Context<Self>) {
        if route.get("setup").is_some() {
            self.asked = Some(route.clone());
            return self.add_asked(window, cx);
        }
        if self.mailbox.is_empty() {
            self.asked = Some(route.clone());
            return;
        }
        if let Some(address) = route.get("composeTo") {
            return self.compose(Start::To(told::split(address)), None, window, cx);
        }
        // What was shared from somewhere else in the workspace, prepared for one of the mailboxes.
        if let Some(key) = route.get("shared") {
            let address = route.part(1).unwrap_or_default().to_owned();
            let letter = ows_ui::share::take_letter(key, &address, cx);
            if self.mailbox_of(&address).is_some() && self.mailbox != address {
                self.show(address.clone(), View::Inbox, window, cx);
            }
            if let Some(letter) = letter {
                self.compose(Start::Shared(letter), Some(address), window, cx);
            }
            return;
        }
        if route.get("compose").is_some() {
            return self.compose(Start::New, None, window, cx);
        }
        if let Some(said) = route.get("connect").or(route.get("import")) {
            let known = ["denied", "unknown", "expired", "failed"];
            if let Some(reason) = known.iter().find(|reason| **reason == said) {
                toast_note(cx.text(&format!("mail.web.connect.{reason}")), window, cx);
            }
            return self.read(cx);
        }
        let Some(first) = route.part(1) else {
            return;
        };
        // From a notification, a search or an assistant: a message, and perhaps in which mailbox it is.
        if first == "message" || first == "m" {
            let Some(id) = route.part(2) else { return };
            let named = route
                .get("mailbox")
                .filter(|mailbox| self.mailbox_of(mailbox).is_some());
            let mailbox = named.map(str::to_owned).or_else(|| {
                let first = self
                    .readable()
                    .next()
                    .map(|mailbox| mailbox.address.clone());
                Some(self.mailbox.clone())
                    .filter(|open| open != ALL)
                    .or(first)
            });
            if let Some(mailbox) = mailbox {
                self.show(mailbox.clone(), View::Inbox, window, cx);
                let cited = Cited::of(route);
                // A paragraph of a mailbox that is not the reader's is not looked for in another: the workspace says
                // that it cannot be read.
                let foreign = route.get("mailbox").filter(|_| cited.is_some());
                let mailbox = foreign.map_or(mailbox, str::to_owned);
                self.open_cited((mailbox, id.to_owned()), cited, window, cx);
                if let Some(reading) = &self.reading {
                    reading.update(cx, |reading, _| reading.seek());
                }
            }
            return;
        }
        // A search that names no mailbox, `#/mail//search/<words>`, looks in the one that is open.
        let searched = match (first, route.part(2)) {
            ("search", words) => Some(words),
            ("", Some("search")) => Some(route.part(3)),
            _ => None,
        };
        if let Some(words) = searched {
            let words = View::Search(words.unwrap_or_default().to_owned());
            return self.show(self.mailbox.clone(), words, window, cx);
        }
        let mailbox = first.to_owned();
        if mailbox != ALL && self.mailbox_of(&mailbox).is_none() {
            return;
        }
        let value = || route.part(3).unwrap_or_default().to_owned();
        let (view, message) = match route.part(2) {
            Some("search") => (View::Search(value()), route.part(4)),
            Some("label") => (View::Label(value()), route.part(4)),
            folder => {
                let view = folder.and_then(View::of_folder).unwrap_or(View::Inbox);
                (view, route.part(3))
            }
        };
        self.show(mailbox.clone(), view, window, cx);
        if let Some(message) = message.filter(|_| mailbox != ALL) {
            let cited = Cited::of(route);
            self.open_cited((mailbox, message.to_owned()), cited, window, cx);
        }
    }

    fn waiting(&self, _: &App) -> Option<usize> {
        let unread = self.unread.values().map(|unread| *unread as usize);
        (!self.unread.is_empty()).then(|| unread.sum())
    }

    fn title(&self, cx: &App) -> Option<SharedString> {
        let subject = &self.reading.as_ref()?.read(cx).thread()?.subject;
        Some(list::subject(subject, cx))
    }

    fn bar(&mut self, _: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let reading = self.reading.clone().filter(|_| self.from.is_some())?;
        Some(reading.update(cx, |reading, cx| reading.window_head(self, cx)))
    }

    fn leave(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<Task<bool>> {
        let (composer, from) = (self.composer.clone(), self.from.clone());
        if composer.is_none() && from.is_none() {
            return None;
        }
        Some(cx.spawn_in(window, async move |_, cx| {
            if let Some(composer) = composer {
                // It asks this app for its mailbox, which has to be free for that.
                let leaves = cx.update(|window, cx| Composer::put_away(composer, window, cx));
                if let Ok(leaves) = leaves
                    && !leaves.await
                {
                    return false;
                }
            }
            // How a mail went that was sent here is told where the others are.
            if let Some(from) = from {
                let _ = from.update(cx, |mail, cx| mail.ask_after_kept(cx));
            }
            true
        }))
    }
}

impl Render for Mail {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.tell_assistant(window, cx);
        let panel = self.panel.as_ref().map(|panel| panel.0.clone());
        let panel = panel.map(IntoElement::into_any_element);
        let main = self.draw_main(cx);
        // In a small window the panel stands in the mail's place until it is closed.
        let main = self
            .panel_at
            .draw(|this: &mut Self| &mut this.panel_at, main, panel, cx);
        let composer = self.composer.clone();
        let content = column()
            .relative()
            .size_full()
            .child(main)
            .children(self.draw_sending(cx))
            .children(composer.map(|composer| {
                div()
                    .absolute()
                    .size_full()
                    .top_0()
                    .at_start()
                    .child(composer)
            }));
        let all = if self.from.is_some() {
            row().relative().size_full().child(content)
        } else {
            let side = |cx: &mut Context<Self>| self.draw_side(cx);
            self.folders_at
                .draw(|this| &mut this.folders_at, side, content, cx)
        };
        all.track_focus(&self.focus)
            .capture_any_mouse_down(cx.listener(Self::press_again))
            .on_key_down(cx.listener(Self::shortcut))
    }
}

/// A dialog that shows something, with its title in the size and at the distance that those have which ask.
pub(crate) fn framed(dialog: Dialog, title: impl Into<SharedString>, width: f32) -> Dialog {
    let title = div()
        .pe(px(4.))
        .truncate()
        .child(ows_ui::cut::cut(title.into()));
    ows_ui::parts::framed(dialog, title, width)
}

/// What opens more of a form under it, the page's `details`: a triangle that turns, and its words.
pub(crate) fn fold(
    id: &'static str,
    words: impl Into<SharedString>,
    open: bool,
    cx: &App,
) -> Stateful<Div> {
    let turned = if open { 0.25 } else { 0. };
    let triangle = symbol("play_arrow-fill")
        .size(px(12.))
        .flex_none()
        .transform(gpui::Transformation::rotate(gpui::percentage(turned)));
    let words = words.into();
    row()
        .id(id)
        .relative()
        .role(gpui::Role::Button)
        .aria_label(words.clone())
        .aria_expanded(open)
        .tab_index(0)
        .gap(px(4.))
        .text_size(px(12.))
        .line_height(px(16.))
        .text_color(cx.paint().on_surface_variant)
        .cursor_pointer()
        .child(triangle)
        .child(div().min_w_0().says(words))
}
