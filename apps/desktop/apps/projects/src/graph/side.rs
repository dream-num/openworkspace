//! What is known about one connection: its ties, the evidence and when its people are booked.

use super::{Graph, SOME, Shown};
use crate::{
    bits::{assistant, on_day, plain_day, small, tool, way, whose},
    goal::role_text,
    map::icon,
    relations::{Group, Path, overlap},
};
use gpui::{
    AnyElement, App, Context, Div, Entity, FontWeight, IntoElement, Render, SharedString,
    Subscription, Window, div, prelude::*, px,
};
use gpui_component::{WindowExt, scroll::ScrollableElement};
use ows_ui::{
    MEDIUM, Named, Paints, Sides, When, Words, Workspace,
    beside::ask,
    cut::cut,
    open,
    parts::{
        Pressed, Worded, bare, column, glyph, icon_button, quiet, row, sized, small_button, symbol,
    },
    pick::choice_button,
    pieces::star,
};
use std::collections::HashMap;

impl Graph {
    fn draw_booking(&self, group: &Group, cx: &mut Context<Self>) -> Option<Div> {
        if group.item().category != "booking" || !group.shared {
            return None;
        }
        let name = group.item().project.title.clone();
        let choices = [
            (0, "projects.graph.actual"),
            (-60, "projects.graph.earlier"),
            (60, "projects.graph.later"),
        ];
        let choices = choices
            .map(|(minutes, label)| (minutes, cx.text(label)))
            .to_vec();
        let this = cx.entity().downgrade();
        let choose = choice_button(
            "graph-shift",
            &self.minutes,
            choices,
            move |minutes: i64, _, cx| {
                let _ = this.update(cx, |this, cx| {
                    this.minutes = minutes;
                    cx.notify();
                });
            },
        );
        let said = match overlap(&group.rows, self.minutes) {
            Some((start, end)) => cx.text_with(
                "projects.graph.overlap",
                &[
                    ("start", on_day(start, cx).into()),
                    ("end", on_day(end, cx).into()),
                ],
            ),
            None => cx.text("projects.graph.separate"),
        };
        Some(
            column()
                .gap(px(6.))
                .text_size(px(13.))
                .child(quiet(
                    cx.text_with("projects.graph.simulate", &[("name", name.into())]),
                    cx,
                ))
                .child(row().child(choose))
                .says(said),
        )
    }
    fn draw_ties(&self, group: &Group, shown: &Shown, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let own = &group.item().key;
        let known = shown
            .all
            .iter()
            .map(|group| (group.item().key.as_str(), group.item()));
        let known = known.collect::<HashMap<_, _>>();
        let related = shown.ties.iter().filter_map(|tie| {
            let (other, arrow) = if tie.from == *own {
                (&tie.to, "\u{2192}")
            } else if tie.to == *own {
                (&tie.from, "\u{2190}")
            } else {
                return None;
            };
            Some((tie, *known.get(other.as_str())?, arrow))
        });
        let related = related.collect::<Vec<_>>();
        if related.is_empty() {
            return vec![];
        }
        let paint = cx.paint();
        let head = cx.text_with("projects.graph.cross", &[("count", related.len().into())]);
        let mut parts = vec![];
        for (tie, path, arrow) in related.iter().take(self.limit) {
            let key = path.key.clone();
            let kind = cx.text(&format!("projects.graph.{}", tie.kind));
            let evidence = tie.evidence.clone().map(|to| {
                let words = cx.text_with(
                    "projects.graph.linkEvidence",
                    &[("name", path.title.clone().into())],
                );
                let id =
                    SharedString::from(format!("evidence {} {} {}", tie.from, tie.to, tie.kind));
                icon_button(id, "open_in_new", words)
                    .text_color(paint.primary)
                    .on_click(move |_, window, cx| open(to.clone(), window, cx))
            });
            let quote = tie.quote.clone().filter(|quote| *quote != path.title);
            let title = match &path.person {
                Some(id) => whose("tied", (id, &path.title), None, 20., cx),
                None => div()
                    .truncate()
                    .text_color(paint.primary)
                    .font_weight(MEDIUM)
                    .child(cut(path.title.clone()))
                    .into_any_element(),
            };
            let line = column()
                .id(SharedString::from(format!(
                    "tie {} {} {}",
                    tie.from, tie.to, tie.kind
                )))
                .aria_label(format!("{kind} {}", path.title))
                .relative()
                .flex_1()
                .min_w_0()
                .gap(px(3.))
                .px(px(10.))
                .py(px(6.))
                .rounded(px(10.))
                .pressed(paint.focus_ring)
                .hover(|line| line.bg(paint.primary_container))
                .on_click(cx.listener(move |this, _, _, cx| this.choose(key.clone(), cx)))
                .child(small(format!("{arrow} {kind}"), false, cx))
                .child(title)
                .named(format!("tie {}", path.title));
            let quote = quote.map(|quote| {
                div()
                    .p(px(6.))
                    .text_size(px(12.))
                    .child(format!("\u{201c}{quote}\u{201d}"))
            });
            parts.push(
                column()
                    .border_b_1()
                    .border_color(paint.outline_variant)
                    .child(row().child(line).children(evidence))
                    .children(quote)
                    .into_any_element(),
            );
        }
        if related.len() > self.limit {
            parts.push(
                tool("more-ties", "", cx.text("projects.graph.next"), cx)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.limit += SOME;
                        cx.notify();
                    }))
                    .named("more-ties")
                    .into_any_element(),
            );
        }
        let list = column()
            .max_h(px(220.))
            .overflow_y_scrollbar()
            .children(parts);
        vec![title(head).into_any_element(), list.into_any_element()]
    }
    pub(super) fn draw_evidence(
        &self,
        group: &Group,
        shown: &Shown,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let paint = cx.paint();
        let item = group.item();
        let words = match (group.different, group.shared) {
            (true, _) => Some("projects.graph.diff"),
            (_, true) => Some("projects.graph.same"),
            _ => None,
        };
        let asks = Workspace::of(cx).has("copilot").then(|| {
            let mut words = cx
                .text_with(
                    "projects.graph.why",
                    &[("title", item.title.clone().into())],
                )
                .to_string();
            if self.days > 0 {
                let since = on_day(self.since(cx), cx);
                let since = cx.text_with("projects.graph.since", &[("when", since.into())]);
                words = format!("{words} {since}");
            }
            bare(small_button("ask-connection"), cx)
                .h(px(34.))
                .px(px(14.))
                .rounded_full()
                .bg(paint.primary_container)
                .child(star(16.))
                .worded(cx.text("projects.graph.ask"))
                .on_click(move |_, window, cx| {
                    ask(assistant(words.as_str()), window, cx);
                })
                .named("ask-connection")
        });
        let proofs = group
            .rows
            .iter()
            .enumerate()
            .map(|(at, row)| draw_proof(at, row, cx));
        let proofs = proofs.collect::<Vec<_>>();
        // Looked at from a tie, and not among what is shown: the way back is above it.
        let back = self.aside.is_some().then(|| {
            tool("graph-back", "", cx.text("projects.graph.back"), cx)
                .on_click(cx.listener(|this, _, _, cx| {
                    this.aside = None;
                    cx.notify();
                }))
                .named("graph-back")
        });
        let name = match &item.person {
            Some(id) => whose("person", (id, &item.title), None, 32., cx),
            None => div()
                .text_size(px(19.))
                .line_height(px(28.))
                .font_weight(FontWeight::BOLD)
                .says(item.title.clone())
                .into_any_element(),
        };
        column()
            .relative()
            .w_full()
            .gap(px(8.))
            .child(
                row()
                    .gap(px(10.))
                    .text_size(px(13.))
                    .text_color(paint.primary)
                    .child(sized(icon(item.category), 18.))
                    .says(cx.text(&format!("projects.graph.{}", item.category))),
            )
            .children(back.map(|back| row().child(back)))
            .child(name)
            .children(words.map(|words| {
                div()
                    .text_size(px(13.))
                    .text_color(paint.primary)
                    .says(cx.text(words))
            }))
            .children(self.draw_booking(group, cx))
            .children(self.draw_ties(group, shown, cx))
            .child(title(cx.text("projects.graph.record")))
            .children(proofs)
            .children(asks.map(|asks| row().mt(px(8.)).child(asks)))
            .named("evidence")
            .into_any_element()
    }
}

fn title(words: SharedString) -> Div {
    div()
        .mt(px(12.))
        .text_size(px(13.))
        .font_weight(MEDIUM)
        .says(words)
}
/// What one project's record says of the thing.
fn draw_proof(at: usize, row_of: &Path, cx: &App) -> AnyElement {
    let paint = cx.paint();
    let version = (row_of.category == "file").then(|| match &row_of.version {
        Some(version) => cx.text_with(
            "projects.graph.pin",
            &[("revision", version.clone().into())],
        ),
        None => cx.text("projects.graph.latest"),
    });
    let time = row_of.start.map(|start| match row_of.end {
        Some(end) => cx.clock().span(start, end),
        None => on_day(start, cx).to_string(),
    });
    let source = row_of.to.clone().map(|to| {
        let id = SharedString::from(format!("open-source {at}"));
        way(id, cx.text("projects.graph.open"), to, cx)
            .along()
            .items_center()
            .gap(px(7.))
            .py(px(7.))
            .font_weight(MEDIUM)
            .child(glyph("open_in_new").size(px(16.)))
            .named(format!("open source {at}"))
    });
    let added = on_day(row_of.added, cx);
    let added = cx.text_with("projects.graph.date", &[("when", added.into())]);
    let role = row_of.role.as_ref().map(|role| role_text(role, cx));
    let state = row_of.status.as_ref();
    let state = state.map(|state| cx.text(&format!("projects.approval.state.{state}")));
    let note = row_of.note.clone().map(|note| match row_of.category {
        "milestone" => plain_day(&note, cx),
        _ => note,
    });
    let note = note.map(|note| div().line_clamp(6).text_ellipsis().says(note));
    let project = div()
        .min_w_0()
        .truncate()
        .font_weight(FontWeight::BOLD)
        .child(cut(row_of.project.title.clone()));
    column()
        .items_to_start()
        .gap(px(5.))
        .py(px(12.))
        .border_t_1()
        .border_color(paint.outline_variant)
        .text_size(px(13.))
        .child(
            row()
                .max_w_full()
                .gap(px(10.))
                .child(symbol("folder_special").size(px(16.)))
                .child(project),
        )
        .children(role)
        .children(state)
        .children(version)
        .children(note)
        .children(time)
        .child(small(added, false, cx))
        .children(source)
        .into_any_element()
}

/// What is known of the chosen one, in a dialog.
struct Known {
    graph: Entity<Graph>,
    _heard: Subscription,
}
impl Render for Known {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.graph.update(cx, |graph, cx| {
            let shown = graph.shown(cx);
            let chosen = graph.chosen(&shown).cloned();
            column().children(chosen.map(|group| graph.draw_evidence(&group, &shown, cx)))
        })
    }
}
pub(super) fn show(graph: Entity<Graph>, window: &mut Window, cx: &mut App) {
    let known = cx.new(|cx| Known {
        _heard: cx.observe(&graph, |_, _, cx| cx.notify()),
        graph: graph.clone(),
    });
    // The dialog is drawn after this, as what opens it is being changed now.
    window.defer(cx, move |window, cx| {
        window.open_dialog(cx, move |dialog, window, _| {
            let graph = graph.clone();
            let room = f32::from(ows_ui::frame::inner(window).size.height);
            dialog
                .w(px(440.))
                .child(
                    div()
                        .relative()
                        .child(
                            div()
                                .max_h(px(room * 0.8))
                                .overflow_y_scrollbar()
                                .child(known.clone()),
                        )
                        .named("evidence-over"),
                )
                .on_close(move |_, _, cx| {
                    graph.update(cx, |graph, cx| {
                        graph.aside = None;
                        cx.notify();
                    });
                })
        });
    });
}
