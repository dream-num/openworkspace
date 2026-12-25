//! Whether calls work from where this computer is, before anybody is called. The rules are in `ows_calls::network`, and
//! the page's part is `modules/meet/client/NetworkCheck.tsx`.

use super::Desk;
use gpui::{
    AnyElement, App, AppContext, Context, Div, FontWeight, Render, SharedString, Task, Window, div,
    prelude::*, px,
};
use gpui_component::Disableable;
use ows_api::rtc::{NetworkCheck as Check, NetworkCheckInput};
use ows_calls::network::{How, Item, Offered, Report, Ways};
use ows_ui::{
    Calls, Named, Paints, Words,
    cards::{Tone, state},
    fields::problem,
    parts::{Ask, column, glyph, quiet, row, small_button, switch, waiting_rows},
    pieces::{choice, group},
};

/// The check, which runs as soon as it is shown. Nothing is captured for it, and nobody is called.
pub struct NetworkCheck {
    report: Option<Report>,
    problem: Option<SharedString>,
    /// Raised by each run: what an earlier one finds is no longer of interest.
    turn: usize,
    busy: bool,
    looks: Option<Task<()>>,
}

/// What a workspace offers that is not there, for pictures of what the check says of it.
#[cfg(any(test, feature = "testing"))]
pub struct Pretended(pub Offered);
#[cfg(any(test, feature = "testing"))]
impl gpui::Global for Pretended {}

/// Shows the check in a dialog, from the lobby.
pub fn check(window: &mut Window, cx: &mut App) {
    let view = cx.new(NetworkCheck::new);
    Ask::new(cx.text("meet.network.title"), cx.text("meet.close"))
        .width(560.)
        .closes()
        .open(
            move |_, _| view.clone().into_any_element(),
            |_, _| true,
            window,
            cx,
        );
}

impl NetworkCheck {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let mut this = Self {
            report: None,
            problem: None,
            turn: 0,
            busy: false,
            looks: None,
        };
        this.run(cx);
        this
    }

    fn run(&mut self, cx: &mut Context<Self>) {
        self.turn += 1;
        (self.busy, self.problem, self.looks) = (true, None, None);
        let (turn, relay_only) = (self.turn, relays(cx));
        let policy = if relay_only { "relay" } else { "all" };
        let input = NetworkCheckInput {
            policy: Some(policy.into()),
        };
        #[cfg(any(test, feature = "testing"))]
        if let Some(pretended) = cx.try_global::<Pretended>() {
            let offered = pretended.0.clone();
            return self.look(offered, relay_only, cx);
        }
        cx.call::<Check>(input, move |this, answer, cx| {
            if this.turn != turn {
                return;
            }
            match answer {
                Ok(answer) => {
                    let offered = serde_json::to_value(&answer).and_then(serde_json::from_value);
                    this.look(offered.unwrap_or_default(), relay_only, cx);
                }
                Err(error) => {
                    (this.busy, this.problem) = (false, Some(cx.problem(&error)));
                }
            }
            cx.notify();
        });
        cx.notify();
    }

    /// Looks for the ways there are with what the workspace offers.
    fn look(&mut self, offered: Offered, relay_only: bool, cx: &mut Context<Self>) {
        let engine = super::library(cx);
        self.looks = Some(cx.spawn(async move |this, cx| {
            let ways = match &engine {
                Some(engine) => Ways::find(engine, &offered.ice_servers, relay_only).await,
                None => Ways::default(),
            };
            let _ = this.update(cx, |this, cx| {
                let report = Report::of(&offered, ways);
                if relay_only && !report.can_relay {
                    relay(false, cx);
                }
                (this.busy, this.report) = (false, Some(report));
                cx.notify();
            });
        }));
    }

    fn draw_item(item: &Item, cx: &App) -> AnyElement {
        let tone = match item.how {
            How::Ok => Tone::Good,
            How::Degraded => Tone::Look,
            How::Failed => Tone::Bad,
        };
        let how = item.how.name();
        let state = state(cx.text(&format!("meet.network.state.{how}")), tone, cx);
        let detail = item.detail.clone().map(SharedString::from);
        let detail = detail.unwrap_or_else(|| cx.text(&format!("meet.network.code.{}", item.code)));
        column()
            .py(px(12.))
            .gap(px(2.))
            .child(
                row()
                    .justify_between()
                    .gap(px(12.))
                    .child(
                        div()
                            .min_w_0()
                            .font_weight(FontWeight::MEDIUM)
                            .child(cx.text(&format!("meet.network.item.{}", item.id))),
                    )
                    .child(state),
            )
            .child(quiet(detail, cx))
            .named(format!("network {} {how}", item.id))
            .into_any_element()
    }

    /// The way through the relay alone, for a network that lets nothing else out.
    fn draw_relay(&self, can: bool, cx: &mut Context<Self>) -> AnyElement {
        let label = cx.text("meet.network.relayOnlyLabel");
        let control = switch("relay-only", cx)
            .checked(relays(cx) && can)
            .disabled(self.busy || !can)
            .accessibility_label(label.clone())
            .on_click(cx.listener(|this, on: &bool, _, cx| {
                relay(*on, cx);
                this.run(cx);
            }));
        let control = div().relative().named("relay-only").child(control);
        let why = (!can).then(|| cx.text("meet.network.relayOnlyDisabled"));
        choice(label, why, control, cx).into_any_element()
    }

    fn draw(&self, report: &Report, cx: &mut Context<Self>) -> Div {
        let mut lines: Vec<_> = report
            .items
            .iter()
            .map(|item| Self::draw_item(item, cx))
            .collect();
        lines.push(self.draw_relay(report.can_relay, cx));
        let ways = &report.ways;
        let given = [
            ("host", (ways.host as i64).into()),
            ("srflx", (ways.srflx as i64).into()),
            ("relay", (ways.relay as i64).into()),
            ("durationMs", (ways.took.as_millis() as i64).into()),
        ];
        column()
            .gap(px(8.))
            .child(group(None, lines, cx))
            .child(quiet(cx.text_with("meet.network.candidates", &given), cx).px(px(2.)))
            .named(format!("network {}", report.how().name()))
    }
}

/// Whether calls go through the relay alone. It holds for as long as the client runs: another network is another matter.
fn relays(cx: &mut App) -> bool {
    Desk::of(cx).read(cx).relay_only
}
fn relay(on: bool, cx: &mut App) {
    Desk::of(cx).update(cx, |desk, _| desk.relay_only = on);
}

impl Render for NetworkCheck {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let paint = cx.paint();
        let body = match &self.report {
            Some(report) => Some(self.draw(&report.clone(), cx)),
            None if self.busy => Some(column().child(waiting_rows(4))),
            None => None,
        };
        let says = self.busy.then(|| cx.text("meet.network.running"));
        let again = small_button("check-again")
            .icon(glyph("refresh").size(px(16.)))
            .label(cx.text("meet.network.rerun"))
            .disabled(self.busy)
            .on_click(cx.listener(|this, _, _, cx| this.run(cx)));
        column()
            .gap(px(12.))
            .children(self.problem.clone().map(|text| problem(text, cx)))
            .children(body)
            .child(
                row()
                    .gap(px(12.))
                    .child(div().relative().child(again.named("check-again")))
                    .children(says.map(|says| {
                        div()
                            .text_color(paint.on_surface_variant)
                            .child(says)
                            .named("network runs")
                    })),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, from_str};

    /// The names are put together from what was found, so no search of the code finds them.
    #[test]
    fn everything_that_can_be_found_has_words_in_both_languages() {
        let found = include_str!("../../../../calls/src/network.rs");
        let quoted = found.split('"').skip(1).step_by(2);
        let codes = quoted.filter(|word| {
            let kind = word.split_once('_').map(|(kind, _)| kind);
            matches!(kind, Some("media" | "direct" | "relay" | "webrtc"))
        });
        let codes: Vec<_> = codes.map(|code| format!("code.{code}")).collect();
        assert!(codes.len() > 12, "{codes:?}");
        let other = ["media", "direct", "relay"].map(|id| format!("item.{id}"));
        let hows = [How::Ok, How::Degraded, How::Failed].map(|how| format!("state.{}", how.name()));
        for id in codes.iter().chain(&other).chain(&hows) {
            for texts in [
                include_str!("../../texts/en.json"),
                include_str!("../../texts/zh-CN.json"),
            ] {
                let texts: Value = from_str(texts).unwrap();
                assert!(texts[format!("meet.network.{id}")].is_string(), "{id}");
            }
        }
    }
}
