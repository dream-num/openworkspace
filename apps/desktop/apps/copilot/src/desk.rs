//! The secretary on the Workbench's desk: what it finished for its person to accept or send back, what it is on, what
//! it did today, and a line to hand it more. The page's widget is `modules/copilot/client/SecretaryWidget.tsx`.

mod acts;
mod day;
mod draw;
mod read;
mod reckon;

use crate::who::Who;
use gpui::{
    App, AppContext, Context, Entity, IntoElement, Render, SharedString, Subscription, Task, Window,
};
use ows_ui::{
    Calls, Loaded, Route, When, Words, Workspace,
    desk::{Frame, Size, Tile, Write, Wrote, problem, waits},
};
use read::{Found, Much, Waiting, about, action, waiting_of};
use reckon::{Deed, Excerpt, Said, Work, deeds_of, first_line};
use std::time::Duration;

/// A draft that was read in full can be accepted here from then on, which its notice tells.
const LIVE: &[&str] = &[
    "copilot.",
    "workspace.request.",
    "identity.agent.",
    "notifications.attention.",
];
/// How often a running task is looked at for its next step. Its end comes by itself.
const STEP: Duration = Duration::from_secs(4);
const MINUTE: f64 = 60_000.;

/// The task that was last given here. It is shown from that moment on: the run takes a few seconds to begin.
#[derive(Clone)]
struct Asked {
    text: String,
    at: f64,
}
/// What it is on.
#[derive(Clone)]
struct Running {
    /// None while it has not begun.
    id: Option<String>,
    title: SharedString,
    step: Option<SharedString>,
    more: usize,
}
#[derive(Clone)]
struct View {
    open: bool,
    stopped: bool,
    waiting: Vec<Waiting>,
    deeds: Vec<Deed>,
    running: Option<Running>,
}
/// A line to write in.
struct Line {
    write: Entity<Write>,
    _heard: Subscription,
}

pub struct Secretary {
    frame: Frame,
    found: Loaded<Found>,
    work: Work,
    reads: bool,
    /// Something changed while it was read.
    again: bool,
    /// Counts the changes made here: an answer that was asked for before one would bring back what is gone.
    turn: usize,
    asked: Option<Asked>,
    /// Which of the things that wait is in front.
    front: Option<String>,
    /// What is sent back, and the line that says what should change.
    noting: Option<(String, Line)>,
    give: Line,
    hint: &'static str,
    /// The draft in front, as it was at that moment.
    draft: Option<(String, f64, Loaded<Excerpt>)>,
    /// One thing at a time, by the button that does it.
    busy: Option<String>,
    who: Option<Entity<Who>>,
    _heard: Vec<Subscription>,
    _minute: Task<()>,
    _step: Option<Task<()>>,
}

impl Tile for Secretary {
    fn new(frame: Frame, window: &mut Window, cx: &mut Context<Self>) -> Self {
        // The day turns, and a task that never began is not shown for ever.
        let minute = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_mins(1)).await;
                if this.update(cx, |_, cx| cx.notify()).is_err() {
                    return;
                }
            }
        });
        let hint = "copilot.desk.example";
        let mut this = Self {
            frame,
            found: Loaded::Waiting,
            work: Work::default(),
            reads: false,
            again: false,
            turn: 0,
            asked: None,
            front: None,
            noting: None,
            give: Self::line("", window, cx, frame),
            hint: "",
            draft: None,
            busy: None,
            who: None,
            _heard: vec![],
            _minute: minute,
            _step: None,
        };
        this.hints(hint, cx);
        if frame.sample {
            this.found = Loaded::Ready(Found::default());
        } else {
            let who = Who::here(cx);
            this._heard = vec![
                cx.follow(LIVE, Self::read),
                cx.observe(&who, |_, _, cx| cx.notify()),
            ];
            this.who = Some(who);
            this.read(cx);
        }
        this
    }
    fn frame(&mut self, frame: Frame, _: &mut Window, cx: &mut Context<Self>) {
        let before = self.much();
        self.frame = frame;
        let lines = [&self.give].into_iter();
        for line in lines.chain(self.noting.as_ref().map(|(_, line)| line)) {
            line.write.update(cx, |write, cx| write.frame(frame, cx));
        }
        let much = self.much();
        if (much.whole && !before.whole) || (much.told && !before.told) {
            self.read(cx);
        }
        self.look(cx);
    }
    fn is_empty(&self) -> bool {
        let found = self.found.ready().filter(|_| !self.frame.sample);
        found.is_some_and(|found| found.is_closed() && found.waiting().next().is_none())
    }
    fn headline(&self, cx: &App) -> Option<SharedString> {
        let count = self.found.ready()?.waiting().count();
        let given = [("count", count.into())];
        (count > 0).then(|| cx.text_with("copilot.desk.headline", &given))
    }
    fn back(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.read(cx);
    }
}

fn now(cx: &App) -> f64 {
    cx.clock().now().timestamp().as_millisecond() as f64
}

/// When the person's day began.
fn midnight(cx: &App) -> f64 {
    let now = cx.clock().now();
    let began = now.start_of_day().unwrap_or(now);
    began.timestamp().as_millisecond() as f64
}

impl Secretary {
    fn line(value: &str, window: &mut Window, cx: &mut Context<Self>, frame: Frame) -> Line {
        let (label, action) = (cx.text("copilot.desk.ask"), cx.text("copilot.desk.give"));
        let value = value.to_owned();
        let write = cx.new(|cx| {
            Write::new(frame, label, action, "arrow_upward", value, window, cx).most(4000)
        });
        let heard = cx.subscribe_in(&write, window, |this, write, wrote, window, cx| {
            let Wrote::Send(text) = wrote else {
                return;
            };
            if this.frame.sample || this.busy.is_some() {
                return write.update(cx, |write, cx| write.sent(false, window, cx));
            }
            this.hand_over(text.clone(), window, cx);
        });
        Line {
            write,
            _heard: heard,
        }
    }
    /// What stands in the empty line depends on what else is there.
    fn hints(&mut self, hint: &'static str, cx: &mut Context<Self>) {
        if self.hint != hint {
            self.hint = hint;
            let said = cx.text(hint);
            let write = &self.give.write;
            write.update(cx, |write, cx| write.say(said, cx));
        }
    }
    /// A starting point only fills the line: what is sent stays the person's own word.
    fn fill(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.give = Self::line(text, window, cx, self.frame);
        self.hint = "";
        let write = self.give.write.clone();
        write.update(cx, |write, cx| write.focus(window, cx));
        cx.notify();
    }

    fn much(&self) -> Much {
        Much {
            whole: self.frame.size == Size::Large,
            told: self.frame.size != Size::Small || self.asked.is_some(),
        }
    }
    fn read(&mut self, cx: &mut Context<Self>) {
        if self.frame.sample {
            return;
        }
        if self.reads {
            self.again = true;
            return;
        }
        self.reads = true;
        let (turn, much) = (self.turn, self.much());
        let person = Workspace::of(cx).me.user.id.clone();
        cx.work(
            move |api| read::read(&api, &person, much),
            move |this, answer, cx| {
                this.reads = false;
                if this.turn == turn {
                    let answer = answer.map(|(found, work)| {
                        this.work = work.unwrap_or_else(|| std::mem::take(&mut this.work));
                        found
                    });
                    this.found.take(answer);
                    this.look(cx);
                    cx.notify();
                }
                if std::mem::take(&mut this.again) || this.turn != turn {
                    return this.read(cx);
                }
                this.follow(cx);
            },
        );
    }
    /// While it is on something, its next step is looked for, from the last answer on.
    fn follow(&mut self, cx: &mut Context<Self>) {
        let running = self.view(cx).is_some_and(|view| view.running.is_some());
        self._step = running.then(|| {
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(STEP).await;
                let _ = this.update(cx, Self::read);
            })
        });
    }
    /// Something was done here: what is on its way is of before it.
    fn changed(&mut self, cx: &mut Context<Self>) {
        self.turn += 1;
        self.look(cx);
        self.read(cx);
        cx.notify();
    }
    /// Reads the draft in front where there is room for a page of it.
    fn look(&mut self, cx: &mut Context<Self>) {
        let frame = self.frame;
        if frame.sample || frame.compact || frame.size != Size::Large {
            return;
        }
        let Some(view) = self.view(cx) else {
            return;
        };
        let Some(item) = view.front(self.front.as_deref()) else {
            return;
        };
        let (id, at) = (item.id.clone(), item.at);
        let known = self.draft.as_ref();
        if !item.legible || known.is_some_and(|known| known.0 == id && known.1 == at) {
            return;
        }
        self.draft = Some((id.clone(), at, Loaded::Waiting));
        let of = id.clone();
        cx.work(
            move |api| read::draft(&api, of),
            move |this, answer, cx| {
                let draft = this.draft.as_mut();
                if let Some(draft) = draft.filter(|draft| draft.0 == id && draft.1 == at) {
                    draft.2.take(answer);
                    cx.notify();
                }
            },
        );
    }

    fn view(&self, cx: &App) -> Option<View> {
        if self.frame.sample {
            return Some(day::sample(cx));
        }
        let found = self.found.ready()?;
        let (stopped, closed) = (found.is_stopped(), found.is_closed());
        let action = |id: &str, title: &str| action(id, title, cx).to_string();
        let said = Said {
            action: &action,
            about: &|action, name| about(&action, name, cx).to_string(),
        };
        let since = midnight(cx);
        let mut deeds = deeds_of(&self.work, &found.items, &found.edits, since, &said);
        if self.frame.size == Size::Small {
            let asked = self.asked.as_ref();
            deeds.retain(|deed| asked.is_some_and(|asked| deed.at >= asked.at));
        }
        Some(View {
            open: !closed && !stopped,
            stopped,
            waiting: waiting_of(found, cx),
            deeds,
            running: self.running(found, cx),
        })
    }
    fn running(&self, found: &Found, cx: &App) -> Option<Running> {
        let turns = &self.work.turns;
        let asked = self.asked.as_ref();
        let given = asked.and_then(|asked| {
            let mut turns = turns.iter();
            turns.find(|turn| turn.prompt == asked.text && turn.started_at >= asked.at - 5000.)
        });
        let all = found.status.as_ref().map_or(&[][..], |all| &all.current);
        let current = all.first();
        let id = current.map(|current| current.run.clone());
        let begun = given.filter(|given| given.ended_at.is_none());
        let Some(id) = id.or_else(|| begun.map(|given| given.id.clone())) else {
            let asked =
                asked.filter(|asked| given.is_none() && now(cx) - asked.at < 3. * MINUTE)?;
            return Some(Running {
                id: None,
                title: first_line(&asked.text).into(),
                step: None,
                more: 0,
            });
        };
        let prompt = current.map(|current| &current.prompt);
        let prompt = prompt.or(given.map(|given| &given.prompt));
        let turn = turns.iter().find(|turn| turn.id == id);
        let step = turn.and_then(|turn| turn.steps.last());
        Some(Running {
            id: Some(id),
            title: prompt
                .map(|prompt| first_line(prompt))
                .unwrap_or_default()
                .into(),
            step: step.map(|step| action(&step.capability, &step.title, cx)),
            more: all.len().saturating_sub(1),
        })
    }
}

impl View {
    /// The one the person turned to, else the first.
    fn front(&self, id: Option<&str>) -> Option<&Waiting> {
        let mut waiting = self.waiting.iter();
        let turned = waiting.find(|each| Some(&*each.id) == id);
        turned.or_else(|| self.waiting.first())
    }
}

/// Where the tasks of the secretary are.
fn tasks() -> Route {
    Route::of(["copilot", "tasks"])
}

impl Render for Secretary {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let frame = self.frame;
        if let Loaded::Failed(_) = self.found {
            let again = cx.listener(|this, _, _, cx| this.read(cx));
            return problem(&frame, again, cx).into_any_element();
        }
        let Some(view) = self.view(cx) else {
            return waits(cx).into_any_element();
        };
        let hint = if view.running.is_some() || !view.waiting.is_empty() {
            "copilot.desk.another"
        } else if frame.compact && frame.size == Size::Small {
            "copilot.desk.ask"
        } else {
            "copilot.desk.example"
        };
        self.hints(hint, cx);
        match frame.size {
            Size::Icon | Size::Small => self.draw_small(&view, window, cx),
            Size::Medium => self.draw_medium(&view, window, cx),
            Size::Large | Size::Xlarge => self.draw_large(&view, window, cx),
        }
    }
}
