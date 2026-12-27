//! What a list shows: its head, what narrows it, its sums, a card for each request, and what was chosen of them.

use super::{Begin, Inbox, stages, state_chip};
use crate::{
    decide,
    model::HubItem,
    tone::{dated, inked, unfolds},
};
use gpui::{AnyElement, App, Context, Div, SharedString, div, prelude::*, px};
use gpui_component::{
    Disableable, Selectable,
    button::{Button, ButtonVariants},
    scroll::ScrollableElement,
};
use ows_ui::{
    Loaded, Named, Paints, Route, When, Words,
    checkbox::Checkbox,
    formatted::formatted,
    lists,
    money::money,
    open, open_link,
    parts::{
        Pressed, Waits, Worded, bare, card, chip, column, failed, glyph, heading, icon_button,
        main_head, quiet, row, sized, small_button, symbol, waiting,
    },
    people::person,
    pieces::open_card,
};
use std::collections::BTreeSet;

/// How wide the requests are in Studio.
const WIDE: f32 = 960.;

impl Inbox {
    pub fn title(&self, cx: &App) -> SharedString {
        if self.records {
            cx.text("approvals.records")
        } else {
            cx.text(&format!("approvals.view.{}", self.view))
        }
    }
    pub(super) fn draw_head(&self, cx: &mut Context<Self>) -> Div {
        if self.inside {
            let whole = small_button("whole")
                .worded(cx.text("approvals.inbox.open"))
                .child(symbol("open_in_new").size(px(16.)))
                .on_click(|_, window, cx| open(Route::of(["approvals"]), window, cx));
            return main_head(cx)
                .child(div().flex_1().min_w_0().child(heading(self.title(cx))))
                .child(self.filter.update(cx, |filter, cx| filter.draw_sources(cx)))
                .child(div().relative().child(bare(whole, cx)).named("whole"));
        }
        let toggle = (!self.roomy).then(|| {
            small_button("filters")
                .worded(self.narrowed(cx))
                .selected(self.narrowing)
                .on_click(cx.listener(Self::turn_filters))
                .named("filters")
        });
        main_head(cx)
            .child(div().flex_1().min_w_0().child(heading(self.title(cx))))
            .children(toggle)
            .child(
                small_button("begin-request")
                    .primary()
                    .worded(cx.text("approvals.nav.newRequest"))
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(Begin)))
                    .named("begin-request"),
            )
    }
    /// What the button over the filters says: how many there are.
    fn narrowed(&self, cx: &mut Context<Self>) -> SharedString {
        match self.filter.update(cx, |filter, cx| filter.count(cx)) {
            0 => cx.text("approvals.filter.toggle"),
            count => cx.text_with("approvals.filter.count", &[("count", count.into())]),
        }
    }
    fn turn_filters(&mut self, _: &gpui::ClickEvent, _: &mut gpui::Window, cx: &mut Context<Self>) {
        self.narrowing = !self.narrowing;
        cx.notify();
    }
    /// What the list beside an open request has in its head: it is too narrow for the filters to stand in it.
    pub fn draw_acts(&self, cx: &mut Context<Self>) -> Div {
        let label = self.narrowed(cx);
        let some = self.filter.update(cx, |filter, cx| filter.count(cx)) > 0;
        row().flex_none().child(
            icon_button("filters", "filter_list", label)
                .selected(self.narrowing || some)
                .on_click(cx.listener(Self::turn_filters))
                .named("filters"),
        )
    }

    /// How many of each there are on this page, and how long they took, once somebody asks; and the way to decide
    /// several at once.
    fn draw_tools(&self, cx: &mut Context<Self>) -> Div {
        let line = row()
            .flex_none()
            .items_start()
            .justify_between()
            .gap(px(8.));
        if let Some(chosen) = &self.chosen {
            let approve =
                cx.text_with("approvals.batch.approve", &[("count", chosen.len().into())]);
            let stop = cx.text("approvals.action.cancel");
            return line
                .child(
                    small_button("stop-choosing")
                        .ghost()
                        .disabled(self.busy)
                        .accessibility_label(stop.clone())
                        .child(inked(None, stop, cx.paint().primary, self.busy).text_size(px(13.)))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.chosen = None;
                            cx.notify();
                        }))
                        .named("stop-choosing"),
                )
                .child(
                    small_button("approve-chosen")
                        .primary()
                        .worded(approve)
                        .waits(chosen.is_empty() || self.busy, cx)
                        .on_click(cx.listener(|this, _, window, cx| this.ask_batch(window, cx)))
                        .named("approve-chosen"),
                );
        }
        let words = cx.text("approvals.batch.stats");
        let ink = cx.paint().primary;
        let title = unfolds("summary", None, words, self.summed, ink, cx)
            .on_click(cx.listener(|this, _, _, cx| {
                this.summed = !this.summed;
                cx.notify();
            }))
            .named("summary");
        let several = self.items().iter().filter(|item| decide::joins(item));
        line.child(
            column()
                .min_w_0()
                .items_start()
                .child(title)
                .children(self.summed.then(|| self.draw_sums(cx))),
        )
        .children((several.count() > 1).then(|| {
            small_button("choose-several")
                .worded(cx.text("approvals.batch.choose"))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.chosen = Some(BTreeSet::new());
                    cx.notify();
                }))
                .named("choose-several")
        }))
    }
    fn draw_sums(&self, cx: &App) -> Div {
        let sums = sums(self.items(), cx.clock().now().timestamp().as_millisecond());
        let given = [
            ("count", sums.count.into()),
            ("pending", sums.pending.into()),
            ("overdue", sums.overdue.into()),
            ("resolved", sums.resolved.into()),
        ];
        column()
            .gap(px(4.))
            .py(px(4.))
            .child(quiet(cx.text_with("approvals.batch.counts", &given), cx))
            .children(sums.minutes.map(|minutes| {
                cx.text_with("approvals.batch.time", &[("minutes", minutes.into())])
            }))
    }

    fn draw_pages(&self, cx: &mut Context<Self>) -> Option<Div> {
        if self.items.ready().is_none() || (self.page == 0 && !self.more) {
            return None;
        }
        let turn = |id: &'static str, label: &str, by: i64, on: bool, cx: &mut Context<Self>| {
            small_button(id)
                .worded(cx.text(label))
                .disabled(!on)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.page += by;
                    this.renew(cx);
                }))
                .named(id)
        };
        let number = cx.text_with("approvals.page.number", &[("page", (self.page + 1).into())]);
        let before = turn(
            "page-before",
            "approvals.page.previous",
            -1,
            self.page > 0,
            cx,
        );
        let after = turn("page-after", "approvals.page.next", 1, self.more, cx);
        Some(
            row()
                .flex_none()
                .gap(px(8.))
                .child(before)
                .child(number)
                .child(after),
        )
    }

    fn draw_tick(&self, item: &HubItem, cx: &mut Context<Self>) -> Option<AnyElement> {
        let chosen = self.chosen.as_ref().filter(|_| decide::joins(item))?;
        let (id, on) = (item.id.clone(), chosen.contains(&item.id));
        Some(
            div()
                .relative()
                .child(
                    Checkbox::new("choose")
                        .checked(on)
                        .disabled(self.busy)
                        .aria_label(item.title.clone()),
                )
                .id("tick")
                .on_click(cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    this.toggle(&id, cx);
                }))
                .named(format!("choose {}", item.title))
                .into_any_element(),
        )
    }

    /// What a card offers: to look closer, and the two answers where they are the person's to give.
    fn draw_does(&self, item: &HubItem, cx: &mut Context<Self>) -> Div {
        let paint = cx.paint();
        let opened = item.clone();
        // Where there is little room, they share a line of their own.
        let share = |button: Button| match self.roomy {
            true => button,
            false => button.flex_1().h(px(36.)),
        };
        let opens = |word: &str, cx: &mut Context<Self>| {
            share(small_button("open"))
                .worded(cx.text(word))
                .on_click(cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    this.look_closer(&opened, window, cx);
                }))
                .named(format!("look at {}", item.title))
        };
        let look = if item.kind == "template" {
            Some(opens("approvals.action.open", cx))
        } else if item.kind == "definition" && item.status == "pending" {
            Some(opens("approvals.definition.review", cx))
        } else if item.review().is_some() {
            Some(opens("approvals.action.reviewFile", cx))
        } else {
            None
        };
        let decides = item.can_decide && self.chosen.is_none();
        let answer = |approve: bool, cx: &mut Context<Self>| {
            let (id, icon, word) = if approve {
                ("approve", "check", "approvals.action.approve")
            } else {
                ("decline", "close", "approvals.action.decline")
            };
            let (item, name) = (item.clone(), format!("{id} {}", item.title));
            let word = cx.text(word);
            share(small_button(id))
                .disabled(self.busy)
                .map(|button| match approve {
                    true => button.primary().icon(glyph(icon)).worded(word),
                    false => button
                        .ghost()
                        .accessibility_label(word.clone())
                        .child(inked(Some(icon), word, paint.error, self.busy).text_size(px(13.))),
                })
                .on_click(cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    this.ask_decision(item.clone(), approve, window, cx);
                }))
                .named(name)
        };
        row()
            .flex_none()
            .when(!self.roomy, |acts| acts.w_full())
            .gap(px(8.))
            .children(look)
            .when(decides, |acts| {
                acts.child(answer(false, cx)).child(answer(true, cx))
            })
    }

    /// Who asks, for what, and until when.
    fn draw_facts(item: &HubItem, cx: &App) -> Div {
        let strong = |words: SharedString| {
            div()
                .font_weight(gpui::FontWeight::BOLD)
                .child(words)
                .into_any_element()
        };
        let plain = |words: SharedString| div().min_w_0().child(words).into_any_element();
        let name = item.requester.name.clone();
        let mut facts = vec![if item.kind == "definition" {
            let face = person(&item.requester.id, name.clone(), None, 22., cx);
            row().gap(px(6.)).child(face).child(name).into_any_element()
        } else {
            plain(cx.text_with(
                "approvals.detail.requester",
                &[("name", name.as_str().into())],
            ))
        }];
        facts.extend(item.file_version_number.map(|version| {
            strong(cx.text_with("approvals.fileVersion", &[("version", version.into())]))
        }));
        let pending = item.status == "pending";
        facts.extend(item.due_at.filter(|_| pending).map(|due| {
            let date = dated(due, cx);
            plain(cx.text_with("approvals.due", &[("date", date.as_str().into())]))
        }));
        if matches!(item.kind.as_str(), "file" | "template") {
            let category = item.classification.as_ref();
            facts.push(plain(category.map_or_else(
                || cx.text("approvals.unclassified"),
                |category| category.name.clone().into(),
            )));
        }
        facts.extend(item.template_name.clone().map(|name| plain(name.into())));
        let step = item.current_step_label.clone();
        facts.extend(step.map(|step| plain(step.into())));
        facts.extend(
            item.amount
                .map(|sum| strong(money(sum, item.currency.as_deref(), cx))),
        );
        if item.kind != "definition" || !pending {
            facts.push(plain(dated(item.updated_at, cx).into()));
        }
        row()
            .flex_wrap()
            .gap_x(px(10.))
            .gap_y(px(4.))
            .text_size(px(13.))
            .line_height(px(18.))
            .text_color(cx.paint().on_surface_variant)
            .children(facts)
    }

    /// A line beside an open request: what it is, whose, and how it stands.
    pub fn draw_short(&self, at: usize, cx: &mut Context<Self>) -> AnyElement {
        let Some(item) = self.short().nth(at) else {
            return div().into_any_element();
        };
        let id = SharedString::from(format!("{} {}", item.kind, item.id));
        let open_now = self.open.as_deref() == Some(&item.id);
        let state = cx.text(&format!("approvals.status.{}", item.status));
        let elsewhere = (item.kind != "template").then(|| symbol("open_in_new").size(px(14.)));
        let lead = row()
            .gap(px(4.))
            .text_size(px(12.))
            .line_height(px(18.))
            .when(!open_now, |lead| {
                lead.text_color(cx.paint().on_surface_variant)
            })
            .child(div().min_w_0().truncate().child(ows_ui::cut::cut(format!(
                "{} \u{b7} {state}",
                item.requester.name
            ))))
            .children(elsewhere);
        let title = item.title_in(cx);
        let opened = item.clone();
        lists::item(id, open_now, cx)
            .aria_label(title.clone())
            .on_click(cx.listener(move |this, _, window, cx| {
                window.focus(&this.focus, cx);
                this.open_item(&opened, window, cx);
            }))
            .child(
                column()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .truncate()
                            .line_height(px(20.))
                            .child(ows_ui::cut::cut(title)),
                    )
                    .child(lead),
            )
            .named(format!("request {}", item.title))
            .into_any_element()
    }

    fn draw_card(&self, item: &HubItem, cx: &mut Context<Self>) -> AnyElement {
        let paint = cx.paint();
        let id = SharedString::from(format!("{} {}", item.kind, item.id));
        if let Some(progress) = &item.progress_only {
            // All of them have the same title, so the beginning of its number tells one from another.
            let number: String = item.id.chars().take(8).collect();
            return card(cx)
                .id(id)
                .relative()
                .flex_none()
                .gap(px(8.))
                .px(px(16.))
                .py(px(14.))
                .child(
                    div()
                        .font_weight(gpui::FontWeight::BOLD)
                        .child(format!("{} \u{b7} {number}", item.title)),
                )
                .child(stages(progress, true, cx).py(px(8.)))
                .child(quiet(cx.text("approvals.progress.private"), cx).text_size(px(12.)))
                .named(format!("private {}", item.title))
                .into_any_element();
        }
        let kind = chip(
            cx.text(&format!("approvals.subject.{}", item.kind)),
            paint.secondary_container,
            paint.on_secondary_container,
        );
        let elsewhere = (item.kind != "template").then(|| symbol("open_in_new").size(px(16.)));
        let title = row()
            .id("title")
            .min_w_0()
            .max_w_full()
            .when(!self.roomy, |title| title.w_full())
            .gap(px(6.))
            .text_size(px(16.))
            .line_height(px(22.))
            .font_weight(ows_ui::MEDIUM)
            .hover(|title| title.text_color(paint.primary).underline())
            .child(div().min_w_0().child(item.title_in(cx)))
            .children(elsewhere.map(|sign| sign.flex_none()));
        let what = row()
            .flex_1()
            .min_w(px(260.))
            .min_h(px(28.))
            .flex_wrap()
            .gap_x(px(10.))
            .gap_y(px(6.))
            .children(self.draw_tick(item, cx))
            .child(kind)
            .child(state_chip(&item.status, cx))
            .child(title);
        let summary = item.summary.as_deref().unwrap_or_default();
        let summary = (!summary.is_empty() && summary != item.title).then(|| {
            let text = div()
                .text_size(px(13.))
                .line_height(px(18.))
                .text_color(paint.on_surface_variant);
            match item.kind.as_str() {
                // What was written to the approvers can be long, and is read with the file.
                "file" => text
                    .text_size(px(14.))
                    .line_height(px(20.))
                    .text_color(paint.on_surface)
                    .max_h(px(84.))
                    .overflow_hidden()
                    .child(formatted(summary, cx)),
                _ => text.child(item.summary_in(cx)),
            }
        });
        let opened = item.clone();
        open_card(id, cx)
            .aria_label(item.title.clone())
            .flex_none()
            .pressed(paint.focus_ring)
            .gap(px(8.))
            .px(px(16.))
            .py(px(12.))
            .child(
                row()
                    .flex_wrap()
                    .items_start()
                    .gap(px(10.))
                    .child(what)
                    .child(self.draw_does(item, cx)),
            )
            .child(Self::draw_facts(item, cx))
            .children(summary)
            .on_click(cx.listener(move |this, _, window, cx| {
                if this.chosen.is_some() && decide::joins(&opened) {
                    return this.toggle(&opened.id.clone(), cx);
                }
                window.focus(&this.focus, cx);
                this.open_item(&opened, window, cx);
            }))
            .named(format!("request {}", item.title))
            .into_any_element()
    }

    /// Opens what is asked for where it can be decided: a request of a template, the review of a file, the change of a
    /// definition.
    fn look_closer(&mut self, item: &HubItem, window: &mut gpui::Window, cx: &mut Context<Self>) {
        match item.review() {
            Some(id) => open(Route::of(["requests", id]), window, cx),
            None if item.kind == "template" => self.open_item(item, window, cx),
            None => open_link(&item.link, window, cx),
        }
    }

    /// What stands in the place of the requests while there are none.
    fn instead(&self, cx: &mut Context<Self>) -> Option<Div> {
        match &self.items {
            Loaded::Waiting => Some(div().flex_none().h(px(24.)).child(waiting(cx))),
            Loaded::Failed(error) => {
                let again = cx.listener(|this, _, _, cx| this.renew(cx));
                Some(
                    div()
                        .flex_none()
                        .h(px(320.))
                        .child(failed(error, again, cx)),
                )
            }
            Loaded::Ready(items) if items.is_empty() => Some(draw_nothing(self.inside, cx)),
            Loaded::Ready(_) => None,
        }
    }
    /// The list beside an open request, with the lines given: what narrows it stands over them once it is asked for.
    pub fn draw_beside(&self, lines: Div, cx: &mut Context<Self>) -> Div {
        let lines = match self.instead(cx) {
            Some(instead) => div().flex_1().min_h_0().child(instead),
            None => lines,
        };
        let filters = self.narrowing.then(|| {
            div()
                .id("narrowing")
                .flex_none()
                .max_h(px(360.))
                .overflow_y_scroll()
                .px(px(8.))
                .pt(px(8.))
                .child(self.filter.clone())
        });
        let pages = self.draw_pages(cx).map(|pages| pages.p(px(8.)));
        column()
            .flex_1()
            .min_h_0()
            .children(filters)
            .child(
                column()
                    .id("inbox")
                    .track_focus(&self.focus)
                    .on_key_down(cx.listener(Self::arrow))
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .child(lines)
                    .named("requests"),
            )
            .children(pages)
    }
    /// What stands over the first request, which the scrolling counts with.
    pub(super) fn over(&self) -> usize {
        usize::from(self.records) + usize::from(self.roomy || self.narrowing) + 1
    }
    pub(super) fn draw_list(&self, cx: &mut Context<Self>) -> Div {
        let hint = self.records.then(|| {
            quiet(cx.text("approvals.recordsHint"), cx)
                .flex_none()
                .text_size(px(13.))
        });
        let filters = (!self.inside && (self.roomy || self.narrowing))
            .then(|| div().flex_none().pb(px(8.)).child(self.filter.clone()));
        let body = column()
            .id("requests")
            .size_full()
            .track_scroll(&self.scroll)
            .overflow_y_scroll()
            .gap(px(10.))
            .px(px(16.))
            .pt(px(16.))
            // Under the last card stays room, so that a message in the corner never lies over its buttons.
            .pb(px(72.))
            .children(hint)
            .children(filters);
        let body = match self.instead(cx) {
            Some(instead) => body.child(instead),
            None => {
                // In Studio they grow no wider than on the page.
                let cards = self.items().iter().map(|item| {
                    let card = self.draw_card(item, cx);
                    let place = column().flex_none().w_full().child(card);
                    place.when(self.inside, |place| place.max_w(px(WIDE)))
                });
                let cards: Vec<_> = cards.collect();
                let tools = (!self.inside).then(|| self.draw_tools(cx));
                body.children(tools).children(cards)
            }
        };
        div()
            .relative()
            .flex_1()
            .min_h_0()
            .child(body.children(self.draw_pages(cx)))
            .vertical_scrollbar(&self.scroll)
            .named("requests")
    }
}

/// An empty list: what would stand here. Inside Studio that nothing waits is good news.
fn draw_nothing(inside: bool, cx: &App) -> Div {
    let paint = cx.paint();
    let nothing = column()
        .relative()
        .flex_none()
        .items_center()
        .px(px(16.))
        .py(px(48.))
        .text_center()
        .text_color(paint.on_surface_variant);
    let title = |text: &str, size: f32, line: f32| {
        div()
            .text_size(px(size))
            .line_height(px(line))
            .font_weight(ows_ui::MEDIUM)
            .child(cx.text(text))
    };
    let nothing = if inside {
        nothing
            .gap(px(8.))
            .rounded(px(16.))
            .bg(paint.surface_tonal)
            .child(sized("task_alt", 48.).mb(px(8.)).text_color(paint.primary))
            .child(title("approvals.inbox.noPending", 22., 28.).text_color(paint.on_surface))
            .child(
                div()
                    .text_size(px(16.))
                    .line_height(px(24.))
                    .child(cx.text("approvals.inbox.pendingHint")),
            )
    } else {
        nothing
            .gap(px(14.))
            .child(title("approvals.empty.title", 18., 24.))
            .child(quiet(cx.text("approvals.empty.body"), cx))
    };
    nothing.named("no-requests")
}

#[derive(Debug, PartialEq)]
struct Sums {
    count: usize,
    pending: usize,
    overdue: usize,
    resolved: usize,
    /// How long those that are over took on average.
    minutes: Option<i64>,
}
fn sums(items: &[HubItem], now: i64) -> Sums {
    let pending = items.iter().filter(|item| item.status == "pending");
    let took: Vec<_> = items
        .iter()
        .filter_map(|item| Some(item.completed_at? - item.created_at))
        .filter(|took| *took >= 0)
        .collect();
    let average = |took: &[i64]| took.iter().sum::<i64>() as f64 / took.len() as f64 / 60_000.;
    Sums {
        count: items.len(),
        pending: pending.clone().count(),
        overdue: pending
            .filter(|item| item.due_at.is_some_and(|due| due < now))
            .count(),
        resolved: took.len(),
        minutes: (!took.is_empty()).then(|| average(&took).round() as i64),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_list_is_summed_up() {
        let item = |status: &str, due_at, completed_at| HubItem {
            status: status.into(),
            created_at: 60_000,
            due_at,
            completed_at,
            ..Default::default()
        };
        let items = [
            item("pending", Some(70_000), None),
            item("pending", Some(200_000), None),
            item("approved", Some(1), Some(180_000)),
            item("declined", None, Some(210_000)),
            // A clock that went back says nothing about how long it took.
            item("withdrawn", None, Some(0)),
        ];
        let told = Sums {
            count: 5,
            pending: 2,
            overdue: 1,
            resolved: 2,
            minutes: Some(2),
        };
        assert_eq!(sums(&items, 100_000), told);
        assert_eq!(sums(&items[..2], 0).minutes, None);
    }
}
