//! What the checks found, each with the way to mend it and to the step it is about.

use super::{
    Editor,
    form::{heading, hint, lead, link},
};
use crate::model::tree::walk;
use gpui::{Context, Div, div, prelude::*, px};
use ows_ui::{
    Named, Paints, Sides, Words,
    parts::{column, row},
};

impl Editor {
    pub(super) fn checks_panel(&mut self, cx: &mut Context<Self>) -> Div {
        let paint = cx.paint();
        let title = cx.text("flows.editor.checks");
        let panel = column()
            .w_full()
            .gap(px(8.))
            .p(px(16.))
            .child(heading(title));
        let Some(findings) = self.findings.clone() else {
            return column()
                .p(px(16.))
                .child(lead(cx.text("flows.editor.checking"), cx));
        };
        if findings.is_empty() {
            return panel.child(lead(cx.text("flows.checks.none"), cx));
        }
        let mut cards = vec![];
        for (at, finding) in findings.iter().enumerate() {
            let (label, line, ink) = match finding.error {
                true => ("flows.checks.error", paint.error, paint.on_error_container),
                false => (
                    "flows.checks.warning",
                    paint.on_surface_muted,
                    paint.on_surface,
                ),
            };
            let card = self.card_of(finding);
            let name = card.as_deref().map(|pointer| {
                let nodes = walk(&self.nodes);
                let node = nodes.iter().find(|node| node.pointer == pointer);
                node.map_or_else(
                    || cx.text("flows.chart.starter"),
                    |node| node.name.clone().into(),
                )
            });
            let go = card.zip(name).map(|(pointer, name)| {
                let id = format!("go-to {at}");
                let label = cx.text_with("flows.checks.goTo", &[("name", name.into())]);
                let button = link(id.clone(), "", label, cx).h(px(27.));
                let button = button.on_click(cx.listener(move |this, _, window, cx| {
                    this.reveal(&pointer, window, cx);
                }));
                row().child(button.named(id))
            });
            let kind = cx.text(label).to_uppercase();
            let kind = hint(kind, cx);
            let message = div().text_color(ink).says(finding.message.clone());
            cards.push(
                row()
                    .w_full()
                    .items_stretch()
                    .rounded(px(4.))
                    .overflow_hidden()
                    .bg(paint.surface_tonal)
                    .child(div().flex_none().w(px(4.)).bg(line))
                    .child(
                        column()
                            .flex_1()
                            .min_w_0()
                            .gap(px(2.))
                            .px(px(12.))
                            .pt(px(10.))
                            .pb(px(8.))
                            .child(kind)
                            .child(message)
                            .child(hint(finding.fix.clone(), cx))
                            .children(go),
                    ),
            );
        }
        panel.child(column().w_full().mt(px(8.)).gap(px(24.)).children(cards))
    }
}
