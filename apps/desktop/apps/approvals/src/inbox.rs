//! The list of requests: what waits for the person, what they sent, decided or were copied on, and every record there
//! is. It narrows down, pages, decides one line or several at once, and leaves room for the request that is open.

mod draw;

use crate::{
    about::{About, Moved},
    decide,
    filter::{Filter, Narrowed},
    model::{HubItem, HubList, Progress},
};
use gpui::{
    App, Context, Div, Entity, EventEmitter, FocusHandle, IntoElement, KeyDownEvent, Pixels,
    Render, ScrollHandle, Subscription, Window, div, prelude::*, px,
};
use ows_api::approvals as api;
use ows_ui::{
    Calls, Loaded, Paints, Route, Words,
    money::money,
    open_link,
    palette::Paint,
    parts::{Ask, chip, column, confirm, measured, quiet, row, toast, toast_problem},
    people::person,
};
use std::collections::BTreeSet;

/// How many lines a page has.
const PAGE: i64 = 50;
/// From how much room on a line has columns.
const ROOMY: f32 = 940.;

/// The person opens a request of a template.
pub struct Opened(pub String);

pub struct Inbox {
    about: Entity<About>,
    view: &'static str,
    /// Whether it lists the records of an administrator instead of what concerns the person.
    records: bool,
    filter: Entity<Filter>,
    narrowing: bool,
    items: Loaded<Vec<HubItem>>,
    more: bool,
    page: i64,
    /// The lines that are chosen to be decided together, while the person chooses.
    chosen: Option<BTreeSet<String>>,
    open: Option<String>,
    busy: bool,
    /// Whether there is room for columns.
    roomy: bool,
    turn: usize,
    focus: FocusHandle,
    scroll: ScrollHandle,
    _heard: [Subscription; 3],
}
impl EventEmitter<Opened> for Inbox {}

/// The ground and the ink of a state.
pub fn state_colors(state: &str, paint: &Paint) -> (gpui::Hsla, gpui::Hsla) {
    match state {
        "pending" | "active" => (paint.warning_container, paint.on_warning_container),
        "approved" | "auto_passed" | "published" => {
            (paint.success_container, paint.on_success_container)
        }
        "declined" | "expired" => (paint.error_container, paint.on_error_container),
        _ => (paint.surface_container_high, paint.on_surface_variant),
    }
}
pub fn state_chip(state: &str, cx: &App) -> Div {
    let (ground, ink) = state_colors(state, &cx.paint());
    chip(cx.text(&format!("approvals.status.{state}")), ground, ink)
}

/// How far a request came, for those who may know no more than that.
pub fn stages(progress: &Progress, cx: &App) -> Div {
    let paint = cx.paint();
    let dots = (1..=progress.total.min(12)).map(|stage| {
        let ground = if stage <= progress.current {
            paint.primary
        } else {
            paint.outline_variant
        };
        div().h(px(4.)).flex_1().rounded_full().bg(ground)
    });
    let stage = cx.text_with(
        "approvals.progress.stage",
        &[
            ("current", progress.current.into()),
            ("total", progress.total.into()),
        ],
    );
    let votes = (progress.required > 1).then(|| {
        let given = [
            ("approved", progress.approved.into()),
            ("required", progress.required.into()),
        ];
        quiet(cx.text_with("approvals.progress.votes", &given), cx)
    });
    column()
        .gap(px(4.))
        .child(row().gap(px(4.)).children(dots))
        .child(row().gap(px(8.)).child(quiet(stage, cx)).children(votes))
}

impl Inbox {
    pub fn new(about: Entity<About>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let filter = cx.new(|cx| Filter::new(about.clone(), window, cx));
        let heard = [
            cx.follow(
                &[
                    "approvals.",
                    "drive.approval",
                    "automation.decision",
                    "workspace.request",
                ],
                Self::read,
            ),
            cx.subscribe(&filter, |this, _, _: &Narrowed, cx| {
                this.page = 0;
                this.renew(cx);
            }),
            cx.subscribe(&about, |this, _, _: &Moved, cx| this.read(cx)),
        ];
        let mut this = Self {
            about,
            view: "awaiting_me",
            records: false,
            filter,
            narrowing: false,
            items: Loaded::Waiting,
            more: false,
            page: 0,
            chosen: None,
            open: None,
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

    pub fn show(&mut self, view: &'static str, records: bool, cx: &mut Context<Self>) {
        if self.view == view && self.records == records {
            return;
        }
        (self.view, self.records) = (view, records);
        self.page = 0;
        self.renew(cx);
    }
    /// Lists what a line of a report counted.
    pub fn show_counted(
        &mut self,
        filter: api::report_save::Filter,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        (self.view, self.records, self.narrowing) = ("all", true, true);
        self.filter
            .update(cx, |this, cx| this.set(filter, window, cx));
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
            item.link
                .trim_start_matches(['/', '#'])
                .split(['?', '/'])
                .take(2)
                .eq([place.part(0), place.part(1)].into_iter().flatten())
        };
        let item = self
            .items()
            .iter()
            .find(|item| item.kind != "template" && here(item))?;
        Some(item.id.clone())
    }
    pub fn set_open(&mut self, open: Option<String>, cx: &mut Context<Self>) {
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
    pub fn read(&mut self, cx: &mut Context<Self>) {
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
                chosen.retain(|id| {
                    items
                        .iter()
                        .any(|item| item.id == *id && decide::joins(item))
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

    fn draw_narrowing(&self, cx: &App) -> Option<Div> {
        self.narrowing.then(|| {
            div()
                .flex_none()
                .px(px(16.))
                .py(px(8.))
                .border_b_1()
                .border_color(cx.paint().outline_variant)
                .child(self.filter.clone())
        })
    }
    pub fn items(&self) -> &[HubItem] {
        self.items.ready().map_or(&[], Vec::as_slice)
    }

    fn open_item(&mut self, item: &HubItem, window: &mut Window, cx: &mut Context<Self>) {
        if item.progress_only.is_some() {
            return;
        }
        if item.kind == "template" {
            cx.emit(Opened(item.id.clone()));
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
                self.scroll.scroll_to_item(line);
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
        let (title, who) = (item.title.clone(), item.requester.name.clone());
        decide::ask(
            approve,
            &title,
            &who,
            window,
            cx,
            move |this, note, window, cx| {
                this.busy = true;
                cx.notify();
                decide::send(
                    &item,
                    approve,
                    &note,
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
                            Err(error) if decide::moved_on(&error) => {
                                toast(cx.text("approvals.notice.changed"), window, cx);
                            }
                            Err(error) => toast_problem(&error, window, cx),
                        }
                        this.decided(cx);
                    },
                );
            },
        );
    }
    fn decided(&mut self, cx: &mut Context<Self>) {
        // The lists read again with it, this one among them.
        self.about.update(cx, About::renew);
    }

    /// Approves the chosen lines one after another. What fails is named, and the others stand.
    fn ask_batch(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let chosen = self.chosen.clone().unwrap_or_default();
        let items: Vec<_> = self
            .items()
            .iter()
            .filter(|item| chosen.contains(&item.id))
            .cloned()
            .collect();
        if items.is_empty() {
            return;
        }
        let count = [("count", items.len().into())];
        let title = cx.text_with("approvals.batch.title", &count);
        let (view, listed) = (cx.entity(), items.clone());
        Ask::new(title, cx.text_with("approvals.batch.approve", &count))
            .careful()
            .open(
                move |_, cx| {
                    let lines = listed.iter().map(|item| {
                        let sum = item
                            .amount
                            .map(|sum| money(sum, item.currency.as_deref(), cx));
                        row()
                            .gap(px(8.))
                            .flex_none()
                            .child(person(
                                &item.requester.id,
                                item.requester.name.clone(),
                                None,
                                24.,
                                cx,
                            ))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .child(ows_ui::cut::cut(item.title.clone())),
                            )
                            .child(quiet(item.requester.name.clone(), cx))
                            .children(sum)
                    });
                    column()
                        .gap(px(12.))
                        .child(quiet(cx.text("approvals.batch.hears"), cx))
                        .child(
                            column()
                                .id("batch")
                                .gap(px(8.))
                                .max_h(px(300.))
                                .overflow_y_scroll()
                                .children(lines),
                        )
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
                let lead =
                    cx.text_with("approvals.batch.fail", &[("names", names.as_str().into())]);
                confirm(
                    cx.text("approvals.batch.failed"),
                    lead,
                    cx.text("approvals.action.close"),
                    false,
                    |_, _| {},
                    window,
                    cx,
                );
            }
            this.decided(cx);
        });
    }

    fn toggle(&mut self, id: &str, cx: &mut Context<Self>) {
        if let Some(chosen) = &mut self.chosen {
            if !chosen.remove(id) {
                chosen.insert(id.to_owned());
            }
            cx.notify();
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
        let narrowing = self.draw_narrowing(cx);
        column()
            .id("inbox")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::arrow))
            .relative()
            .size_full()
            .child(measured(room, cx))
            .child(self.draw_head(cx))
            .children(narrowing)
            .child(div().flex_1().min_h_0().child(self.draw_list(cx)))
            .children(self.draw_pages(cx))
            .children(self.draw_sums(cx))
            .children(self.draw_chosen(cx))
    }
}

/// A route of this app.
pub fn place(part: &str) -> Route {
    Route::of(["approvals", part])
}
