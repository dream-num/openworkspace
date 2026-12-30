//! What everyone in a meeting sees of how it is led: the item of the agenda it is at, the agent that hosts it, whether an
//! agent hears the room, what the agent did, and what it asks its person first.

use super::{
    CallView,
    look::dark,
    panels::{Panel, told},
};
use crate::page::names::said;
use gpui::{
    AnyElement, App, Context, Div, InteractiveElement, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, div, prelude::*, px,
};
use ows_api::{
    Capability,
    meet::{PollCreate, PresentStart, agent_get::PendingItem},
};
use ows_ui::{
    Named, Sides, Words,
    parts::{column, row, symbol},
    people,
    when::length,
};

/// The most that is left of an item when its time is about to run out.
const SOON: i64 = 60;

/// Says that an agent hears what is said, and whether it is written down.
pub(super) fn who_hears(name: Option<&str>, notes: bool, cx: &App) -> SharedString {
    let given: Vec<_> = name.iter().map(|name| ("name", (*name).into())).collect();
    match (name, notes) {
        (Some(_), true) => cx.text_with("meet.hosting.listeningNotes", &given),
        (Some(_), false) => cx.text_with("meet.hosting.listening", &given),
        (None, true) => cx.text("meet.hosting.listeningNotesDefault"),
        (None, false) => cx.text("meet.hosting.listeningDefault"),
    }
}

/// What the agent asks for, in the words of a call.
fn asked(item: &PendingItem, cx: &App) -> SharedString {
    let kind = item.input.as_ref().and_then(|input| input.get("kind"));
    let quiz = kind.is_some_and(|kind| kind == "quiz");
    let act = match item.capability.as_str() {
        "rtc.call.end" => Some("end"),
        "rtc.call.update" => Some("settings"),
        "rtc.participant.remove" => Some("remove"),
        "rtc.participant.admit" => Some("admit"),
        "recording.recording.start" => Some("record"),
        "recording.recording.stop" => Some("recordStop"),
        PresentStart::ID => Some("present"),
        PollCreate::ID if quiz => Some("quiz"),
        PollCreate::ID => Some("poll"),
        _ => None,
    };
    let about = matches!(act, Some("remove" | "admit" | "present" | "poll" | "quiz"));
    match act.filter(|_| !about || item.target.is_some()) {
        Some(act) => {
            let target = item.target.clone().unwrap_or_default();
            let given = [("target", target.into())];
            cx.text_with(&format!("meet.hosting.ask.{act}"), &given)
        }
        None => {
            let named = format!("copilot.capability.{}", item.capability);
            let named = cx.language().text_if(&named);
            named.unwrap_or_else(|| item.message.clone().into())
        }
    }
}

impl CallView {
    /// The strips of how the meeting is led, the lasting ones in one row.
    pub(super) fn led(&self, cx: &mut Context<Self>) -> Vec<Div> {
        let lasting: Vec<_> = self
            .item(cx)
            .into_iter()
            .chain(self.hears(cx))
            .chain(self.hosted(cx))
            .collect();
        let lasting = (!lasting.is_empty()).then(|| {
            row()
                .flex_wrap()
                .justify_center()
                .gap(px(6.))
                .children(lasting)
        });
        let did = self.did(cx);
        lasting
            .into_iter()
            .chain(self.asks(cx))
            .chain(did)
            .collect()
    }

    fn pill(&self, cx: &App) -> Div {
        let paint = dark(cx);
        row()
            .min_h(px(32.))
            .max_w_full()
            .px(px(12.))
            .gap(px(8.))
            .rounded(px(8.))
            .bg(paint.surface_container_high)
            .text_color(paint.on_surface)
            .text_size(px(13.))
    }

    fn mark(&self, cx: &App) -> Div {
        let paint = dark(cx);
        super::stage::badge(cx.text("meet.hosting.mark"), &paint)
    }

    /// Where the meeting is in its agenda. A press opens it.
    fn item(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let agenda = self.panels.as_ref()?.agenda.read(cx);
        let now = agenda.pane()?.read(cx).now()?;
        let paint = dark(cx);
        let step = match now.at {
            Some((at, of)) => {
                let given = [("current", at.into()), ("total", of.into())];
                cx.text_with("meet.agenda.progress", &given)
            }
            None => cx.text("meet.agenda.phase.closing"),
        };
        let title: SharedString = match now.title {
            Some(title) => title.into(),
            None => cx.text("meet.agenda.closingTitle"),
        };
        let left = now.left.map(|left| {
            let id = if left < 0 {
                "meet.agenda.timeOver"
            } else {
                "meet.agenda.timeLeft"
            };
            let text = cx.text_with(id, &[("time", length(left.abs()).into())]);
            let ink = match left {
                ..0 => paint.error,
                0..=SOON => paint.warning,
                _ => paint.on_surface_variant,
            };
            div().flex_none().text_color(ink).says(text)
        });
        Some(
            self.pill(cx)
                .id("agenda-now")
                .relative()
                .cursor_pointer()
                .hover(|pill| pill.bg(paint.surface_hover))
                .child(symbol("assignment").size(px(16.)).flex_none())
                .child(
                    div()
                        .flex_none()
                        .text_color(paint.on_surface_variant)
                        .says(step),
                )
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .font_weight(ows_ui::MEDIUM)
                        .child(ows_ui::cut::cut(title)),
                )
                .children(left)
                .on_click(cx.listener(|view, _, window, cx| {
                    if view.opened() != Some(Panel::Agenda) {
                        view.show(Panel::Agenda, window, cx);
                    }
                }))
                .named("agenda-now")
                .into_any_element(),
        )
    }

    /// Whoever is heard by an agent knows it, and whether what they say is written down.
    fn hears(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let Some(panels) = &self.panels else {
            return vec![];
        };
        let hosting = panels.hosting.read(cx);
        let agent = hosting.agent.as_ref();
        let all = agent
            .iter()
            .flat_map(|agent| agent.listening.iter().flatten());
        let hosted = agent.and_then(|agent| Some(&agent.participant.as_ref()?.id));
        let pills = all.map(|ear| {
            let own = (hosted == Some(&ear.participant))
                .then(|| hosting.name(cx))
                .flatten();
            let name = self
                .room
                .read(cx)
                .name_of(&ear.participant)
                .or(ear.name.as_deref())
                .map(|name| said(name, cx));
            let hosts = own.is_some() && !hosting.is_held();
            let name = own.or(name);
            let text = match &name {
                // One pill says both of the same agent: that it hosts and that it listens.
                Some(name) if hosts => {
                    let text = if ear.notes {
                        "meet.hosting.listeningHostsNotes"
                    } else {
                        "meet.hosting.listeningHosts"
                    };
                    cx.text_with(text, &[("name", name.as_ref().into())])
                }
                _ => who_hears(name.as_deref(), ear.notes, cx),
            };
            let face = ear.face.as_ref().map(|face| people::Face {
                shape: face.shape.clone(),
                color: face.color.clone(),
                eyes: face.eyes.clone(),
            });
            self.pill(cx)
                .relative()
                .child(people::agent(
                    &ear.participant,
                    name.unwrap_or_default(),
                    face,
                    "working",
                    20.,
                ))
                .child(self.mark(cx))
                .child(div().min_w_0().says(text))
                .named(if ear.notes {
                    "agent-hears notes"
                } else {
                    "agent-hears"
                })
                .into_any_element()
        });
        pills.collect()
    }

    fn hosted(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let hosting = self.panels.as_ref()?.hosting.read(cx);
        if !hosting.is_there() || hosting.is_held() || hosting.listens() {
            return None;
        }
        let name = hosting.name(cx)?;
        let text = cx.text_with("meet.hosting.pill", &[("name", name.as_ref().into())]);
        let text = hosting.problem().unwrap_or(text);
        let hears = hosting.may_hear(cx).then(|| {
            self.action(
                "let-hear",
                "meet.hosting.letHear",
                cx,
                |view, window, cx| {
                    if let Some(panels) = &view.panels {
                        panels
                            .hosting
                            .update(cx, |hosting, cx| hosting.hear(window, cx));
                    }
                },
            )
        });
        Some(
            self.pill(cx)
                .relative()
                .child(self.mark(cx))
                .child(div().min_w_0().says(text))
                .children(hears)
                .named("agent-hosts")
                .into_any_element(),
        )
    }

    /// What the agent asks its person before it does it.
    fn asks(&self, cx: &mut Context<Self>) -> Vec<Div> {
        let Some(panels) = &self.panels else {
            return vec![];
        };
        let hosting = panels.hosting.read(cx);
        let name = hosting
            .name(cx)
            .unwrap_or_else(|| cx.text("meet.hosting.mark"));
        let title = cx.text_with(
            "meet.hosting.confirmTitle",
            &[("name", name.as_ref().into())],
        );
        let (busy, problem) = (hosting.is_busy(), hosting.problem());
        let pending: Vec<_> = hosting
            .pending()
            .iter()
            .map(|it| (it.id.clone(), asked(it, cx)))
            .collect();
        let paint = dark(cx);
        let panels = panels.hosting.clone();
        let asked = pending.into_iter().map(|(id, message)| {
            let whole = id.clone();
            let mut decide = |name: &'static str, text: &str, yes: bool| {
                let id = id.clone();
                self.choice(name, text, yes, cx, move |view, window, cx| {
                    let Some(panels) = &view.panels else { return };
                    let id = id.clone();
                    panels
                        .hosting
                        .update(cx, |hosting, cx| hosting.decide(id, yes, window, cx));
                })
            };
            let yes = decide("agent-may", "meet.hosting.confirmApprove", true);
            let no = decide("agent-may-not", "meet.hosting.confirmDecline", false);
            let question = column()
                .relative()
                .max_w(px(520.))
                .p(px(16.))
                .gap(px(8.))
                .rounded(px(8.))
                .bg(paint.surface_container_high)
                .text_color(paint.on_surface)
                .child(
                    row()
                        .gap(px(8.))
                        .child(self.mark(cx))
                        .child(div().font_weight(ows_ui::MEDIUM).says(title.clone())),
                )
                .child(div().says(message))
                .children(
                    problem
                        .clone()
                        .map(|problem| div().text_color(paint.error).says(problem)),
                )
                .child(
                    row()
                        .gap(px(8.))
                        .when(busy, |row| row.opacity(0.5))
                        .child(yes)
                        .child(no),
                );
            let question = match panels.read(cx).place(&whole) {
                Some(place) => place.watch(question),
                None => question,
            };
            // Several may be asked at once, and each has two answers of its own.
            let question = question.named("agent-asks");
            div().child(div().id(SharedString::from(whole)).child(question))
        });
        asked.collect()
    }

    /// What it did last, until the person has read it.
    fn did(&self, cx: &mut Context<Self>) -> Option<Div> {
        let hosting = self.panels.as_ref()?.hosting.read(cx);
        let text = told(hosting.news()?, cx);
        let read = self.action(
            "agent-did-read",
            "meet.hosting.dismiss",
            cx,
            |view, _, cx| {
                if let Some(panels) = &view.panels {
                    panels
                        .hosting
                        .update(cx, |hosting, cx| hosting.put_away(cx));
                }
            },
        );
        Some(
            self.strip_of(self.mark(cx), text, vec![read], cx)
                .named("agent-did"),
        )
    }
}
