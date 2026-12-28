//! What became of a sent message, for each of its recipients, or why nobody knows.

use crate::known::Delivered;
use crate::told::full_time;
use gpui::{App, Div, HighlightStyle, StyledText, div, prelude::*, px};
use ows_api::mail::DeliveryGetOutput;
use ows_ui::{
    Answer, MEDIUM, Named, Paints, When, Words,
    parts::{column, quiet, row},
};

pub fn draw(answer: &Answer<DeliveryGetOutput>, cx: &App) -> Div {
    let paint = cx.paint();
    let answer = match answer {
        Ok(answer) => answer,
        Err(error) => {
            return div()
                .pt(px(8.))
                .child(quiet(cx.problem(error), cx))
                .named("delivery-problem");
        }
    };
    if !answer.available {
        // One text, so that a long reason goes on in the next line.
        let known = cx.text("mail.web.deliveryUnavailable");
        let text = format!("{known} {}", answer.reason.as_deref().unwrap_or_default());
        let why = HighlightStyle::color(paint.on_surface_muted);
        let why = [(known.len()..text.len(), why)];
        return div()
            .pt(px(8.))
            .child(quiet("", cx).child(StyledText::new(text).with_highlights(why)))
            .named("no-delivery");
    }
    let lines = answer.recipients.iter().map(|one| {
        let ink = match one.status.as_str() {
            "bounced" => paint.error,
            "queued" | "retrying" => paint.warning,
            _ => paint.on_surface_variant,
        };
        let known = [
            "queued",
            "retrying",
            "delivered",
            "accepted",
            "bounced",
            "unavailable",
        ];
        let status = match known.iter().find(|known| **known == one.status) {
            Some(known) => cx.text(&format!("mail.delivery.{known}")),
            None => one.status.clone().into(),
        };
        let muted = |words: String| quiet(words, cx).text_color(paint.on_surface_muted);
        column()
            .child(
                row()
                    .flex_wrap()
                    .gap_x(px(8.))
                    .child(quiet(one.recipient.clone(), cx))
                    .child(quiet(status, cx).font_weight(MEDIUM).text_color(ink))
                    .child(muted(detail(one, cx))),
            )
            .children(one.reason.clone().map(muted))
            .named(format!("delivery {} {}", one.recipient, one.status))
    });
    column()
        .gap(px(2.))
        .pt(px(8.))
        .child(
            quiet(cx.text("mail.read.delivery"), cx)
                .font_weight(MEDIUM)
                .pb(px(2.)),
        )
        .children(lines.collect::<Vec<_>>())
}

/// When it last changed, and what more is known: answers, tries, the next one, and who answered.
fn detail(one: &Delivered, cx: &App) -> String {
    let mut out = vec![full_time(one.at, cx.clock())];
    let count = |id: &str, many: i64| cx.text_with(id, &[("count", many.into())]).to_string();
    if one.attempts > 1 {
        out.push(count("mail.read.answers", one.attempts));
    }
    if let Some(tries) = one.tries.filter(|tries| *tries > 0) {
        out.push(count("mail.read.tries", tries));
    }
    if let Some(next) = one.next_at {
        let given = [("time", full_time(next, cx.clock()).into())];
        out.push(cx.text_with("mail.read.nextTry", &given).to_string());
    }
    if let Some(host) = one.host.as_ref().filter(|_| one.status != "delivered") {
        out.push(
            cx.text_with("mail.read.answeredBy", &[("host", host.into())])
                .to_string(),
        );
    }
    out.join(" \u{b7} ")
}
