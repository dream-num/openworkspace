//! The list of requests: what waits for the person, what they sent, decided or were copied on, and every record there
//! is. It narrows down, pages, decides one line or several at once, and leaves room for the request that is open.

mod draw;

use crate::{
    about::{About, Moved},
    decide,
    filter::{Filter, Narrowed},
    hold::{Held, Holds},
    model::{HubItem, HubList, Progress},
};
use gpui::{
    App, Context, Div, Entity, EventEmitter, FocusHandle, IntoElement, KeyDownEvent, Pixels,
    Render, ScrollHandle, Subscription, Window, div, prelude::*, px, relative,
};
use ows_api::approvals as api;
use ows_ui::{
    Calls, Loaded, Paints, Route, Words,
    money::money,
    open, open_link,
    palette::Paint,
    parts::{Ask, chip, column, measured, quiet, row, toast, toast_note, toast_problem},
};
use std::collections::BTreeMap;

/// How many requests a page has.
const PAGE: i64 = 100;
/// From how much room on the filters stand over the list all the time.
const ROOMY: f32 = 760.;

/// The person opens a request of a template.
pub struct Opened(pub String);

pub struct Inbox {
    about: Entity<About>,
    view: &'static str,
    /// Whether it stands inside Studio, where it holds what waits for the person now.
    inside: bool,
    /// Whether it lists the records of an administrator instead of what concerns the person.
    records: bool,
    filter: Entity<Filter>,
    /// Whether the filters are shown where there is no room for them all the time.
    narrowing: bool,
    /// Whether the list is summed up.
    summed: bool,
    items: Loaded<Vec<HubItem>>,
    more: bool,
    page: i64,
    /// What is chosen to be decided together, as it was read, while the person chooses.
    chosen: Option<Vec<HubItem>>,
    open: Option<String>,
    /// The approval of a file that was opened last: a file may have several, at one place.
    read: Option<String>,
    /// The approvals of files whose review the person opened, as they were then.
    reviewed: BTreeMap<String, HubItem>,
    held: Held,
    busy: bool,
    /// Whether there is room for the filters.
    roomy: bool,
    turn: usize,
    focus: FocusHandle,
    scroll: ScrollHandle,
    _heard: [Subscription; 4],
}
impl EventEmitter<Opened> for Inbox {}
/// Said when a new request is to be written.
pub struct Begin;
impl EventEmitter<Begin> for Inbox {}

/// The ground and the ink of a state.
pub fn state_colors(state: &str, paint: &Paint) -> (gpui::Hsla, gpui::Hsla) {
    match state {
        "pending" | "active" => (paint.primary_container, paint.on_primary_container),
        "returned" => (paint.warning_container, paint.on_warning_container),
        "approved" | "auto_passed" | "published" => {
            (paint.success_container, paint.on_success_container)
        }
        "declined" | "expired" => (paint.error_container, paint.on_error_container),
        _ => (paint.surface_tonal, paint.on_surface_variant),
    }
}
pub fn state_chip(state: &str, cx: &App) -> Div {
    let (ground, ink) = state_colors(state, &cx.paint());
    chip(cx.text(&format!("approvals.status.{state}")), ground, ink)
}

/// How far a request came, for those who may know no more than that.
pub fn stages(progress: &Progress, votes_shown: bool, cx: &App) -> Div {
    let paint = cx.paint();
    let stage = cx.text_with(
        "approvals.progress.stage",
        &[
            ("current", progress.current.into()),
            ("total", progress.total.into()),
        ],
    );
    let given = [
        ("approved", progress.approved.into()),
        ("required", progress.required.into()),
    ];
    let votes = cx.text_with("approvals.progress.votes", &given);
    let bar = div()
        .flex_1()
        .min_w(px(80.))
        .h(px(8.))
        .rounded_full()
        .bg(paint.surface_container_high)
        .child(
            div()
                .h_full()
                .w(relative(way(progress)))
                .rounded_full()
                .bg(paint.primary),
        );
    row()
        .flex_wrap()
        .gap(px(10.))
        .child(quiet(stage, cx))
        .child(bar)
        .children(votes_shown.then(|| quiet(votes, cx)))
}
/// How much of its way a request has behind it: its stages, and of the one it is in the votes it has.
fn way(progress: &Progress) -> f32 {
    let votes = progress.approved as f32 / progress.required.max(1) as f32;
    let done = (progress.current - 1) as f32 + votes;
    (done / progress.total.max(1) as f32).clamp(0., 1.)
}

impl Inbox {
    pub fn new(about: Entity<About>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let filter = cx.new(|cx| Filter::new(about.clone(), window, cx));
        Self::with(filter, false, about, cx)
    }
    /// What waits for the person, as a place of Studio.
    pub fn inside(about: Entity<About>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let filter = cx.new(|cx| Filter::pending(about.clone(), window, cx));
        Self::with(filter, true, about, cx)
    }
    fn with(
        filter: Entity<Filter>,
        inside: bool,
        about: Entity<About>,
        cx: &mut Context<Self>,
    ) -> Self {
        let heard = [
            cx.follow(
                &[
                    "approvals.",
                    "drive.approval",
                    "automation.decision",
                    "workspace.request",
                ],
                Self::heard,
            ),
            cx.observe_self(Self::catch_up),
            cx.subscribe(&filter, |this, _, _: &Narrowed, cx| {
                this.page = 0;
                this.renew(cx);
            }),
            cx.subscribe(&about, |this, _, _: &Moved, cx| this.read(cx)),
        ];
        let mut this = Self {
            about,
            view: "awaiting_me",
            inside,
            records: false,
            filter,
            narrowing: false,
            summed: false,
            items: Loaded::Waiting,
            more: false,
            page: 0,
            chosen: None,
            open: None,
            read: None,
            reviewed: BTreeMap::new(),
            held: Held::default(),
            busy: false,
            roomy: true,
            turn: 0,
            focus: cx.focus_handle(),
            scroll: ScrollHandle::new(),
            _heard: heard,
        };
        this.read(cx);
        this
    }

    pub fn show(
        &mut self,
        view: &'static str,
        records: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.view == view && self.records == records {
            return;
        }
        // The records are narrowed by themselves, and so are the lists of the person.
        let apart = self.records != records;
        self.keep(view, records, cx);
        if apart && self.filter.update(cx, |filter, cx| filter.count(cx)) > 0 {
            self.filter
                .update(cx, |filter, cx| filter.clear(window, cx));
        } else {
            self.renew(cx);
        }
    }
    fn keep(&mut self, view: &'static str, records: bool, cx: &mut Context<Self>) {
        (self.view, self.records, self.page) = (view, records, 0);
        self.filter
            .update(cx, |filter, cx| filter.of_records(records, cx));
    }
    /// Lists what a line of a report counted.
    pub fn show_counted(
        &mut self,
        filter: api::report_save::Filter,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.keep("all", true, cx);
        self.filter
            .update(cx, |this, cx| this.set(filter, window, cx));
    }
    /// Which list it is, and whether of the records.
    pub fn stands(&self) -> (&'static str, bool) {
        (self.view, self.records)
    }
    pub fn open(&self) -> Option<&str> {
        self.open.as_deref()
    }
    /// Which line an address is of: a request, or what a decision is asked for elsewhere, as a file.
    pub fn leads_to(&self, place: &Route) -> Option<String> {
        if place.part(0) == Some("approvals") {
            return place.part(1).map(str::to_owned);
        }
        let here = |item: &&HubItem| {
            if let Some(reading) = item.reading() {
                return reading.route().path == place.path;
            }
            item.link
                .trim_start_matches(['/', '#'])
                .split(['?', '/'])
                .take(2)
                .eq([place.part(0), place.part(1)].into_iter().flatten())
        };
        let those = self.items().iter();
        let mut those = those.filter(|item| item.kind != "template").filter(here);
        let first = those.next()?;
        let last = those.find(|item| Some(&item.id) == self.read.as_ref());
        let last = last.filter(|_| Some(&first.id) != self.read.as_ref());
        Some(last.unwrap_or(first).id.clone())
    }
    pub fn set_open(&mut self, open: Option<String>, cx: &mut Context<Self>) {
        // Beside a request nothing is chosen: what is decided there is that one.
        self.chosen = self.chosen.take().filter(|_| open.is_none());
        self.open = open;
        cx.notify();
    }
    /// Reads another list: what was shown is no answer to it.
    fn renew(&mut self, cx: &mut Context<Self>) {
        self.items = Loaded::Waiting;
        self.chosen = None;
        self.scroll.set_offset(gpui::point(px(0.), px(0.)));
        self.read(cx);
        cx.notify();
    }
    pub fn items(&self) -> &[HubItem] {
        self.items.ready().map_or(&[], Vec::as_slice)
    }
    /// Those that can be opened, which are the ones beside an open request.
    pub fn short(&self) -> impl Iterator<Item = &HubItem> {
        let whole = |item: &&HubItem| item.progress_only.is_none();
        self.items().iter().filter(whole)
    }

    fn open_item(&mut self, item: &HubItem, window: &mut Window, cx: &mut Context<Self>) {
        if item.progress_only.is_some() {
            return;
        }
        if item.kind == "template" {
            cx.emit(Opened(item.id.clone()));
        } else if let Some(reading) = item.reading() {
            self.read = Some(item.id.clone());
            if item.can_decide {
                self.reviewed.insert(item.id.clone(), item.clone());
            }
            open(reading.route(), window, cx);
        } else {
            open_link(&item.link, window, cx);
        }
    }

    /// The arrows open the next request, beside the one that is open as in the whole list.
    fn arrow(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        match event.keystroke.key.as_str() {
            "down" => self.step(1, cx),
            "up" => self.step(-1, cx),
            _ => {}
        }
    }
    fn step(&mut self, by: isize, cx: &mut Context<Self>) {
        let fits = |item: &&HubItem| item.kind == "template" && item.progress_only.is_none();
        let ids: Vec<_> = self
            .items()
            .iter()
            .filter(fits)
            .map(|item| item.id.clone())
            .collect();
        let at = ids.iter().position(|id| Some(id) == self.open.as_ref());
        let to = match at {
            Some(at) => at.checked_add_signed(by),
            None => Some(0),
        };
        if let Some(id) = to.and_then(|to| ids.get(to)) {
            if let Some(line) = self.items().iter().position(|item| item.id == *id) {
                self.scroll.scroll_to_item(self.over() + line);
            }
            cx.emit(Opened(id.clone()));
        }
    }

    fn ask_decision(
        &mut self,
        item: HubItem,
        approve: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // What a request of a template or a file is about is read before it is decided. The rest says it on its card.
        if !matches!(item.kind.as_str(), "template" | "file") {
            return self.decide(&item, approve, window, cx);
        }
        let item = as_reviewed(&self.reviewed, item);
        let asked = self.asks(cx);
        decide::ask_line(
            &item.clone(),
            approve,
            asked,
            window,
            cx,
            move |this, window, cx| this.decide(&item, approve, window, cx),
        );
    }
    fn decide(
        &mut self,
        item: &HubItem,
        approve: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if std::mem::replace(&mut self.busy, true) {
            return;
        }
        cx.notify();
        let read = matches!(item.kind.as_str(), "template" | "file");
        decide::send(
            item,
            approve,
            "",
            window,
            cx,
            move |this, answer, window, cx| {
                this.busy = false;
                match answer {
                    Ok(()) => {
                        let done = if approve {
                            "approvals.notice.approved"
                        } else {
                            "approvals.notice.declined"
                        };
                        toast(cx.text(done), window, cx);
                    }
                    Err(error) if read && decide::moved_on(&error) => {
                        toast_note(cx.text("approvals.notice.changed"), window, cx);
                    }
                    Err(error) => toast_problem(&error, window, cx),
                }
                this.decided(cx);
            },
        );
    }
    fn decided(&mut self, cx: &mut Context<Self>) {
        // The lists read again with it, this one among them.
        self.about.update(cx, About::renew);
    }

    /// Approves the chosen lines one after another. What fails is named, and the others stand.
    fn ask_batch(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let items = self.chosen.clone().unwrap_or_default();
        if items.is_empty() {
            return;
        }
        let count = [("count", items.len().into())];
        let title = cx.text_with("approvals.batch.title", &count);
        let (view, listed) = (cx.entity(), items.clone());
        let asked = self.asks(cx);
        Ask::new(title, cx.text("approvals.decision.confirmApprove"))
            .careful()
            .open(
                move |_, cx| {
                    let _held = &asked;
                    let lines = listed.iter().map(|item| draw_asked(item, cx));
                    column()
                        .id("batch")
                        .gap(px(12.))
                        .max_h(px(360.))
                        .overflow_y_scroll()
                        .children(lines)
                        .into_any_element()
                },
                move |window, cx| {
                    view.update(cx, |this, cx| this.approve_all(items.clone(), window, cx));
                    true
                },
                window,
                cx,
            );
    }
    fn approve_all(&mut self, items: Vec<HubItem>, window: &mut Window, cx: &mut Context<Self>) {
        self.busy = true;
        cx.notify();
        let work = move |api: ows_client::Api| {
            let refused = |item: &&HubItem| {
                let (id, input) = decide::decision(item, true, "");
                api.call_value(id, &input).is_err()
            };
            let failures: Vec<_> = items
                .iter()
                .filter(refused)
                .map(|item| item.title.clone())
                .collect();
            (items.len(), failures)
        };
        cx.work_in(window, work, |this, (all, failures), window, cx| {
            this.busy = false;
            this.chosen = None;
            let done = all - failures.len();
            if done > 0 {
                toast(
                    cx.text_with("approvals.batch.done", &[("count", done.into())]),
                    window,
                    cx,
                );
            }
            if !failures.is_empty() {
                let names = failures.join(", ");
                let names = [("names", names.as_str().into())];
                toast_note(cx.text_with("approvals.batch.fail", &names), window, cx);
            }
            this.decided(cx);
        });
    }

    fn toggle(&mut self, item: &HubItem, cx: &mut Context<Self>) {
        let Some(chosen) = &mut self.chosen else {
            return;
        };
        match chosen.iter().position(|one| one.id == item.id) {
            Some(at) => drop(chosen.remove(at)),
            None => chosen.push(as_reviewed(&self.reviewed, item.clone())),
        }
        cx.notify();
    }
}

impl Holds for Inbox {
    fn held(&mut self) -> &mut Held {
        &mut self.held
    }
    fn decides(&self) -> bool {
        self.chosen.is_some() || self.busy
    }
    fn read(&mut self, cx: &mut Context<Self>) {
        self.turn += 1;
        let turn = self.turn;
        let mut input = self.filter.update(cx, |filter, cx| filter.input(cx));
        input.view = Some(self.view.into());
        input.records = Some(self.records);
        input.offset = Some(self.page * PAGE);
        input.limit = Some(PAGE);
        let plain = self.page == 0 && self.filter.update(cx, |filter, cx| filter.count(cx)) == 0;
        let take = move |this: &mut Self,
                         answer: ows_ui::Answer<crate::model::HubPage>,
                         cx: &mut Context<Self>| {
            if this.turn != turn {
                return;
            }
            this.more = answer.as_ref().is_ok_and(|answer| answer.has_more);
            this.items.take(answer.map(|answer| answer.items));
            if let (Some(chosen), Some(items)) = (&mut this.chosen, this.items.ready()) {
                chosen.retain(|one| {
                    items
                        .iter()
                        .any(|item| item.id == one.id && decide::joins(item))
                });
            }
            cx.notify();
        };
        if plain {
            let name = format!("{} {}", self.view, self.records);
            cx.read::<HubList>(&name, input, take);
        } else {
            cx.call::<HubList>(input, take);
        }
    }
}

impl Render for Inbox {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let room = |this: &mut Self, room: gpui::Size<Pixels>, cx: &mut Context<Self>| {
            let roomy = room.width >= px(ROOMY);
            if std::mem::replace(&mut this.roomy, roomy) != roomy {
                cx.notify();
            }
        };
        column()
            .id("inbox")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::arrow))
            .relative()
            .size_full()
            .child(measured(room, cx))
            .child(self.draw_head(cx))
            .child(self.draw_list(cx))
    }
}

/// What is decided of a line. Of a file it is the version the person looked at: the list may show a newer one since.
fn as_reviewed(reviewed: &BTreeMap<String, HubItem>, item: HubItem) -> HubItem {
    let seen = reviewed.get(&item.id).filter(|_| item.kind == "file");
    seen.cloned().unwrap_or(item)
}

/// One of the requests that are approved together, as the question says it.
fn draw_asked(item: &HubItem, cx: &App) -> Div {
    let version = item
        .file_version_number
        .map(|version| cx.text_with("approvals.fileVersion", &[("version", version.into())]));
    let sum = item
        .amount
        .map(|sum| money(sum, item.currency.as_deref(), cx));
    let facts = [Some(item.requester.name.clone().into()), version, sum];
    let facts: Vec<_> = facts.into_iter().flatten().collect();
    let facts = facts.join(" \u{b7} ");
    let step = item.current_step_label.clone();
    row()
        .flex_none()
        .items_start()
        .gap(px(8.))
        .child(div().flex_none().child("\u{2022}"))
        .child(
            column()
                .min_w_0()
                .child(
                    div()
                        .font_weight(gpui::FontWeight::BOLD)
                        .child(item.title_in(cx)),
                )
                .child(div().child(facts))
                .children(step.map(|step| quiet(step, cx).text_size(px(12.)))),
        )
}

/// A route of this app.
pub fn place(part: &str) -> Route {
    Route::of(["approvals", part])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_is_decided_as_it_was_looked_at() {
        let item = |kind: &str, version| HubItem {
            id: "one".into(),
            kind: kind.into(),
            file_version_number: Some(version),
            ..Default::default()
        };
        let seen = |kind| BTreeMap::from([("one".to_owned(), item(kind, 1))]);
        let decided =
            |seen: &_, item: HubItem| as_reviewed(seen, item).file_version_number.unwrap();
        assert_eq!(decided(&seen("file"), item("file", 2)), 1);
        assert_eq!(decided(&BTreeMap::new(), item("file", 2)), 2);
        assert_eq!(decided(&seen("template"), item("template", 2)), 2);
    }

    #[test]
    fn the_bar_grows_with_each_vote() {
        let progress = |current, approved| Progress {
            current,
            total: 2,
            approved,
            required: 2,
        };
        assert_eq!(way(&progress(1, 0)), 0.);
        assert_eq!(way(&progress(1, 1)), 0.25);
        assert_eq!(way(&progress(2, 1)), 0.75);
        assert_eq!(way(&Progress::default()), 0.);
    }
}
