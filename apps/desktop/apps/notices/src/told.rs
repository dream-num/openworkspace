//! The list of what the person was told, as the page of the notices and the bell both show it: which of them, how many
//! of those that were not read, and what is done with one from its row. The page's is
//! `modules/notifications/client/data.ts`.

use crate::act;
use gpui::{App, Context, EventEmitter, SharedString, Subscription, Window};
use ows_api::notifications::{
    AttentionDismiss, AttentionDismissInput, AttentionList, AttentionListInput,
    AttentionListOutput, AttentionRestore, AttentionRestoreInput, NotificationRead,
    NotificationReadInput, attention_list::Item,
};
use ows_client::Api;
use ows_ui::{Answer, Calls, Loaded, Route, When, Words, Workspace, parts::toast_problem};

/// The longest page the workspace gives, and how many of those are looked through for one app's part before the person
/// is asked whether to go on.
const LONG: i64 = 100;
const PAGES: usize = 5;
/// How the list can be narrowed: the page's address, the icon and the text beside it.
pub const STATES: [(&str, &str, &str); 5] = [
    ("all", "notifications", "notices.all"),
    ("unread", "mark_chat_unread", "notices.unreadOnly"),
    ("todo", "fact_check", "notices.attention.filterTodo"),
    ("done", "check_circle", "notices.attention.filterDone"),
    ("dismissed", "close", "notices.attention.state.dismissed"),
];
const KINDS: [(&str, &str); 9] = [
    ("todos.task.due", "todosDue"),
    ("approvals.request.pending", "approvals"),
    ("copilot.pending_change", "pendingChanges"),
    ("copilot.proposal", "copilotProposals"),
    ("admin.incident", "incidents"),
    ("models.learning.proposal", "learningProposals"),
    ("notifications.request.pending", "requests"),
    ("notifications.mention", "mentions"),
    ("notifications.digest", "digest"),
];
/// The kinds to choose from, with all of them first.
pub fn kinds(cx: &App) -> Vec<(String, SharedString)> {
    let every = (String::new(), cx.text("notices.attention.allKinds"));
    let kinds = KINDS.iter().map(|(id, name)| {
        let name = cx.text(&format!("notices.attention.kind.{name}"));
        (id.to_string(), name)
    });
    std::iter::once(every).chain(kinds).collect()
}

/// Which of them: a state, a kind, and the one app whose part is shown, where the last two may be empty.
type Which = (&'static str, String, String);

pub struct Told {
    which: Which,
    /// Which the ones that are shown are, while the answer to another choice is on its way.
    shown: Which,
    /// How many come at a time.
    many: i64,
    /// Whether what is shown stays until what was chosen instead is there.
    holds: bool,
    pub unread: usize,
    pub list: Loaded<Vec<Item>>,
    next: Option<String>,
    /// Whether the next ones are on their way.
    pub more: bool,
    _heard: [Subscription; 2],
}
/// Said when the number of unread changes.
pub struct Counted;
impl EventEmitter<Counted> for Told {}

impl Told {
    pub fn new(many: i64, holds: bool, cx: &mut Context<Self>) -> Self {
        let all: Which = (STATES[0].0, String::new(), String::new());
        let mut this = Self {
            which: all.clone(),
            shown: all,
            many,
            holds,
            unread: 0,
            list: Loaded::Waiting,
            next: None,
            more: false,
            _heard: [
                cx.follow(&["notifications."], Self::read),
                cx.follow_modules(&["notifications"], Self::read_anew),
            ],
        };
        this.read(cx);
        this
    }

    pub fn state(&self) -> &'static str {
        self.which.0
    }
    pub fn kind(&self) -> &str {
        &self.which.1
    }
    pub fn app(&self) -> &str {
        &self.which.2
    }
    /// The state that the shown ones are in.
    pub fn shown(&self) -> &'static str {
        self.shown.0
    }
    /// Whether what is shown is not yet what was chosen.
    pub fn changes(&self) -> bool {
        self.shown != self.which
    }
    /// Whether there are more than those that are shown.
    pub fn goes_on(&self) -> bool {
        self.next.is_some()
    }

    /// Shows others. What the list does not know is as if nothing was said of it. Answers whether that changes anything.
    pub fn choose(&mut self, state: &str, kind: &str, app: &str, cx: &mut Context<Self>) -> bool {
        let state = STATES.iter().find(|(id, ..)| *id == state);
        let kind = KINDS.iter().find(|(id, _)| *id == kind);
        let which: Which = (
            state.map_or(STATES[0].0, |(id, ..)| id),
            kind.map_or("", |(id, _)| id).to_owned(),
            app.to_owned(),
        );
        if which == self.which {
            return false;
        }
        self.which = which;
        self.next = None;
        if !self.holds {
            self.list = Loaded::Waiting;
        }
        self.read(cx);
        cx.notify();
        true
    }
    pub fn route(state: &str, kind: &str, app: &str) -> Route {
        let mut route = Route::of(["notifications"]);
        if state != STATES[0].0 {
            route = route.with("status", state);
        }
        if !kind.is_empty() {
            route = route.with("kind", kind);
        }
        if !app.is_empty() {
            route = route.with("app", app);
        }
        route
    }

    fn input(&self, limit: i64, before: Option<String>) -> AttentionListInput {
        let (state, kind, _) = &self.which;
        AttentionListInput {
            status: Some((*state).into()),
            kind: (!kind.is_empty()).then(|| kind.clone()),
            limit: Some(limit),
            before,
            ..Default::default()
        }
    }
    pub fn read(&mut self, cx: &mut Context<Self>) {
        // As many as are shown, so that what was read further down stays in its place.
        let shown = match self.changes() {
            true => 0,
            false => self.list.ready().map_or(0, Vec::len) as i64,
        };
        self.read_first(shown.clamp(self.many, LONG), cx);
    }
    /// Begins at the first ones, as whoever opens the list does.
    pub fn read_anew(&mut self, cx: &mut Context<Self>) {
        self.read_first(self.many, cx);
    }
    fn read_first(&mut self, many: i64, cx: &mut Context<Self>) {
        if !Workspace::of(cx).has("notifications") {
            self.list = Loaded::Waiting;
            self.unread = 0;
            self.next = None;
            self.more = false;
            cx.emit(Counted);
            cx.notify();
            return;
        }
        let input = self.input(many, None);
        let which = self.which.clone();
        let name = format!("{} {} {}", self.many, which.0, which.1);
        let app = which.2.clone();
        let take =
            move |this: &mut Self, answer: Answer<AttentionListOutput>, cx: &mut Context<Self>| {
                // An answer that was asked for something else is not shown.
                if which != this.which || !Workspace::of(cx).has("notifications") {
                    return;
                }
                if let Ok(answer) = &answer {
                    this.next = answer.next.clone();
                    this.unread = answer.unread as usize;
                    cx.emit(Counted);
                }
                if this.changes() {
                    this.list = Loaded::Waiting;
                    this.shown = which.clone();
                }
                this.list.take(answer.map(|answer| answer.items));
            };
        if app.is_empty() {
            return cx.read::<AttentionList>(&name, input, take);
        }
        cx.work(move |api| of_app(&api, input, &app), take);
    }
    pub fn read_on(&mut self, window: &Window, cx: &mut Context<Self>) {
        let Some(before) = self.next.take() else {
            return;
        };
        self.more = true;
        let input = self.input(self.many, Some(before.clone()));
        let (which, app) = (self.which.clone(), self.which.2.clone());
        let read = move |api: Api| match app.as_str() {
            "" => api.call::<AttentionList>(&input),
            app => of_app(&api, input, app),
        };
        cx.work_in(window, read, move |this, answer, window, cx| {
            this.more = false;
            if which != this.which || !Workspace::of(cx).has("notifications") {
                return;
            }
            match answer {
                Ok(answer) => {
                    this.next = answer.next;
                    if let Some(list) = this.list.ready_mut() {
                        // Something new may have moved the ones that are shown on into these.
                        let mut new = answer.items;
                        new.retain(|item| list.iter().all(|shown| shown.id != item.id));
                        list.extend(new);
                    }
                }
                Err(error) => {
                    this.next = Some(before);
                    toast_problem(&error, window, cx);
                }
            }
        });
        cx.notify();
    }

    /// Marks some, or all, as read or as unread.
    pub fn mark(
        &mut self,
        ids: Option<Vec<String>>,
        read: bool,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        // Shown at once, and put right by the answer.
        let now = read.then(|| cx.clock().now().timestamp().as_millisecond() as f64);
        for item in self.list.ready_mut().into_iter().flatten() {
            if ids.as_ref().is_none_or(|ids| ids.contains(&item.id)) {
                item.read_at = now;
            }
        }
        let input = NotificationReadInput {
            all: ids.is_none().then_some(true),
            ids,
            read: Some(read),
        };
        cx.call_in::<NotificationRead>(window, input, |this, answer, window, cx| {
            if let Err(error) = answer {
                toast_problem(&error, window, cx);
            }
            this.read(cx);
        });
        cx.notify();
    }
    /// Takes an item out of the list before the workspace answers, which then says what stands there.
    fn take(&mut self, id: &str) {
        if let Some(list) = self.list.ready_mut() {
            list.retain(|item| item.id != id);
        }
    }
    pub fn dismiss(&mut self, id: String, window: &Window, cx: &mut Context<Self>) {
        self.take(&id);
        let input = AttentionDismissInput { id: id.clone() };
        cx.call_in::<AttentionDismiss>(window, input, move |this, answer, window, cx| {
            match answer {
                Ok(_) => act::dismissed(id, window, cx),
                Err(error) => toast_problem(&error, window, cx),
            }
            this.read(cx);
        });
        cx.notify();
    }
    pub fn restore(&mut self, id: String, window: &Window, cx: &mut Context<Self>) {
        self.take(&id);
        let input = AttentionRestoreInput { id };
        cx.call_in::<AttentionRestore>(window, input, |this, answer, window, cx| {
            if let Err(error) = answer {
                toast_problem(&error, window, cx);
            }
            this.read(cx);
        });
        cx.notify();
    }
}

/// One app's part of the list. The workspace filters by kind and not by app, so it is picked here, from longer pages.
fn of_app(api: &Api, mut input: AttentionListInput, app: &str) -> Answer<AttentionListOutput> {
    input.limit = Some(LONG);
    let mut page = api.call::<AttentionList>(&input)?;
    for _ in 1..PAGES {
        if page.next.is_none() || page.items.iter().any(|item| item.app == app) {
            break;
        }
        input.before = page.next;
        page = api.call::<AttentionList>(&input)?;
    }
    page.items.retain(|item| item.app == app);
    Ok(page)
}
