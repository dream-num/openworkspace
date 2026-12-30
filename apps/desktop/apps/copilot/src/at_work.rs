//! Work that a program on the person's own computer does for them, where they asked for it, as under their message in
//! Chat (decision 0152), and what their assistant prepares there itself (decision 0153). It is their assistant's run
//! seen from outside: what it does now, what it writes, its question and its stop. The rest is in the assistant. The
//! other app gives it its place and reads it again. The page's `ProgramWork.tsx`.

use crate::{
    acted::{sign, step_words},
    ask::{and_request, answer, meaning},
    computer::{ACTS, Act, Whole},
    drawn::capability_title,
    talk::{Says, decide},
    tasks::face,
};
use gpui::{
    AnyElement, App, AppContext, Context, Div, FocusHandle, IntoElement, ParentElement, Render,
    Role, ScrollHandle, SharedString, Styled, Task, Window, div, prelude::*, px,
};
use gpui_component::{ActiveTheme, Disableable, button::ButtonVariants};
use ows_api::copilot::{
    AgentGet, AgentGetInput, RunCancel, RunCancelInput,
    agent_get::Agent,
    device_work_list::{Ask, Step},
};
use ows_ui::{
    Answer, Calls, MEDIUM, Named, Paints, Route, Sides, When, Words,
    announce::InPlace,
    beside,
    parts::{Worded, button, column, icon_button, row, symbol, tiny_button},
    program::{Host, Shown, Work},
    when::length,
};
use std::{rc::Rc, time::Duration};

/// While it goes on, so many of the last steps are in sight without opening the rest.
const NEWEST: usize = 2;
const SECOND: Duration = Duration::from_secs(1);

/// The window as [`ows_ui::program`] has it.
pub fn draws(work: Work, host: Host, cx: &mut App) -> Shown {
    let view = cx.new(|cx| {
        let mut this = AtWork {
            work: Work::default(),
            host,
            all: false,
            busy: None,
            settled: None,
            asked: None,
            refused: None,
            focus: cx.focus_handle(),
            counts: None,
            face: None,
            written: ScrollHandle::new(),
        };
        if work.device_name.is_none() {
            this.look(cx);
        }
        this.stands(work, cx);
        this
    });
    let told = view.clone();
    Shown {
        view: view.into(),
        tell: Rc::new(move |work, cx| told.update(cx, |this, cx| this.stands(work, cx))),
    }
}

struct AtWork {
    work: Work,
    host: Host,
    /// Every step that is known is in sight.
    all: bool,
    /// What is on its way: `stop`, `deny` or `allow`.
    busy: Option<&'static str>,
    /// The question that was answered here, which is over at once. The next reading says what became of it.
    settled: Option<String>,
    /// The question that is asked here, so that nothing else tells of it meanwhile.
    asked: Option<(String, InPlace)>,
    refused: Option<SharedString>,
    focus: FocusHandle,
    /// Counts the seconds while it goes on.
    counts: Option<Task<()>>,
    /// The assistant's own face, where no program works for it.
    face: Option<Agent>,
    written: ScrollHandle,
}

impl AtWork {
    fn stands(&mut self, work: Work, cx: &mut Context<Self>) {
        if self.work == work {
            return;
        }
        // It follows the end of what is written until its reader scrolls back.
        let (at, most) = (self.written.offset().y, self.written.max_offset().y);
        if work.written != self.work.written && at <= px(1.) - most {
            self.written.scroll_to_bottom();
        }
        self.work = work;
        // The assistant's own is folded away once it is over. Whoever opens it again looks for what was done.
        self.all |= self.work.device_name.is_none() && is_over(&self.work.state);
        if !self.goes() {
            self.counts = None;
        } else if self.counts.is_none() {
            self.counts = Some(cx.spawn(async move |this, cx| {
                loop {
                    cx.background_executor().timer(SECOND).await;
                    if this.update(cx, |_, cx| cx.notify()).is_err() {
                        return;
                    }
                }
            }));
        }
        cx.notify();
    }

    fn look(&mut self, cx: &mut Context<Self>) {
        cx.call::<AgentGet>(AgentGetInput::default(), |this, answer, cx| {
            this.face = answer.ok();
            cx.notify();
        });
    }

    fn goes(&self) -> bool {
        matches!(self.work.state.as_str(), "running" | "waiting")
    }

    fn does<T: 'static + Send>(
        &mut self,
        what: &'static str,
        call: impl FnOnce(ows_client::Api) -> Answer<T> + Send + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.busy = Some(what);
        self.refused = None;
        let asked = self.work.ask.as_ref().map(|ask| ask.id.clone());
        cx.work_in(window, call, move |this, answer, window, cx| {
            this.busy = None;
            match answer {
                Ok(_) => {
                    if what != "stop" {
                        this.settled = asked;
                    }
                    // The button that was used goes away with what it answered.
                    this.focus.focus(window, cx);
                }
                Err(error) => this.refused = Some(cx.problem(&error)),
            }
            this.grew(cx);
            (this.host.changed.clone())(cx);
        });
        self.grew(cx);
    }
    fn grew(&self, cx: &mut Context<Self>) {
        cx.notify();
        (self.host.grew.clone())(cx);
    }

    fn head(
        &self,
        state: &'static str,
        asks: bool,
        more: Option<AnyElement>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let paint = cx.paint();
        let work = &self.work;
        let over = is_over(state);
        let words = match state {
            "failed" if work.run.is_none() => "copilot.device.work.unstarted".to_owned(),
            "cancelled" => "copilot.device.work.cancelled".to_owned(),
            "waiting" if !asks => "copilot.step.running".to_owned(),
            state => format!("copilot.step.{state}"),
        };
        let ends = match self.goes() {
            true => cx.clock().now().timestamp().as_millisecond() as f64,
            false => work.ended_at.unwrap_or(work.started_at),
        };
        let took = length(((ends - work.started_at).max(0.) / 1000.) as i64);
        let took = (work.run.is_some() || self.goes()).then(|| format!(" \u{b7} {took}"));
        let ink = match state {
            "failed" => paint.error,
            "waiting" if asks => paint.warning,
            _ => paint.on_surface_variant,
        };
        // A screen reader hears how it stands, and not each second.
        let stands = row()
            .id("work-state")
            .relative()
            .role(Role::Status)
            .aria_label(cx.text(&words))
            .text_size(px(12.))
            .line_height(px(16.))
            .text_color(ink)
            .says(cx.text(&words))
            .children(took)
            .named(format!("work-is {state}"));
        let name = div()
            .min_w_0()
            .font_weight(MEDIUM)
            .when(over, |name| name.text_color(paint.on_surface_variant))
            .child(match &work.device_name {
                Some(computer) => format!("{} \u{b7} {computer}", work.name),
                None => work.name.clone(),
            });
        let who = if over {
            row().flex_wrap().gap_x(px(8.)).child(name).child(stands)
        } else {
            let error = work.error.clone().filter(|_| state == "failed");
            column()
                .child(name)
                .child(stands)
                .children(error.map(|error| div().says(error)))
        };
        let own = self.face.as_ref().filter(|_| work.device_name.is_none());
        let size = if over { 18. } else { 28. };
        let sign = div()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .text_color(paint.on_surface_variant)
            .map(|sign| match own {
                Some(agent) => sign.child(face(agent, "idle", size)),
                None if work.device_name.is_none() => {
                    sign.child(symbol("app-agent").size(px(size)))
                }
                None => sign.child(symbol("computer").size(px(18.))),
            });
        let sign = match over {
            true => sign.size(px(20.)),
            false => sign
                .self_to_start()
                .size(px(32.))
                .mt(px(2.))
                .rounded(px(8.))
                .when(work.device_name.is_some(), |sign| {
                    sign.bg(paint.surface_container)
                }),
        };
        let run = work.run.clone().filter(|_| self.goes());
        let stop = run.map(|id| {
            icon_button("work-stop", "stop_circle", cx.text("copilot.stop"))
                .disabled(self.busy.is_some())
                .on_click(cx.listener(move |this, _, window, cx| {
                    let input = RunCancelInput { id: id.clone() };
                    this.does("stop", move |api| api.call::<RunCancel>(&input), window, cx);
                }))
                .named("work-stop")
        });
        let open = work.session.clone().map(|session| {
            icon_button(
                "work-open",
                "open_in_new",
                cx.text("copilot.device.work.open"),
            )
            .on_click(move |_, window, cx| {
                let place = Route::of(["copilot"]).with("conversation", &session);
                beside::ask(place, window, cx);
            })
            .named("work-open")
        });
        row()
            .gap(px(8.))
            .child(sign)
            .child(who.flex_1().min_w_0())
            .children(more)
            .children(stop)
            .children(open)
            .into_any_element()
    }

    fn step(&self, step: &Step, cx: &App) -> AnyElement {
        let (mark, ink) = sign(&step.outcome, cx);
        let words = step_words(&step.capability, &step.title, "", false, cx);
        let words = div().flex_1().min_w_0().says(words);
        let words = match step.capability == ACTS[0] {
            true => words
                .font_family(cx.theme().mono_font_family.clone())
                .text_size(px(12.)),
            false => words,
        };
        // One line each until the rest is opened, where every word is in sight.
        let words = if self.all { words } else { words.truncate() };
        let ended = cx.text(&format!("copilot.step.{}", step.outcome));
        let mark = div()
            .id(SharedString::from(format!("ended {}", step.id)))
            .role(Role::Image)
            .aria_label(ended)
            .flex_none()
            .mt(px(1.))
            .text_color(ink)
            .child(mark);
        row()
            .relative()
            .items_start()
            .gap(px(8.))
            .child(mark)
            .child(words)
            .named(format!("work-step {}", step.title))
            .into_any_element()
    }

    /// What the program asks to be allowed, where it is asked.
    fn question(&self, ask: &Ask, cx: &mut Context<Self>) -> AnyElement {
        let paint = cx.paint();
        let choice = |name: &'static str, says: Says, cx: &mut Context<Self>| {
            let id = ask.id.clone();
            button(name)
                .label(cx.text(&answer(name)))
                .loading(self.busy == Some(name))
                .disabled(self.busy.is_some())
                .when(says == Says::Yes, |button| button.primary())
                .on_click(cx.listener(move |this, _, window, cx| {
                    let (id, says) = (id.clone(), says.clone());
                    this.does(name, move |api| decide(&api, id, says), window, cx);
                }))
                .named(name)
        };
        let act = Act::of_work(ask, &self.work);
        let run = self.work.run.clone().filter(|_| act.holds);
        let holds = run.map(Says::Holds);
        // It also asks before it changes something in the workspace, as a message it would send.
        let asked = match &ask.capability {
            Some(capability) => in_workspace(ask, capability, cx),
            None => act.draw(cx),
        };
        let title = act.asks(cx);
        column()
            .id("work-ask")
            .relative()
            .role(Role::Group)
            .aria_label(title.clone())
            .gap(px(8.))
            .pt(px(10.))
            .border_t_1()
            .border_color(paint.outline_variant)
            .child(div().font_weight(MEDIUM).says(title))
            .child(asked.gap(px(8.)))
            .child(
                row()
                    .flex_wrap()
                    .justify_to_end()
                    .gap(px(8.))
                    .child(choice("deny", Says::No, cx))
                    .children(holds.map(|says| choice("hold", says, cx)))
                    .child(choice("allow", Says::Yes, cx)),
            )
            .child(ows_ui::clear::foot())
            .named("work-ask")
            .into_any_element()
    }
}

/// What it would do in the workspace, what it would write there, and what that means for others. Nothing of it happens
/// on the computer.
fn in_workspace(ask: &Ask, capability: &str, cx: &App) -> Div {
    let effect = ask.effect.as_deref().unwrap_or_default();
    let words = cx.text(meaning(capability, effect));
    let written = ask.detail.clone().filter(|written| !written.is_empty());
    column()
        .child(capability_title(capability, "", "", cx))
        .children(written.map(Whole::written))
        .child(and_request(&words, ask.link.as_ref(), &ask.id, cx))
}

/// What is over is one quiet line.
fn is_over(state: &str) -> bool {
    matches!(state, "done" | "cancelled")
}

impl Render for AtWork {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let paint = cx.paint();
        let work = &self.work;
        let state = match work.state.as_str() {
            "running" => "running",
            "waiting" => "waiting",
            "done" => "done",
            "cancelled" => "cancelled",
            _ => "failed",
        };
        let ask = work.ask.as_ref();
        let ask = ask.filter(|ask| state == "waiting" && self.settled.as_ref() != Some(&ask.id));
        let ask = ask.cloned();
        // The step that waits for the answer is the question itself.
        let steps = work.steps.iter();
        let steps: Vec<_> = steps
            .filter(|step| ask.is_none() || step.outcome != "waiting")
            .collect();
        let hidden = work.steps.len() - steps.len();
        let count = usize::try_from(work.step_count).unwrap_or_default();
        let count = count.saturating_sub(hidden).max(steps.len());
        let newest = if self.goes() { NEWEST } else { 0 };
        let shown = match self.all {
            true => &steps[..],
            false => &steps[steps.len().saturating_sub(newest)..],
        };
        let earlier = (self.all && count > steps.len()).then(|| {
            let earlier = [("count", (count - steps.len()).into())];
            div()
                .text_color(paint.on_surface_variant)
                .says(cx.text_with("copilot.device.work.earlier", &earlier))
        });
        let rows: Vec<_> = shown.iter().map(|step| self.step(step, cx)).collect();
        let rows =
            (!rows.is_empty()).then(|| column().gap(px(4.)).children(earlier).children(rows));
        // Over, it is one line, and what it was given stands behind the steps.
        let given = self.host.given.clone();
        let given = given.filter(|_| !is_over(state) || self.all || count <= newest);
        let toggle = (count > newest).then(|| {
            let icon = match self.all {
                true => "keyboard_arrow_up",
                false => "keyboard_arrow_down",
            };
            let words = cx.text_with("copilot.device.work.steps", &[("count", count.into())]);
            tiny_button("work-steps")
                .ghost()
                .rounded(px(12.))
                .text_color(paint.on_surface_variant)
                .worded(words)
                .child(symbol(icon).size(px(18.)))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.all = !this.all;
                    this.grew(cx);
                }))
                .named("work-steps")
                .into_any_element()
        });
        let over = is_over(state);
        let (beside, below) = match over {
            true => (toggle, None),
            false => (None, toggle),
        };
        let foot = (!over || self.all).then(|| {
            row()
                .flex_wrap()
                .justify_between()
                .gap_x(px(12.))
                .min_h(px(24.))
                .text_size(px(12.))
                .line_height(px(16.))
                .text_color(paint.on_surface_variant)
                .says(cx.text("copilot.device.work.onlyYou"))
                .children(below)
        });
        let before = self.asked.take();
        self.asked = ask.as_ref().map(|ask| match before {
            Some((id, place)) if id == ask.id => (id, place),
            _ => (ask.id.clone(), InPlace::new(&ask.id)),
        });
        let question = ask.zip(self.asked.as_ref());
        let question = question.map(|(ask, (_, place))| {
            let question = self.question(&ask, cx);
            place.watch(div().child(question))
        });
        let refused = self.refused.clone().map(|refused| {
            div()
                .id("work-refused")
                .role(Role::Alert)
                .text_color(paint.error)
                .says(refused)
        });
        let label = match &work.device_name {
            Some(computer) => {
                let given = [("name", (&work.name).into()), ("computer", computer.into())];
                cx.text_with("copilot.device.on", &given)
            }
            None => work.name.clone().into(),
        };
        let written = work.written.clone().filter(|_| self.goes());
        let written = written.map(|text| {
            div()
                .id("work-written")
                .relative()
                .max_h(px(180.))
                .overflow_y_scroll()
                .track_scroll(&self.written)
                .rounded(px(8.))
                .bg(paint.surface_container)
                // The space around the words scrolls with them, so that their end is the end.
                .child(div().px(px(12.)).py(px(10.)).says(text))
                .named("work-written")
        });
        let head = self.head(state, question.is_some(), beside, cx);
        let ring = paint.focus_ring;
        column()
            .id("work")
            .relative()
            .role(Role::Region)
            .aria_label(label)
            .track_focus(&self.focus)
            .w_full()
            .min_w_0()
            .gap(px(8.))
            .border_1()
            .rounded(px(12.))
            .text_size(px(13.))
            .line_height(px(20.))
            .text_color(paint.on_surface)
            .map(|frame| match over {
                true => frame.py(px(2.)).border_color(gpui::transparent_black()),
                false => frame
                    .px(px(12.))
                    .py(px(10.))
                    .border_color(paint.outline_variant)
                    .bg(paint.surface),
            })
            .focus_visible(|frame| frame.border_color(ring))
            .child(head)
            .children(given)
            .children(rows)
            .children(written)
            .children(question)
            .children(refused)
            .children(foot)
            .named("work")
    }
}
