//! The settings of the step that is chosen in the chart: what it is called and whom it asks, or the ways a condition
//! leads.

use super::blank_condition;
use crate::{
    designer::{Designer, Kind, help, step},
    edit::{self, fresh, list, text},
};
use gpui::{Context, Div, FontWeight, SharedString, Window, div, prelude::*, px};
use gpui_component::{Disableable, button::ButtonVariants};
use ows_ui::{
    Named, Paints, Sides, Words,
    parts::{Worded, chip, column, field, glyph, icon_button, quiet, row, small_button},
};
use serde_json::json;

impl Designer {
    pub(super) fn draw_settings(
        &mut self,
        place: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        if text(&self.design, &format!("{place}/kind")) != "branch" {
            return self.draw_target(place, window, cx);
        }
        let label = self.line(&format!("{place}/label"), Kind::Text, "", window, cx);
        column()
            .gap(px(10.))
            .child(field(cx.text("approvals.detail.stepLabel"), label, cx))
            .child(help(cx.text("approvals.author.help.branch"), cx))
            .child(self.draw_branches(place, window, cx))
    }

    fn draw_branches(&mut self, place: &str, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let paint = cx.paint();
        let all = format!("{place}/branches");
        let count = list(&self.design, &all).len();
        let way = || {
            column()
                .gap(px(12.))
                .p(px(12.))
                .rounded(px(8.))
                .bg(paint.surface_tonal)
        };
        let strong = |words: SharedString| div().font_weight(FontWeight::BOLD).says(words);
        // The steps of a way are set in the chart; here they are only named.
        let steps = |this: &Self, path: &str, cx: &Context<Self>| {
            let steps = list(&this.design, path).iter().map(|node| {
                let label = this.node_label(path, node, cx);
                chip(
                    label,
                    paint.secondary_container,
                    paint.on_secondary_container,
                )
                .flex_shrink(1.)
                .min_w_0()
            });
            steps.collect::<Vec<_>>()
        };
        let ways = (0..count).map(|at| {
            let condition = self.draw_condition(&format!("{all}/{at}/when"), window, cx);
            let act = |name: &str, icon: &'static str, word: &str, cx: &Context<Self>| {
                let id = format!("{name} {all} {at}");
                icon_button(SharedString::from(id), icon, cx.text(word))
            };
            let swap = |name: &str, icon, word: &str, to: Option<usize>, cx: &mut Context<Self>| {
                let list = all.clone();
                act(name, icon, word, cx)
                    .disabled(to.is_none_or(|to| to >= count))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if let Some(to) = to {
                            this.change(cx, |design| edit::list_mut(design, &list).swap(at, to));
                        }
                    }))
            };
            let gone = all.clone();
            let remove = (count > 1).then(|| {
                act("remove", "delete", "approvals.action.remove", cx).on_click(cx.listener(
                    move |this, _, _, cx| {
                        this.change(cx, |design| drop(edit::list_mut(design, &gone).remove(at)));
                    },
                ))
            });
            let moves = (count > 1).then(|| {
                let (up, down) = ("approvals.routing.up", "approvals.routing.down");
                [
                    swap("up", "arrow_upward", up, at.checked_sub(1), cx),
                    swap("down", "arrow_downward", down, Some(at + 1), cx),
                ]
            });
            let steps = steps(self, &format!("{all}/{at}/steps"), cx);
            way()
                .child(condition)
                .child(
                    row()
                        .min_h(px(28.))
                        .child(strong(cx.text("approvals.routing.then")).flex_1())
                        .children(remove),
                )
                .child(
                    row()
                        .flex_wrap()
                        .gap(px(10.))
                        .children(moves.into_iter().flatten())
                        .children(steps),
                )
        });
        let ways: Vec<_> = ways.collect();
        let to = all.clone();
        let another = row().child(
            small_button(SharedString::from(format!("another {place}")))
                .ghost()
                .icon(glyph("add"))
                .worded(cx.text("approvals.routing.another"))
                .text_color(paint.primary)
                .on_click(cx.listener(move |this, _, _, cx| {
                    let field = this.fields().first();
                    let field = field.map(|field| text(field, "/id").to_owned());
                    let when = blank_condition(&field.unwrap_or_default());
                    let label = cx.text("approvals.draft.branch");
                    let manager = json!({ "kind": "manager", "level": 1 });
                    let one = step(cx.text("approvals.draft.step"), "any_one", manager);
                    let branch = json!({
                        "id": fresh(), "label": label.as_ref(), "when": when, "steps": [one],
                    });
                    this.change(cx, |design| edit::list_mut(design, &to).push(branch));
                }))
                .named(format!("another {place}")),
        );
        let rest = steps(self, &format!("{place}/defaultSteps"), cx);
        let none = rest
            .is_empty()
            .then(|| quiet(cx.text("approvals.routing.skip"), cx).text_size(px(14.)));
        column().gap(px(10.)).children(ways).child(another).child(
            way()
                .child(strong(cx.text("approvals.routing.otherwise")))
                .children(none)
                .child(row().flex_wrap().gap(px(10.)).children(rest)),
        )
    }
}
