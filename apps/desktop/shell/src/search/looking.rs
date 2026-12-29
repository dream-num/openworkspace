//! Looks for what was typed: what is known here at once, and the workspace after a pause, each kind by itself.

use super::{
    Search,
    ask::{self, Asking, Found},
    filters::Filters,
    known::{self, Known},
    line::Line,
    rank,
    scope::Scope,
};
use gpui::{App, Context, ListOffset};
use ows_api::{
    copilot::{AgentGet, AgentGetInput},
    knowledge::{SourceList, SourceListInput},
};
use ows_client::CallError;
use ows_ui::{Calls, Loaded, When, Workspace};
use std::{
    sync::Arc,
    time::{Duration, Instant},
};

/// How long the person pauses before the workspace is asked, and how long the quicker answers wait for the others: then
/// they are shown together, instead of each one moving those that are there.
const PAUSE: Duration = Duration::from_millis(160);
const TOGETHER: Duration = Duration::from_millis(450);
/// How long what is known of the conversations and the files is not read again.
const FRESH: Duration = Duration::from_secs(20);
/// How many lines fill the list, and how often it is read on for them.
const ENOUGH: usize = 14;
const READS: usize = 5;
/// The names of what is kept of the workspace.
const ROOMS: &str = "search rooms";
const FILES: &str = "search files";

/// What was asked, and so what an answer is for: one that comes late is kept under its own words, and never shown for
/// others.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Asked {
    pub scope: Scope,
    pub words: String,
    pub filters: Filters,
    pub few: bool,
}

impl Search {
    /// Reads the conversations and the files again. What was known last is there at once.
    pub(super) fn know(&mut self, cx: &mut Context<Self>) {
        let workspace = Workspace::of(cx);
        let (store, account) = (workspace.store.clone(), workspace.account());
        let (me, language) = (workspace.me.user.id.clone(), workspace.clock.language);
        let has_chat = workspace.has("chat");
        let has_files = workspace.has("drive") || workspace.has("files");
        let (has_agent, has_contents) = (workspace.has("copilot"), workspace.has("knowledge"));
        Arc::make_mut(&mut self.known).modules = workspace.modules.clone();
        if self.known.rooms.is_empty() && self.known.files.is_empty() {
            let (store, account) = (store.clone(), account.clone());
            cx.work(
                move |_| Known {
                    rooms: store.answer(&account, ROOMS).unwrap_or_default(),
                    files: store.answer(&account, FILES).unwrap_or_default(),
                    ..Default::default()
                },
                |this, kept, cx| {
                    if this.known.rooms.is_empty() && !kept.rooms.is_empty() {
                        this.rooms = Loaded::Ready(());
                        this.learn(|known| known.rooms = kept.rooms, cx);
                    }
                    if this.known.files.is_empty() && !kept.files.is_empty() {
                        this.learn(|known| known.files = kept.files, cx);
                    }
                },
            );
        }
        // Whoever opens it again and again is not made to wait for the same.
        let is_fresh = self.read_at.is_some_and(|at| at.elapsed() < FRESH);
        if is_fresh {
            return;
        }
        self.read_at = Some(Instant::now());
        if has_chat {
            let (store, account) = (store.clone(), account.clone());
            cx.work(
                move |api| {
                    let rooms = known::rooms(&api, &me, language)?;
                    store.keep(&account, ROOMS, &rooms);
                    Ok(rooms)
                },
                |this, rooms, cx| match rooms {
                    Ok(rooms) => {
                        this.rooms = Loaded::Ready(());
                        this.learn(|known| known.rooms = rooms, cx);
                    }
                    Err(error) => {
                        this.rooms.take(Err(error));
                        this.known_changed(cx);
                    }
                },
            );
        }
        if has_files {
            cx.work(
                move |api| {
                    let files = known::files(&api)?;
                    store.keep(&account, FILES, &files);
                    Ok::<_, CallError>(files)
                },
                |this, files, cx| {
                    if let Ok(files) = files {
                        this.learn(|known| known.files = files, cx);
                    }
                },
            );
        }
        if has_agent {
            cx.read::<AgentGet>("search", AgentGetInput::default(), |this, answer, cx| {
                let there = answer.ok().filter(|agent| agent.state == "active");
                this.agent = there.map(|agent| agent.name.into());
                this.known_changed(cx);
            });
        }
        if has_contents {
            let input = SourceListInput::default();
            cx.read::<SourceList>("search", input, |this, answer, cx| {
                if let Ok(answer) = answer {
                    this.sources = answer.sources.into_iter().map(|one| one.r#type).collect();
                    cx.notify();
                }
            });
        }
    }
    pub(super) fn learn(&mut self, change: impl FnOnce(&mut Known), cx: &mut Context<Self>) {
        change(Arc::make_mut(&mut self.known));
        self.room
            .update(cx, |room, cx| room.know(self.known.clone(), cx));
        self.known_changed(cx);
    }
    /// More is known. It is shown unless the person is about to choose from what is there.
    pub(super) fn known_changed(&mut self, cx: &mut Context<Self>) {
        if !self.moved {
            self.arrange(cx);
        }
    }

    /// What the workspace is to be asked for `scope`, as things stand.
    pub(super) fn asked(&self, scope: Scope, cx: &App) -> Asked {
        let everywhere = self.scope == Scope::All;
        let listed = scope.is_listed();
        Asked {
            scope,
            words: if listed {
                String::new()
            } else {
                self.typed(cx)
            },
            filters: if everywhere {
                Filters::default()
            } else {
                self.filters()
            },
            few: everywhere && !listed,
        }
    }
    /// The kinds something is looked for in.
    pub(super) fn wanted(&self, cx: &App) -> Vec<Scope> {
        let typed = self.typed(cx);
        if self.scope != Scope::All {
            let answers = !typed.is_empty() || self.scope.answers(&self.filters());
            return answers.then_some(self.scope).into_iter().collect();
        }
        if typed.is_empty() {
            return vec![];
        }
        let there = Scope::there(cx).into_iter();
        there.filter(|scope| scope.is_in_all()).collect()
    }
    /// What was found of one kind. Nothing as long as there is no answer.
    pub(super) fn lines_of(&self, scope: Scope, cx: &App) -> Option<Result<Vec<Line>, CallError>> {
        let typed = self.typed(cx);
        if scope == Scope::Rooms {
            let lines = || self.known.rooms.iter().map(|room| room.line(cx.clock()));
            return match &self.rooms {
                Loaded::Waiting => None,
                Loaded::Failed(error) => Some(Err(error.clone())),
                Loaded::Ready(()) => Some(Ok(rank::sift(&lines().collect::<Vec<_>>(), &typed))),
            };
        }
        match self.answers.get(&self.asked(scope, cx))? {
            Loaded::Waiting => None,
            Loaded::Ready(found) if scope.is_listed() => Some(Ok(rank::sift(&found.lines, &typed))),
            Loaded::Ready(found) => Some(Ok(found.lines.clone())),
            // The names of the files are known here as well.
            Loaded::Failed(CallError::Offline)
                if scope == Scope::Files && !self.known.files.is_empty() =>
            {
                Some(Ok(self.files_known(&typed)))
            }
            Loaded::Failed(error) => Some(Err(error.clone())),
        }
    }
    pub(super) fn files_known(&self, typed: &str) -> Vec<Line> {
        let filters = self.filters();
        let files = self.known.files.values();
        let files = files.filter(|doc| filters.kind.is_empty() || doc.type_of() == filters.kind);
        let mut lines: Vec<_> = files.map(|doc| doc.line(&self.known)).collect();
        lines.sort_by(|a, b| a.title.cmp(&b.title));
        let mut lines = rank::sift(&lines, typed);
        lines.truncate(60);
        lines
    }
    pub(super) fn is_waiting(&self, cx: &App) -> bool {
        let mut wanted = self.wanted(cx).into_iter();
        wanted.any(|scope| self.lines_of(scope, cx).is_none())
    }

    /// Looks for what is typed now, in the scope and with the filters as they are.
    pub(super) fn look(&mut self, cx: &mut Context<Self>) {
        self.turn += 1;
        (self.moved, self.hurried) = (false, false);
        (self.enters, self.way) = (None, None);
        (self.more, self.stuck, self.pause) = (false, None, None);
        self.reads = 0;
        self.settled = !self.is_waiting(cx);
        self.arrange(cx);
        self.list.scroll_to(ListOffset::default());
        let missing: Vec<_> = self
            .wanted(cx)
            .into_iter()
            .filter(|scope| *scope != Scope::Rooms)
            .map(|scope| self.asked(scope, cx))
            .filter(|asked| !self.answers.contains_key(asked))
            .collect();
        if missing.is_empty() {
            return;
        }
        let turn = self.turn;
        let typed = !self.typed(cx).is_empty();
        self.pause = Some(cx.spawn(async move |this, cx| {
            // Another scope without words is looked at at once.
            if typed {
                cx.background_executor().timer(PAUSE).await;
            }
            let asks = this.update(cx, |this, cx| {
                let now = this.turn == turn;
                if now {
                    for asked in missing {
                        this.ask(asked, cx);
                    }
                }
                now
            });
            if !matches!(asks, Ok(true)) {
                return;
            }
            cx.background_executor().timer(TOGETHER).await;
            let _ = this.update(cx, |this, cx| {
                if this.turn == turn && !this.settled {
                    this.hurried = true;
                    this.arrived(None, cx);
                }
            });
        }));
    }

    pub(super) fn asking(&self, asked: &Asked, cx: &App) -> Asking {
        Asking {
            scope: asked.scope,
            words: asked.words.clone(),
            filters: asked.filters.clone(),
            known: self.known.clone(),
            clock: cx.clock().clone(),
            me: Workspace::of(cx).me.user.id.clone(),
            few: asked.few,
        }
    }
    pub(super) fn ask(&mut self, asked: Asked, cx: &mut Context<Self>) {
        let asking = self.asking(&asked, cx);
        self.answers.insert(asked.clone(), Loaded::Waiting);
        cx.work(
            move |api| ask::ask(&api, &asking, None),
            move |this, answer, cx| {
                let scope = asked.scope;
                let is_now = this.asked(scope, cx) == asked && this.wanted(cx).contains(&scope);
                if let Some(kept) = this.answers.get_mut(&asked) {
                    kept.take(answer);
                }
                if is_now {
                    this.arrived(Some(scope), cx);
                }
            },
        );
    }
    /// An answer is there. The first ones are shown together, and whatever comes after them at the end of the list.
    pub(super) fn arrived(&mut self, scope: Option<Scope>, cx: &mut Context<Self>) {
        if self.settled {
            if let Some(scope) = scope {
                self.add(scope, cx);
            }
            return;
        }
        let wanted = self.wanted(cx);
        let mut told = wanted.iter().filter_map(|scope| self.lines_of(*scope, cx));
        let some = told.any(|lines| lines.is_ok_and(|lines| !lines.is_empty()));
        if self.is_waiting(cx) && !(self.hurried && some) {
            return;
        }
        self.settled = true;
        if self.moved && self.scope == Scope::All {
            for scope in wanted {
                self.add(scope, cx);
            }
        } else {
            self.arrange(cx);
        }
        self.fill_up(cx);
        if let Some(window) = self.enters.take() {
            // Whoever pressed Enter waits for it.
            let line = self.line().filter(|line| !line.is_ask()).cloned();
            if let Some(line) = line {
                self.remember(cx);
                cx.defer(move |cx| {
                    let _ = window.update(cx, |_, window, cx| super::open_line(&line, window, cx));
                });
            }
        }
    }
    /// Reads on where the lines do not reach the end of the list: nobody can scroll there. What a filter leaves of each
    /// part may be next to nothing, so it is not tried for ever.
    fn fill_up(&mut self, cx: &mut Context<Self>) {
        if self.reads < READS && self.lines().count() < ENOUGH {
            self.reads += 1;
            self.further(cx);
        }
    }
    /// Reads on, once the end of the list comes into sight.
    pub(super) fn further(&mut self, cx: &mut Context<Self>) {
        if self.more || self.stuck.is_some() || !self.settled || self.scope == Scope::All {
            return;
        }
        let asked = self.asked(self.scope, cx);
        let found = self.answers.get(&asked).and_then(Loaded::ready);
        let Some(next) = found.and_then(|found| found.next.clone()) else {
            return;
        };
        self.more = true;
        let (asking, turn) = (self.asking(&asked, cx), self.turn);
        cx.work(
            move |api| ask::ask(&api, &asking, Some(next)),
            move |this, answer, cx| {
                let found = this.answers.get_mut(&asked).and_then(Loaded::ready_mut);
                let stuck = match (found, answer) {
                    (Some(found), Ok(more)) => {
                        ask::merge(&mut found.lines, more.lines);
                        found.next = more.next;
                        None
                    }
                    (_, answer) => answer.err(),
                };
                if this.turn == turn {
                    (this.more, this.stuck) = (false, stuck);
                    let moved = std::mem::replace(&mut this.moved, true);
                    this.arrange(cx);
                    this.moved = moved;
                    this.fill_up(cx);
                }
            },
        );
        self.lay(cx);
    }

    pub(super) fn has_failed(&self) -> bool {
        let mut answers = self.answers.values();
        let failed = answers.any(|answer| matches!(answer, Loaded::Failed(_)));
        failed || self.stuck.is_some() || matches!(self.rooms, Loaded::Failed(_))
    }
    /// Whether nothing answers where one looks. What this computer knows is there all the same.
    pub(super) fn is_offline(&self, cx: &App) -> bool {
        let is_off = |answer: &Loaded<Found>| matches!(answer, Loaded::Failed(CallError::Offline));
        let wanted = self.wanted(cx).into_iter();
        let mut answers = wanted.filter_map(|scope| self.answers.get(&self.asked(scope, cx)));
        answers.any(is_off)
    }
    /// Asks again for what could not be read.
    pub(super) fn again(&mut self, cx: &mut Context<Self>) {
        self.stuck = None;
        let failed = |answer: &Loaded<Found>| matches!(answer, Loaded::Failed(_));
        self.answers.retain(|_, answer| !failed(answer));
        if matches!(self.rooms, Loaded::Failed(_)) {
            self.rooms = Loaded::Waiting;
            self.read_at = None;
            self.know(cx);
        }
        self.look(cx);
    }
    /// The same for one kind, while the others stay as they are.
    pub(super) fn retry(&mut self, scope: Scope, cx: &mut Context<Self>) {
        if self.stuck.take().is_some() {
            return self.further(cx);
        }
        if scope == Scope::Rooms {
            self.rooms = Loaded::Waiting;
            self.read_at = None;
            self.know(cx);
        } else {
            let asked = self.asked(scope, cx);
            self.ask(asked, cx);
        }
        self.lay(cx);
    }
}
