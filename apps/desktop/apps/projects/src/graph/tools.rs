use super::{FOLDED, Graph, Shown};
use crate::{
    bits::{pill, pills, plain_chip, tool, whose},
    map::{self, FEW, Mode},
    relations::CATEGORIES,
};
use gpui::{AnyElement, App, Context, Div, FontWeight, SharedString, div, prelude::*, px};
use gpui_component::{Selectable, scroll::ScrollableElement};
use ows_ui::{
    Loaded, MEDIUM, Named, Paints, Sides, Words,
    cut::cut,
    parts::{Pressed, column, failed, quiet, row, symbol, waiting_rows},
    pick::choice_button,
    pieces::finder,
};

impl Graph {
    /// How it is seen, what one looks for in it, and another project beside it.
    pub(super) fn draw_tools(&self, shown: &Shown, cx: &mut Context<Self>) -> Div {
        let paint = cx.paint();
        let views = [
            (false, "graph-map", "projects.graph.map"),
            (true, "graph-list", "projects.graph.list"),
        ];
        let views = views.map(|(list, id, label)| {
            pill(id, self.list == list, cx)
                .aria_label(cx.text(label))
                .h(px(32.))
                .px(px(14.))
                .text_size(px(13.))
                .says(cx.text(label))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.list = list;
                    cx.notify();
                }))
                .named(id)
        });
        let is_wanted = !self.find.read(cx).value().is_empty();
        let has_many = self.own.paths.len() > FEW || is_wanted || shown.groups.len() > FEW;
        let is_small = self.room > 0. && self.room <= map::COLUMN;
        let find = has_many.then(|| {
            let find = finder(&self.find, cx).cleanable(true).rounded_full();
            let find = if is_small {
                find.w_full()
            } else {
                find.w(px(210.))
            };
            let field = div().relative().child(find);
            field
                .when(is_small, |field| field.w_full())
                .named("find-connection")
        });
        let compare = match &self.other {
            None => row().child(
                tool(
                    "compare-projects",
                    "folder_special",
                    cx.text("projects.graph.discover"),
                    cx,
                )
                .h(px(36.))
                .px(px(14.))
                .rounded_full()
                .border_1()
                .border_color(paint.outline_variant)
                .on_click(cx.listener(|this, _, _, cx| this.offer(cx)))
                .named("compare-projects"),
            ),
            Some(other) => {
                let own = self.goal.read(cx).ready();
                let other = other.project.ready().map(|other| other.0.clone());
                let names = own.into_iter().chain(other).map(|project| {
                    let is_archived = project.state == "archived";
                    row()
                        .min_w_0()
                        .gap(px(6.))
                        .px(px(10.))
                        .py(px(4.))
                        .rounded(px(9.))
                        .bg(paint.primary_container)
                        .text_color(paint.primary)
                        .child(div().min_w_0().truncate().child(cut(project.title.clone())))
                        .children(is_archived.then(|| plain_chip(cx.text("projects.archived"), cx)))
                });
                let stop = tool(
                    "stop-comparing",
                    "close",
                    cx.text("projects.graph.remove"),
                    cx,
                );
                let stop = stop.on_click(cx.listener(|this, _, _, cx| this.compare(None, cx)));
                row()
                    .min_w_0()
                    .flex_wrap()
                    .gap(px(10.))
                    .children(names)
                    .child(stop.named("stop-comparing"))
            }
        };
        let line = row()
            .flex_wrap()
            .gap(px(if is_small { 8. } else { 10. }))
            .child(pills(cx).children(views));
        if is_small {
            // What one looks for has a line of its own, below how it is seen and what is beside it.
            let is_two = self.other.is_some();
            let line = line.when(!is_two, |line| line.child(div().flex_1()));
            return line.child(compare).children(find);
        }
        let is_two = self.other.is_some();
        line.children(find)
            .when(!is_two, |line| line.child(div().flex_1()))
            .child(compare)
    }
    /// Shows everything again, where the search and the filters leave nothing.
    pub(super) fn draw_clear(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let is_narrowed = self.count(cx) > 0 || self.common;
        let is_narrowed = is_narrowed || !self.find.read(cx).value().is_empty();
        is_narrowed.then(|| {
            tool("graph-clear", "", cx.text("projects.graph.clear"), cx)
                .on_click(cx.listener(|this, _, window, cx| {
                    (this.category, this.kind, this.days) = ("", "", 0);
                    (this.common, this.page) = (false, 0);
                    this.find
                        .update(cx, |find, cx| find.set_value("", window, cx));
                    this.arrange(cx);
                }))
                .named("graph-clear")
                .into_any_element()
        })
    }
    /// How many of the filters are set.
    fn count(&self, cx: &App) -> usize {
        let kind = self.shown(cx).kinds.contains(&self.kind);
        let set = [!self.category.is_empty(), self.days > 0, kind];
        set.into_iter().filter(|one| *one).count()
    }
    pub(super) fn draw_filters(&self, shown: &Shown, cx: &mut Context<Self>) -> Div {
        let choose = |id: &'static str,
                      value: &'static str,
                      all: Vec<(&'static str, SharedString)>,
                      put: fn(&mut Self, &'static str),
                      cx: &mut Context<Self>| {
            let this = cx.entity().downgrade();
            choice_button(id, &value, all, move |value: &'static str, _, cx| {
                let _ = this.update(cx, |this, cx| {
                    put(this, value);
                    this.page = 0;
                    this.arrange(cx);
                });
            })
        };
        let words = |id: &str| cx.text(&format!("projects.graph.{id}"));
        let mut categories = vec![("", cx.text("projects.graph.all"))];
        categories.extend(CATEGORIES.map(|(id, _, _)| (id, words(id))));
        let mut kinds = vec![("", cx.text("projects.graph.types"))];
        kinds.extend(shown.kinds.iter().map(|id| (*id, words(id))));
        let times = [
            (0, "projects.graph.allTime"),
            (7, "projects.graph.week"),
            (30, "projects.graph.month"),
        ];
        let times = times.map(|(days, label)| (days, cx.text(label))).to_vec();
        let this = cx.entity().downgrade();
        let time = choice_button("graph-time", &self.days, times, move |days: i64, _, cx| {
            let _ = this.update(cx, |this, cx| {
                (this.days, this.page) = (days, 0);
                this.arrange(cx);
            });
        });
        let modes = [
            (Mode::Overview, "mode-overview", "projects.graph.overview"),
            (Mode::Focus, "mode-focus", "projects.graph.focus"),
            (Mode::Every, "mode-every", "projects.graph.every"),
        ];
        let modes = modes.map(|(mode, id, label)| {
            pill(id, self.mode == mode, cx)
                .aria_label(cx.text(label))
                .h(px(32.))
                .px(px(14.))
                .text_size(px(13.))
                .says(cx.text(label))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.mode = mode;
                    this.arrange(cx);
                }))
                .named(id)
        });
        let modes = (!self.list && !shown.kinds.is_empty()).then(|| pills(cx).children(modes));
        let kind = if shown.kinds.contains(&self.kind) {
            self.kind
        } else {
            ""
        };
        let kinds = (!shown.kinds.is_empty()).then(|| {
            let put = |this: &mut Self, kind| (this.kind, this.mode) = (kind, Mode::Every);
            choose("graph-kind", kind, kinds, put, cx)
        });
        let common = self.other.is_some().then(|| {
            let sign = if self.common { "check" } else { "" };
            let on = self.common;
            tool("graph-common", sign, cx.text("projects.graph.common"), cx)
                .rounded_full()
                .border_1()
                .border_color(cx.paint().outline_variant)
                .selected(on)
                .on_click(cx.listener(|this, _, _, cx| {
                    (this.common, this.page) = (!this.common, 0);
                    this.arrange(cx);
                }))
                .named("graph-common")
        });
        let is_folded = self.room > 0. && self.room <= FOLDED;
        let fold = is_folded.then(|| {
            let count = Some(self.count(cx)).filter(|count| *count > 0);
            tool(
                "graph-filters",
                "tune",
                cx.text("projects.graph.filters"),
                cx,
            )
            .rounded_full()
            .border_1()
            .border_color(cx.paint().outline_variant)
            .children(count.map(|count| count.to_string()))
            .on_click(cx.listener(|this, _, _, cx| {
                this.filters = !this.filters;
                cx.notify();
            }))
            .named("graph-filters")
        });
        let count = [("count", shown.groups.len().into())];
        let mut said = cx.text_with("projects.graph.count", &count).to_string();
        if self.lines > 0 {
            let count = [("count", self.lines.into())];
            let ties = cx.text_with("projects.graph.edgeCount", &count);
            said = format!("{said} \u{b7} {ties}");
        }
        let put = |this: &mut Self, category| this.category = category;
        let all = (!is_folded || self.filters).then(|| {
            row()
                .flex_wrap()
                .gap(px(8.))
                .when(is_folded, |all| all.w_full())
                .child(choose("graph-category", self.category, categories, put, cx))
                .child(time)
                .children(modes)
                .children(kinds)
        });
        let said = quiet(said, cx).text_size(px(if is_folded { 12. } else { 13. }));
        let line = row()
            .flex_wrap()
            .gap(px(if is_folded { 6. } else { 10. }))
            .children(fold)
            .children(common);
        if is_folded {
            return line.child(div().flex_1()).child(said).children(all);
        }
        line.children(all).child(div().flex_1()).child(said)
    }
    /// How many connections of each sort there are, where the map would only show a tangle.
    pub(super) fn draw_bundles(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if self.list || self.bundles.is_empty() {
            return None;
        }
        let paint = cx.paint();
        let all = self.bundles.iter().map(|one| {
            let words = |id: &str| cx.text(&format!("projects.graph.{id}"));
            let count = cx.text_with("projects.graph.edgeCount", &[("count", one.count.into())]);
            let id = SharedString::from(format!("{} {} {}", one.from, one.kind, one.to));
            let kind = one.kind;
            let called = format!(
                "{} {} {} {count}",
                words(one.from),
                words(kind),
                words(one.to)
            );
            row()
                .id(id.clone())
                .aria_label(called)
                .relative()
                .flex_none()
                .gap(px(6.))
                .px(px(12.))
                .py(px(6.))
                .rounded(px(18.))
                .bg(paint.surface_tonal)
                .text_color(paint.primary)
                .text_size(px(13.))
                .font_weight(MEDIUM)
                .pressed(paint.focus_ring)
                .hover(|one| one.bg(paint.primary_container))
                .on_click(cx.listener(move |this, _, _, cx| {
                    (this.kind, this.mode) = (kind, Mode::Every);
                    this.arrange(cx);
                }))
                .child(words(one.from))
                .child(
                    div()
                        .text_color(paint.on_surface_variant)
                        .child(words(kind)),
                )
                .child(words(one.to))
                .child(div().ms(px(6.)).says(count))
                .named(format!("sum {id}"))
        });
        let all = all.collect::<Vec<_>>();
        Some(
            row()
                .id("bundles")
                .gap(px(8.))
                .in_order()
                .overflow_x_scroll()
                .children(all)
                .into_any_element(),
        )
    }
    pub(super) fn draw_offers(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let offers = match self.offers.as_ref()? {
            Loaded::Waiting => return Some(waiting_rows(3).into_any_element()),
            Loaded::Failed(error) => {
                let again = cx.listener(|this, _, _, cx| {
                    this.offers = None;
                    this.offer(cx);
                });
                return Some(failed(error, again, cx).into_any_element());
            }
            Loaded::Ready(offers) if offers.is_empty() => {
                let words = quiet(cx.text("projects.graph.none"), cx);
                return Some(tonal(cx).child(words).into_any_element());
            }
            Loaded::Ready(offers) => offers.clone(),
        };
        let full = (offers.len() == 200).then(|| quiet(cx.text("projects.graph.limit"), cx));
        let lines = offers.iter().map(|offer| {
            let id = offer.id.clone();
            let reasons = offer.reasons.iter().flatten();
            let reasons =
                reasons.map(|reason| cx.text(&format!("projects.graph.{reason}")).to_string());
            let reasons = reasons.collect::<Vec<_>>().join(" \u{b7} ");
            let owner = offer.owner.clone().map(|name| {
                let id = offer.owner_id.as_deref().unwrap_or_default();
                let at = SharedString::from(format!("owner {}", offer.id));
                whose(at, (id, &name), None, 20., cx)
            });
            row()
                .flex_wrap()
                .min_h(px(40.))
                .gap(px(10.))
                .child(symbol("folder_special").size(px(18.)))
                .child(
                    div()
                        .max_w_full()
                        .font_weight(FontWeight::BOLD)
                        .says(offer.title.clone()),
                )
                .children(
                    (offer.state == "archived")
                        .then(|| plain_chip(cx.text("projects.archived"), cx)),
                )
                .children(owner)
                .child(quiet(reasons, cx).text_size(px(13.)).flex_1())
                .child({
                    let button = SharedString::from(format!("compare {id}"));
                    tool(button, "", cx.text("projects.graph.add"), cx)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.compare(Some(id.clone()), cx);
                        }))
                        .named(format!("compare with {}", offer.title))
                })
        });
        Some(
            tonal(cx)
                .relative()
                .child(
                    column()
                        .max_h(px(184.))
                        .overflow_y_scrollbar()
                        .children(full)
                        .children(lines.collect::<Vec<_>>()),
                )
                .named("offers")
                .into_any_element(),
        )
    }
}

fn tonal(cx: &App) -> Div {
    column()
        .px(px(16.))
        .py(px(8.))
        .rounded(px(16.))
        .bg(cx.paint().surface_tonal)
}
