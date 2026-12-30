//! A search through everything of the workspace the person can read, over all apps at once: files by their names, and
//! what stands in files, messages, mails, meetings and to-dos, each with the way to its place. A model can answer from
//! what was found. The page's `UnifiedSearch` in `platform/client-core/src/knowledge.tsx`.

pub mod files;
mod filters;
mod found;
mod rules;

use crate::model;
use files::{File, Files};
use filters::Days;
use gpui::{
    App, AppContext, BoxShadow, Context, Entity, FocusHandle, Focusable, IntoElement, KeyDownEvent,
    Render, SharedString, Styled, Subscription, Window, div, prelude::*, px,
};
use gpui_component::{
    button::ButtonVariants,
    input::{InputEvent, InputState},
    scroll::ScrollableElement,
};
use jiff::civil::Date;
use ows_api::{
    Capability,
    copilot::{AgentGet, AgentGetInput},
    knowledge::{Answer as Ask, SourceList, SourceListInput},
};
use ows_client::CallError;
use ows_ui::{
    Answer, Calls, Named, Page, Paints, Route, Sides, When, Words,
    cited::Answered,
    loading::Bar,
    open,
    parts::{bare_input, button, column, heading, main_head, measured, row, symbol},
    passage::{FILE, Passage},
    pick::{Chosen, People},
    pieces::page,
    report::SUBMIT,
};
use rules::{Change, DATES, FULL, Filters, PAGE};
use serde_json::{Value, json};
use std::{collections::HashSet, mem, time::Duration};

/// While one types, a search waits this long for the next letter, as on the page.
const PAUSE: Duration = Duration::from_millis(250);
/// How many files are named at first, and how many more each time.
const NAMES: (usize, usize) = (5, 12);
/// How wide what is searched and found is at most.
const WIDE: f32 = 976.;
/// What has less room than this stands closer together, and what has less than that goes without some of it: the page's
/// `@container search`.
const CLOSE: f32 = 760.;
const TIGHT: f32 = 560.;

struct Results {
    /// What was asked, which an answer and the next page ask again, and with which filters.
    request: Value,
    filters: Filters,
    /// The files whose names the words fit, and nothing where there were none.
    named: Option<HashSet<String>>,
    page: model::Page,
    /// What is shown of the two.
    names: Vec<File>,
    passages: Vec<Passage>,
}

#[derive(Clone, Copy, PartialEq)]
enum Busy {
    Searching,
    Answering,
}
/// What is asked again after it failed.
#[derive(Clone, Copy, PartialEq)]
enum Again {
    Search,
    More,
    Answer,
}

pub struct Search {
    field: Entity<InputState>,
    /// What was typed when something was last looked for.
    line: String,
    filters: Filters,
    days: Option<Days>,
    person: Entity<People>,
    /// Stands for the person where a filter leaves no room for one.
    nobody: Entity<InputState>,
    /// Every type that can be searched, with the module it belongs to.
    sources: Vec<(String, String)>,
    files: Option<Files>,
    /// Whether all filters are shown, and the button that shows them.
    advanced: bool,
    toggle: FocusHandle,
    results: Option<Results>,
    /// Whether the results are those of what is typed and chosen now. The older ones stay in sight until then.
    is_current: bool,
    busy: Option<Busy>,
    failure: Option<(CallError, Again)>,
    names: usize,
    answer: Option<Answered>,
    can_answer: bool,
    /// The name of the person's agent, which gives the answer.
    agent: Option<SharedString>,
    /// Whether a problem with what is found can be told.
    reports: bool,
    /// Raised by every search: what an older one answers is dropped.
    turn: usize,
    /// The lines that were found, for the arrow keys.
    lines: Vec<FocusHandle>,
    /// How much room there is.
    wide: f32,
    _subscriptions: Vec<Subscription>,
}

impl Search {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let hint = cx.text("knowledge.search.query");
        let field = cx.new(|cx| InputState::new(window, cx).placeholder(hint));
        let who = cx.text("knowledge.search.ownerPlaceholder");
        let nobody = cx.new(|cx| InputState::new(window, cx).placeholder(who.clone()));
        let person = cx.new(|cx| {
            People::new(who, window, cx)
                .finds(&["person"], &["directory"])
                .addresses()
                .one()
        });
        let _subscriptions = vec![
            cx.subscribe_in(&field, window, |this, _, event, window, cx| match event {
                InputEvent::Change => this.typed(cx),
                InputEvent::PressEnter { .. } => this.enter(window, cx),
                _ => {}
            }),
            cx.subscribe_in(&person, window, |this, person, _: &Chosen, window, cx| {
                let one = person.read(cx).ids().pop();
                this.change([Change::Person(one.unwrap_or_default())], window, cx);
            }),
            // The name of somebody an address brought follows a moment later.
            cx.observe(&person, |_, _, cx| cx.notify()),
            cx.follow(&["files.", "drive.", "authorization."], Self::read_files),
        ];
        cx.read::<SourceList>("", SourceListInput {}, |this: &mut Self, answer, cx| {
            if let Ok(all) = answer {
                let pair = |one: ows_api::knowledge::source_list::Source| (one.r#type, one.module);
                let sources = all.sources.into_iter().map(pair).collect();
                this.learn(|this| this.sources = sources, cx);
            }
        });
        cx.usable(Ask::ID, |this, usable, cx| {
            this.can_answer = usable;
            cx.notify();
        });
        cx.read::<AgentGet>("search", AgentGetInput::default(), |this, answer, cx| {
            let there = answer.ok().filter(|agent| agent.state == "active");
            this.agent = there.map(|agent| agent.name.into());
            cx.notify();
        });
        cx.usable(SUBMIT, |this, usable, cx| {
            this.reports = usable;
            cx.notify();
        });
        let mut this = Self {
            field,
            line: String::new(),
            filters: Filters::default(),
            days: None,
            person,
            nobody,
            sources: vec![],
            files: None,
            advanced: false,
            toggle: cx.focus_handle().tab_stop(true),
            results: None,
            is_current: false,
            busy: None,
            failure: None,
            names: NAMES.0,
            answer: None,
            can_answer: false,
            agent: None,
            reports: false,
            turn: 0,
            lines: vec![],
            wide: WIDE,
            _subscriptions,
        };
        this.read_files(cx);
        this
    }

    /// The names of the files, and what is known of each without opening it.
    fn read_files(&mut self, cx: &mut Context<Self>) {
        cx.work(
            move |api| api.get::<Vec<File>>("/workspace-api/files").map(Files::new),
            |this, answer: Answer<Files>, cx| {
                // Without them what is found inside is shown all the same.
                if let Ok(files) = answer {
                    this.learn(|this| this.files = Some(files), cx);
                }
            },
        );
    }
    /// Takes what says how to show what was found. Drive can be looked through as soon as its files are known.
    fn learn(&mut self, takes: impl FnOnce(&mut Self), cx: &mut Context<Self>) {
        let could = self.can_search();
        takes(self);
        if could {
            self.arrange();
        } else if self.can_search() {
            self.altered(cx);
        }
        cx.notify();
    }

    /// Whether files can be searched, and so what is asked of them alone.
    fn has_drive(&self) -> bool {
        self.files.is_some() && self.sources.iter().any(|(kind, _)| kind == FILE)
    }
    /// The same while no other app is searched.
    fn is_in_drive(&self) -> bool {
        self.has_drive() && (self.filters.source.is_empty() || self.filters.source == FILE)
    }
    fn is_browsing(&self) -> bool {
        self.line.is_empty() && self.has_drive() && self.filters.can_browse()
    }
    fn can_search(&self) -> bool {
        self.filters.are_days_in_order() && (!self.line.is_empty() || self.is_browsing())
    }

    /// Looks for the words of an address, and leaves what was found before where it has none. A filter counts where
    /// the address names it, and an empty name takes it out.
    fn show(&mut self, route: &Route, window: &mut Window, cx: &mut Context<Self>) {
        self.field.focus_handle(cx).focus(window, cx);
        let line = route.get("q").unwrap_or_default().trim().to_owned();
        if line.is_empty() {
            return;
        }
        let mut changes = vec![];
        if let Some(source) = route.get("type") {
            changes.push(Change::Source(source.to_owned()));
        }
        if let Some(date) = route.get("date") {
            let named = DATES.iter().find(|named| **named == date);
            let date = *named.unwrap_or(&DATES[0]);
            changes.push(Change::Date(date.to_owned()));
            if date == "custom" {
                let day = |name: &str| route.get(name).and_then(|day| day.parse::<Date>().ok());
                changes.push(Change::Days(day("from"), day("through")));
            }
        }
        if let Some(person) = route.get("person") {
            if !person.is_empty() && self.filters.asks_names_only() {
                changes.extend([Change::NamesOnly(false), Change::Kind(String::new())]);
            }
            changes.push(Change::Person(person.to_owned()));
        }
        if line != self.line {
            self.line.clone_from(&line);
            self.field
                .update(cx, |field, cx| field.set_value(line, window, cx));
            self.altered(cx);
        }
        self.change(changes, window, cx);
    }

    /// Searches at once, and puts what is searched into the address, so that the arrows of the bar lead back to it.
    fn enter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.typed(cx);
        self.field.focus_handle(cx).focus(window, cx);
        if self.can_search() {
            self.advanced = false;
            self.search(false, cx);
            if !self.line.is_empty() {
                let route = Route::of(["copilot", "search"]).with("q", self.line.as_str());
                open(route, window, cx);
            }
        }
    }

    fn typed(&mut self, cx: &mut Context<Self>) {
        let line = self.field.read(cx).value().trim().to_owned();
        if line != self.line {
            self.line = line;
            self.altered(cx);
        }
    }

    fn change(
        &mut self,
        changes: impl IntoIterator<Item = Change>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let next = changes
            .into_iter()
            .fold(self.filters.clone(), Filters::with);
        self.set(next, window, cx);
    }
    /// Takes other filters, and brings the fields that hold a part of them to the same.
    fn set(&mut self, filters: Filters, window: &mut Window, cx: &mut Context<Self>) {
        if filters == self.filters {
            return;
        }
        self.filters = filters;
        let person = self.person.read(cx).ids().pop().unwrap_or_default();
        if person != self.filters.person {
            let ids = Some(self.filters.person.clone()).filter(|id| !id.is_empty());
            self.person.update(cx, |field, cx| match ids {
                None => field.clear(window, cx),
                Some(id) => field.set_ids("person", vec![id], cx),
            });
        }
        self.keep_days(window, cx);
        self.altered(cx);
    }

    /// Something else is asked for now: it is searched a moment later, when nothing more follows.
    fn altered(&mut self, cx: &mut Context<Self>) {
        self.turn += 1;
        (self.is_current, self.busy, self.failure, self.answer) = (false, None, None, None);
        cx.notify();
        if !self.can_search() {
            self.results = None;
            return;
        }
        let turn = self.turn;
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(PAUSE).await;
            let _ = this.update(cx, |this, cx| {
                if this.turn == turn {
                    this.search(false, cx);
                }
            });
        })
        .detach();
    }

    /// Asks for what is typed and chosen, or for `more` of what was asked.
    fn search(&mut self, more: bool, cx: &mut Context<Self>) {
        if !self.can_search() {
            return;
        }
        let before = self.results.as_ref().filter(|_| more);
        let clock = cx.clock();
        let request = before.map(|results| results.request.clone());
        let request = request.unwrap_or_else(|| {
            let today = clock.now().date();
            self.filters.request(&self.line, today, &clock.zone)
        });
        let cursor = before.and_then(|results| results.page.next_cursor.clone());
        let has_words = !self.line.is_empty();
        let inside = has_words && !self.filters.asks_names_only();
        let has_drive = self.sources.is_empty() || self.has_drive();
        let by_name = !more && has_words && has_drive && self.filters.finds_names();
        let limit = if self.filters.narrows_files() {
            FULL
        } else {
            PAGE
        };
        self.turn += 1;
        let (turn, filters) = (self.turn, self.filters.clone());
        (self.busy, self.failure, self.answer) = (Some(Busy::Searching), None, None);
        cx.work(
            move |api| {
                let mut page = model::Page::default();
                if inside {
                    let mut asked = request.clone();
                    asked["limit"] = json!(limit);
                    if let Some(cursor) = cursor {
                        asked["cursor"] = json!(cursor);
                    }
                    page = model::search(&api, &asked)?;
                }
                let words = request["query"].as_str().unwrap_or_default();
                let named = by_name.then(|| model::named(&api, words)).transpose()?;
                Ok::<_, CallError>((request, page, named))
            },
            move |this, answer, cx| {
                if this.turn != turn {
                    return;
                }
                this.busy = None;
                match answer {
                    Ok((request, page, named)) => this.take(more, request, filters, page, named),
                    Err(error) if more => this.failure = Some((error, Again::More)),
                    Err(error) => {
                        this.results = None;
                        this.failure = Some((error, Again::Search));
                    }
                }
                cx.notify();
            },
        );
        cx.notify();
    }
    fn take(
        &mut self,
        more: bool,
        request: Value,
        filters: Filters,
        page: model::Page,
        named: Option<HashSet<String>>,
    ) {
        match self.results.as_mut().filter(|_| more) {
            Some(results) => {
                let mut passages = mem::take(&mut results.page.passages);
                passages.extend(page.passages);
                results.page = model::Page { passages, ..page };
            }
            None => {
                self.names = NAMES.0;
                self.results = Some(Results {
                    request,
                    filters,
                    named,
                    page,
                    names: vec![],
                    passages: vec![],
                });
            }
        }
        self.is_current = true;
        self.arrange();
    }
    /// Sorts out what is shown of what was found.
    fn arrange(&mut self) {
        let (has_drive, none) = (self.has_drive(), Files::default());
        let files = self.files.as_ref().filter(|_| has_drive).unwrap_or(&none);
        if let Some(results) = &mut self.results {
            let filters = &results.filters;
            results.passages = rules::passages(&results.page.passages, filters, files);
            results.names = rules::names(
                results.named.as_ref(),
                &results.request,
                filters,
                &results.passages,
                files,
            );
        }
    }

    /// Lets a model answer the words that were searched, from the first sources alone.
    fn ask(&mut self, cx: &mut Context<Self>) {
        let Some(results) = self.results.as_ref().filter(|_| self.is_current) else {
            return;
        };
        let evidence = results.passages.iter().take(PAGE);
        let evidence: Vec<_> = evidence
            .map(|passage| json!({ "id": passage.id, "revision": passage.revision }))
            .collect();
        let mut request = results.request.clone();
        if let Some(request) = request.as_object_mut() {
            let question = request.remove("query").unwrap_or_default();
            request.insert("question".to_owned(), question);
            request.insert("evidence".to_owned(), Value::Array(evidence));
        }
        self.turn += 1;
        let turn = self.turn;
        (self.busy, self.failure, self.answer) = (Some(Busy::Answering), None, None);
        cx.work(
            move |api| model::answer(&api, &request),
            move |this, answer, cx| {
                if this.turn != turn {
                    return;
                }
                this.busy = None;
                match answer {
                    Ok(answer) => this.answer = Some(answer),
                    Err(error) => {
                        // A source changed since it was found, or is no longer the person's to read.
                        let outdated = matches!(&error, CallError::Refused(error)
                            if ["precondition_failed", "not_found", "forbidden"].contains(&error.code.as_str()));
                        let again = if outdated {
                            this.results = None;
                            Again::Search
                        } else {
                            Again::Answer
                        };
                        this.failure = Some((error, again));
                    }
                }
                cx.notify();
            },
        );
        cx.notify();
    }
    fn again(&mut self, cx: &mut Context<Self>) {
        match self.failure.as_ref().map(|(_, again)| *again) {
            Some(Again::Answer) => self.ask(cx),
            Some(again) => self.search(again == Again::More, cx),
            None => {}
        }
    }

    /// The arrows lead from the field into what was found, along it and back.
    fn step(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let keys = &event.keystroke;
        let down = keys.key == "down";
        if !(down || keys.key == "up") || keys.modifiers.modified() || !self.is_current {
            return;
        }
        let field = self.field.focus_handle(cx);
        let to = match self.lines.iter().position(|line| line.is_focused(window)) {
            Some(0) if !down => Some(&field),
            Some(at) if down => self.lines.get(at + 1),
            Some(at) => self.lines.get(at - 1),
            None if down && field.contains_focused(window, cx) => self.lines.first(),
            None => None,
        };
        if let Some(to) = to.cloned() {
            to.focus(window, cx);
            cx.stop_propagation();
            cx.notify();
        }
    }

    fn draw_field(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let paint = cx.paint();
        let focused = self.field.focus_handle(cx).contains_focused(window, cx);
        let ring = BoxShadow::new(px(0.), px(0.), paint.focus_ring.opacity(0.26));
        let words = bare_input(&self.field, cx)
            .appearance(false)
            .bordered(false)
            .cleanable(true);
        let words = Styled::h(words, px(32.)).py_0().px(px(4.));
        let run = button("run")
            .primary()
            .h(px(30.))
            .accessibility_label(cx.text("knowledge.search.run"))
            .child(
                div()
                    .text_size(px(16.))
                    .says(cx.text("knowledge.search.run")),
            )
            .on_click(cx.listener(|this, _, window, cx| this.enter(window, cx)));
        row()
            .h(px(50.))
            .ps(px(12.))
            .pe(px(6.))
            .gap(px(8.))
            .rounded(px(6.))
            .border_1()
            .bg(paint.surface)
            .map(|field| match focused {
                true => field
                    .border_color(paint.focus_ring)
                    .shadow(vec![ring.spread_radius(px(3.))]),
                false => field.border_color(paint.line()),
            })
            .child(symbol("search").size(px(20.)).flex_none())
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_w_0()
                    .child(words.text_size(px(16.)))
                    .named("find"),
            )
            .child(run.named("run"))
    }
}

impl Page for Search {
    fn go(&mut self, route: &Route, window: &mut Window, cx: &mut Context<Self>) {
        self.show(route, window, cx);
    }
    fn title(&self, cx: &App) -> Option<SharedString> {
        Some(cx.text("knowledge.search.title"))
    }
}

impl Render for Search {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let shown = self.results.as_ref().map_or(0, |results| {
            results.names.len().min(self.names) + results.passages.len()
        });
        self.lines
            .resize_with(shown, || cx.focus_handle().tab_stop(true));
        let room = measured(
            |this: &mut Self, size, cx| {
                let wide = f32::from(size.width);
                if (this.wide - wide).abs() > 0.5 {
                    this.wide = wide;
                    cx.notify();
                }
            },
            cx,
        );
        let content = column()
            .relative()
            .child(self.draw_field(window, cx))
            .child(self.draw_sources(cx))
            .child(self.draw_chips(cx))
            .children(self.advanced.then(|| self.draw_panel(cx)))
            .children((!self.advanced).then(|| self.draw_set(cx)).flatten())
            .children(self.draw_found(cx))
            .child(room);
        let waits = self.busy == Some(Busy::Searching);
        column()
            .size_full()
            .bg(cx.paint().surface)
            .on_key_down(cx.listener(Self::step))
            .child(main_head(cx).child(heading(cx.text("knowledge.search.title"))))
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .child(
                        // The room at both sides belongs to it.
                        column()
                            .size_full()
                            .overflow_y_scrollbar()
                            .child(page(WIDE + 32.).child(content)),
                    )
                    .children(waits.then(|| {
                        div()
                            .absolute()
                            .top_0()
                            .at_start()
                            .w_full()
                            .h(px(3.))
                            .child(Bar::default())
                            .named("waiting")
                    })),
            )
    }
}
