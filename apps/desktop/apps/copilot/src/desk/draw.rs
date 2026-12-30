//! The secretary in the smaller sizes, and what all sizes are made of: its face with what it is on, and what it brings
//! with the buttons that decide it.

use super::{Running, Secretary, View, Waiting, reckon::Kind, tasks};
use crate::tasks::face;
use gpui::{
    AnyElement, App, Context, Div, ElementId, Role, SharedString, Stateful, Window, div, prelude::*,
};
use ows_ui::{
    MEDIUM, Named, Paints, Route, Sides, Words,
    desk::{Act, Actions, Size, Tints, act, body, does, kicker, says, text, title, u},
    open,
    parts::{column, row, symbol},
    people::{Face, agent as face_of},
    tip::Tip,
};

/// The room between the two halves of a wide card, with the line in its middle.
pub(super) const APART: f32 = 48.;
const IDEAS: [&str; 3] = [
    "copilot.desk.idea.week",
    "copilot.desk.idea.replies",
    "copilot.desk.idea.meeting",
];

/// What leads to a place of the workspace. In the dialogs it leads nowhere. `said` is what a screen reader says of it.
pub(super) fn leads(
    id: impl Into<ElementId>,
    said: impl Into<SharedString>,
    route: Route,
    tints: &Tints,
) -> Stateful<Div> {
    let (sample, fill) = (tints.sample, tints.fill);
    div()
        .id(id)
        .group("leads")
        .role(Role::Link)
        .aria_label(said)
        .relative()
        .min_w_0()
        .max_w_full()
        .rounded(u(4.))
        .cursor_pointer()
        .when(!sample, |link| link.tab_index(0))
        .focus_visible(move |link| link.bg(fill))
        .on_click(move |_, window, cx| {
            if !sample {
                open(route.clone(), window, cx);
            }
        })
}
/// Words that are underlined while the pointer is on what they lead by.
pub(super) fn led(words: Div) -> Div {
    words.group_hover("leads", |words| words.underline().text_decoration_1())
}
/// A button of small words, as quiet as a note.
pub(super) fn quiet(
    id: impl Into<ElementId>,
    icon: &'static str,
    said: SharedString,
    called: SharedString,
    off: bool,
    tints: &Tints,
) -> Stateful<Div> {
    let (on, fill) = (tints.on, tints.fill);
    row()
        .id(id)
        .role(Role::Button)
        .aria_label(called)
        .relative()
        .flex_none()
        .gap(u(5.))
        .rounded(u(4.))
        .text_color(tints.soft)
        .text_size(u(13.))
        .line_height(u(18.))
        .font_weight(MEDIUM)
        .whitespace_nowrap()
        .when(!off, |button| {
            button
                .cursor_pointer()
                .hover(move |button| button.text_color(on).underline().text_decoration_1())
        })
        .when(!off && !tints.sample, |button| button.tab_index(0))
        .focus_visible(move |button| button.bg(fill))
        .child(symbol(icon).size(u(18.)))
        .says(said)
}
fn joined(facts: &[SharedString]) -> String {
    facts.join(" \u{b7} ")
}

impl Secretary {
    pub(super) fn me(&self, busy: bool, window: &Window, cx: &App) -> Div {
        let size = if self.frame.compact { 28. } else { 40. };
        // A face is told its size in the pixels of the screen, and the dialogs show the widget smaller.
        let room = f32::from(window.rem_size()) / 16. * size;
        let place = div().flex_none().size(u(size));
        if self.frame.sample {
            let face = Face {
                shape: "mug".to_owned(),
                color: "1f7cf2".to_owned(),
                eyes: "202124".to_owned(),
            };
            return place.child(face_of("sample", "", Some(face), "idle", room).still());
        }
        let who = self.who.as_ref().map(|who| who.read(cx));
        let agent = who.and_then(|who| who.agent.as_ref());
        // On the desk it moves only while it is at something.
        place.children(agent.map(|agent| match busy {
            true => face(agent, "working", room),
            false => face(agent, "idle", room).still(),
        }))
    }
    /// The face, and what is said beside it.
    pub(super) fn lead(&self, me: Div, said: Div) -> Div {
        row()
            .flex_none()
            .items_start()
            .min_w_0()
            .gap(u(if self.frame.compact { 10. } else { 14. }))
            .child(me)
            .child(said.flex_1().min_w_0())
    }

    pub(super) fn halt(
        &self,
        running: &Running,
        tints: &Tints,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let (id, title) = (running.id.clone(), running.title.clone());
        if id.is_none() && !self.frame.sample {
            return None;
        }
        let (off, said) = (self.busy.is_some(), cx.text("copilot.desk.stop"));
        let stop = quiet("stop", "stop_circle", said.clone(), said, off, tints);
        let stop = stop.when(!off, |stop| {
            stop.on_click(cx.listener(move |this, _, window, cx| {
                if let Some(id) = id.clone() {
                    this.stop(id, title.clone(), window, cx);
                }
            }))
        });
        Some(stop.named("secretary-stop"))
    }
    /// What it is on; with nothing on, what it last did; else that it is free.
    fn doing(
        &self,
        view: &View,
        item: Option<&Waiting>,
        soft: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let (frame, tints) = (self.frame, self.frame.tints(cx));
        let say = column();
        if let Some(running) = &view.running {
            let halt = self.halt(running, &tints, cx).filter(|_| !frame.sample);
            let head = kicker(cx.text("copilot.desk.running"), &tints);
            let head = head.children(halt.map(|halt| div().ms_auto().child(halt)));
            let said = running.title.clone();
            let title = led(title(said.clone(), 2, &frame));
            let more = running.more;
            let step = match &running.step {
                _ if more > 0 => {
                    cx.text_with("copilot.desk.alsoRunning", &[("count", more.into())])
                }
                Some(step) => step.clone(),
                None => cx.text("copilot.desk.starting"),
            };
            return say
                .child(head)
                .child(
                    leads("running", said, tasks(), &tints)
                        .mt(u(3.))
                        .child(title),
                )
                .when(soft, |say| say.child(text(step, 1, &tints).mt(u(2.))));
        }
        // What it finished last, unless that is the very thing it brings beside it.
        let last = view.deeds.last();
        if let Some(last) = last.filter(|last| last.waits.is_none() || item.is_none()) {
            let failed = last.failed.then(|| {
                let mut tints = tints;
                tints.ink = cx.paint().error;
                kicker(cx.text("copilot.desk.failed"), &tints).mb(u(3.))
            });
            let title = led(title(last.text.clone(), 2, &frame));
            let route = last.route.clone().unwrap_or_else(tasks);
            let asked = last.asked.clone();
            let asked = asked.filter(|asked| soft && !asked.is_empty() && *asked != last.text);
            return say
                .children(failed)
                .child(
                    leads("last", last.text.clone(), route, &tints)
                        .child(title)
                        .named("secretary-last"),
                )
                .children(asked.map(|asked| text(asked, 1, &tints).mt(u(2.))));
        }
        let (free, more) = if view.stopped {
            ("copilot.desk.paused", "copilot.desk.pausedText")
        } else {
            ("copilot.desk.free", "copilot.desk.freeText")
        };
        say.child(title(cx.text(free), 2, &frame))
            .when(soft, |say| {
                say.child(text(cx.text(more), 2, &tints).mt(u(2.)))
            })
    }

    /// What it brings, by its name. It leads to the draft beside the file as it is, or to the request.
    pub(super) fn named(&self, each: &Waiting, lines: usize, cx: &App) -> impl IntoElement + use<> {
        let tints = self.frame.tints(cx);
        let whole = each.title.clone();
        leads("item", whole.clone(), each.route.clone(), &tints)
            .child(led(title(each.title.clone(), lines, &self.frame)))
            .when(!self.frame.sample, |link| link.tip(whole))
            .named("secretary-item")
    }
    /// What it would change, not while it is said what should be different.
    pub(super) fn facts(&self, each: &Waiting, cx: &App) -> Option<Div> {
        let shown = !each.facts.is_empty() && self.note_of(each).is_none();
        shown.then(|| text(joined(&each.facts), 1, &self.frame.tints(cx)).mt(u(2.)))
    }
    fn note_of(&self, each: &Waiting) -> Option<&super::Line> {
        let noting = self.noting.as_ref().filter(|(id, _)| *id == each.id);
        noting.map(|(_, line)| line)
    }
    fn others(&self, view: &View, item: &Waiting, cx: &mut Context<Self>) -> Option<Actions> {
        let count = view.waiting.len() - 1;
        let at = view.waiting.iter().position(|each| each.id == item.id)?;
        let next = view.waiting.get((at + 1) % view.waiting.len())?.id.clone();
        let (frame, tints) = (self.frame, self.frame.tints(cx));
        let said = cx.text_with("copilot.desk.more", &[("count", count.into())]);
        (count > 0).then(|| {
            act("secretary-more", said, Act::Text, &frame, &tints)
                .after("chevron_right")
                .on_click(cx.listener(move |this, _, _, cx| {
                    if this.frame.sample {
                        return;
                    }
                    this.noting = None;
                    this.front = Some(next.clone());
                    this.look(cx);
                    cx.notify();
                }))
        })
    }
    /// Yes or no to what it brings; or, once it is sent back, the line that says what should change.
    pub(super) fn verdict(
        &self,
        view: &View,
        each: &Waiting,
        more: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let (frame, tints) = (self.frame, self.frame.tints(cx));
        if let Some(line) = self.note_of(each) {
            return does(&frame).child(line.write.clone());
        }
        let wish = each.kind == Kind::Wish;
        let off = self.busy.is_some();
        let under = |by: &str| self.busy.as_deref() == Some(&*format!("{by} {}", each.id));
        let yes = if each.review {
            "copilot.desk.read"
        } else if wish {
            "copilot.desk.yes"
        } else {
            "copilot.desk.accept"
        };
        let of = each.clone();
        let wide = !frame.compact && !matches!(frame.size, Size::Small | Size::Medium);
        let yes = act("secretary-yes", cx.text(yes), Act::Filled, &frame, &tints)
            .wide(wide)
            .busy(under("yes"))
            .off(off)
            .on_click(cx.listener(move |this, _, window, cx| {
                if this.frame.sample {
                } else if of.review {
                    // There it is read in full, which the workspace asks for before some changes.
                    open(Route::of(["copilot", "approvals"]), window, cx);
                } else {
                    this.accept(&of, window, cx);
                }
            }));
        let said = cx.text(if wish {
            "copilot.desk.no"
        } else {
            "copilot.desk.back"
        });
        let of = each.clone();
        let no = cx.listener(move |this, _: &gpui::ClickEvent, window, cx| {
            if this.frame.sample {
            } else if wish {
                this.refuse(&of, window, cx);
            } else {
                this.note(&of, window, cx);
            }
        });
        let no = if frame.compact && frame.size == Size::Small {
            let press = tints.press;
            row()
                .id("secretary-no")
                .role(Role::Button)
                .aria_label(said.clone())
                .relative()
                .flex_none()
                .justify_center()
                .size(u(32.))
                .rounded_full()
                .bg(tints.fill)
                .tip(said)
                .when(off, |button| button.opacity(0.45))
                .when(!off, |button| {
                    let button = button
                        .cursor_pointer()
                        .hover(move |button| button.bg(press));
                    button.on_click(no)
                })
                .when(!off && !tints.sample, |button| button.tab_index(0))
                .focus_visible(move |button| button.bg(press))
                .child(symbol("edit").size(u(18.)))
                .named("secretary-no")
                .into_any_element()
        } else {
            act("secretary-no", said, Act::Tonal, &frame, &tints)
                .wide(wide)
                .busy(under("no"))
                .off(off)
                .on_click(no)
                .into_any_element()
        };
        does(&frame)
            .child(yes)
            .child(no)
            .children(self.others(view, each, cx).filter(|_| more))
    }

    pub(super) fn ideas(&self, view: &View, cx: &mut Context<Self>) -> Option<Div> {
        let tints = self.frame.tints(cx);
        let (fill, press) = (tints.fill, tints.press);
        view.open.then(|| {
            let ideas = IDEAS.iter().enumerate().map(|(at, id)| {
                let said = cx.text(id);
                let text = said.clone();
                div()
                    .id(("idea", at))
                    .role(Role::Button)
                    .aria_label(said.clone())
                    .relative()
                    .max_w_full()
                    .min_h(u(36.))
                    // The page draws the outline inside of its 15.
                    .px(u(14.))
                    .py(u(7.))
                    .rounded(u(18.))
                    .border_1()
                    .border_color(tints.line)
                    .cursor_pointer()
                    .hover(move |idea| idea.bg(fill))
                    .focus_visible(move |idea| idea.bg(press))
                    .when(!tints.sample, |idea| idea.tab_index(0))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        if !this.frame.sample {
                            this.fill(&text, window, cx);
                        }
                    }))
                    .child(says(said, 2, 14., 20.))
                    .named(format!("idea-{at}"))
            });
            let ideas: Vec<_> = ideas.collect();
            row().flex_none().flex_wrap().gap(u(8.)).children(ideas)
        })
    }
    /// Lets it go on, where the person stopped it; else the line to hand it more.
    pub(super) fn field(&self, view: &View, cx: &mut Context<Self>) -> Option<Div> {
        let (frame, tints) = (self.frame, self.frame.tints(cx));
        if view.stopped {
            let said = cx.text("copilot.desk.resume");
            let resume = act("secretary-resume", said, Act::Filled, &frame, &tints)
                .busy(self.busy.as_deref() == Some("resume"))
                .off(self.busy.is_some())
                .on_click(cx.listener(|this, _, window, cx| this.resume(window, cx)));
            return Some(does(&frame).child(resume));
        }
        view.open
            .then(|| does(&frame).child(self.give.write.clone()))
    }

    pub(super) fn draw_small(
        &self,
        view: &View,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (frame, tints) = (self.frame, self.frame.tints(cx));
        let me = self.me(view.running.is_some(), window, cx);
        let content = body(&frame, &tints, false);
        let content = if let Some(item) = view.front(self.front.as_deref()) {
            let facts = self.facts(item, cx).filter(|_| !frame.compact);
            let said = column().child(self.named(item, 2, cx)).children(facts);
            content
                .child(self.lead(me, said))
                .child(self.verdict(view, item, !frame.compact, cx))
        } else {
            let said = self.doing(view, None, !frame.compact, cx);
            let field = self.field(view, cx);
            let field = field.filter(|_| view.stopped || view.running.is_none());
            content.child(self.lead(me, said)).children(field)
        };
        content.into_any_element()
    }

    pub(super) fn draw_medium(
        &self,
        view: &View,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (frame, tints) = (self.frame, self.frame.tints(cx));
        let me = self.me(view.running.is_some(), window, cx);
        let item = view.front(self.front.as_deref());
        let content = body(&frame, &tints, false);
        if frame.compact {
            let said = match item {
                Some(item) => column().child(self.named(item, 1, cx)),
                None => self.doing(view, item, true, cx),
            };
            let verdict = item.map(|item| self.verdict(view, item, true, cx).mt(u(0.)));
            let field = self.field(view, cx).map(|field| field.pt(u(0.)));
            return content
                .gap(u(8.))
                .child(self.lead(me, said))
                .children(verdict)
                .children(field)
                .into_any_element();
        }
        let said = self.doing(view, item, true, cx);
        let one = column()
            .child(self.lead(me, said))
            .children(self.field(view, cx));
        let other = match item {
            Some(item) => Some(
                column()
                    .child(self.named(item, 2, cx))
                    .children(self.facts(item, cx))
                    .child(self.verdict(view, item, true, cx)),
            ),
            None if view.running.is_none() => {
                let ideas = self.ideas(view, cx);
                ideas.map(|ideas| column().justify_center().child(ideas))
            }
            None => None,
        };
        content
            .child(self.halves(one, other, &tints))
            .into_any_element()
    }
    /// How wide the first of two halves is.
    pub(super) fn half(&self) -> f32 {
        ((self.frame.room().0 - APART) * 1.1 / 2.1).floor()
    }
    /// Two halves with a line between them.
    pub(super) fn halves(&self, one: Div, other: Option<Div>, tints: &Tints) -> Div {
        div()
            .along()
            .flex_1()
            .min_h_0()
            .gap(u(APART))
            .child(one.flex_none().w(u(self.half())).min_w_0().min_h_0())
            .children(other.map(|other| {
                let line = div()
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .starts_at(u(-APART / 2.));
                let line = line.border_s_1().border_color(tints.line);
                let other = other.relative().flex_1().min_w_0().min_h_0();
                other.child(line)
            }))
    }
}
