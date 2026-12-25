//! Where a person's projects stand, on the Workbench's desk: how far each is, what comes next, and the next three months
//! of milestones, which are reached and moved here. The page's widget is `modules/projects/client/ProgressWidget.tsx`.

mod draw;
mod reckon;
mod time;

use crate::goal::{self, Update, me, zone_name};
use gpui::{Context, IntoElement, Render, SharedString, Subscription, Task, Window, prelude::*};
use jiff::civil::Date;
use ows_api::projects::{ProjectGet, ProjectGetInput, ProjectList, ProjectListInput, project_get};
use ows_ui::{
    Calls, Loaded, When, Words,
    desk::{Frame, Size, Tile, body, problem, waits},
    parts::{toast_problem, toast_with},
};
use reckon::{Mark, Stand, chosen, sample, tasks_of, wants_tasks};
use serde_json::json;
use std::time::Duration;
use time::Moving;

const LIVE: &[&str] = &["projects.project.", "todos.item."];

pub struct Progress {
    frame: Frame,
    stands: Loaded<Vec<Stand>>,
    /// The order they were first shown in.
    order: Vec<String>,
    /// One change at a time: the plan is written whole.
    busy: bool,
    turn: usize,
    /// The milestone whose card is open.
    moving: Option<Moving>,
    today: Date,
    _heard: Option<Subscription>,
    _minute: Task<()>,
}

impl Tile for Progress {
    fn new(frame: Frame, _: &mut Window, cx: &mut Context<Self>) -> Self {
        let today = cx.clock().now().date();
        let minute = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_mins(1)).await;
                let goes_on = this.update(cx, |this: &mut Self, cx| {
                    let today = cx.clock().now().date();
                    if this.today != today {
                        this.today = today;
                        cx.notify();
                    }
                });
                if goes_on.is_err() {
                    return;
                }
            }
        });
        let mut this = Self {
            frame,
            stands: Loaded::Waiting,
            order: vec![],
            busy: false,
            turn: 0,
            moving: None,
            today,
            _heard: None,
            _minute: minute,
        };
        if frame.sample {
            this.stands = Loaded::Ready(sample(today, |id| cx.text(id).to_string()));
        } else {
            this._heard = Some(cx.follow(LIVE, Self::read));
            this.read(cx);
        }
        this
    }
    fn frame(&mut self, frame: Frame, _: &mut Window, _: &mut Context<Self>) {
        self.frame = frame;
    }
    fn is_empty(&self) -> bool {
        self.stands.ready().is_some_and(Vec::is_empty)
    }
    fn back(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.read(cx);
    }
}

impl Progress {
    fn read(&mut self, cx: &mut Context<Self>) {
        if self.frame.sample {
            return;
        }
        self.turn += 1;
        let turn = self.turn;
        let input = ProjectListInput {
            state: Some("active".to_owned()),
            limit: Some(24),
            ..ProjectListInput::default()
        };
        cx.read::<ProjectList>("projects-desk", input, move |this, answer, cx| {
            if this.turn != turn {
                return;
            }
            match answer {
                Ok(answer) => this.found(answer.goals, turn, cx),
                Err(error) => {
                    this.stands.take(Err(error));
                    cx.notify();
                }
            }
        });
    }
    fn found(&mut self, goals: Vec<project_get::Project>, turn: usize, cx: &mut Context<Self>) {
        let goals = chosen(goals, &self.order, &me(cx));
        let zone = goal::zone(cx);
        let stands: Vec<_> = goals.iter().map(|goal| Stand::of(goal, &zone)).collect();
        let wanted: Vec<_> = (goals.iter())
            .filter(|goal| wants_tasks(goal))
            .map(|goal| goal.id.clone())
            .collect();
        if wanted.is_empty() {
            return self.shows(stands, cx);
        }
        let zone = zone_name(cx);
        cx.work(
            move |api| {
                let api = &api;
                std::thread::scope(|scope| {
                    let asked: Vec<_> = (wanted.iter())
                        .map(|id| {
                            let input = ProjectGetInput {
                                project_id: id.clone(),
                                schedule_zone: zone.clone(),
                                ..ProjectGetInput::default()
                            };
                            scope.spawn(move || (id, api.call::<ProjectGet>(&input).ok()))
                        })
                        .collect();
                    let known = asked.into_iter().filter_map(|asked| asked.join().ok());
                    known
                        .filter_map(|(id, goal)| Some((id.clone(), tasks_of(&goal?))))
                        .collect::<Vec<_>>()
                })
            },
            move |this, known, cx| {
                if this.turn != turn {
                    return;
                }
                let mut stands = stands;
                for (id, tasks) in known {
                    if let Some(stand) = stands.iter_mut().find(|stand| stand.id == id) {
                        stand.tasks = Some(tasks);
                    }
                }
                this.shows(stands, cx);
            },
        );
    }
    fn shows(&mut self, stands: Vec<Stand>, cx: &mut Context<Self>) {
        self.order = stands.iter().map(|stand| stand.id.clone()).collect();
        self.stands = Loaded::Ready(stands);
        cx.notify();
    }

    /// Writes a milestone, against the version it was read at, as the project's own page does.
    fn put(
        &mut self,
        stand: &Stand,
        (id, date, done): (&str, Date, bool),
        window: &Window,
        cx: &mut Context<Self>,
        then: impl FnOnce(&mut Self, Stand, &mut Window, &mut Context<Self>) + 'static,
    ) {
        if self.busy || self.frame.sample {
            return;
        }
        let Some(plan) = stand.with(id, date, done) else {
            return;
        };
        self.busy = true;
        cx.notify();
        let input = json!({
            "projectId": stand.id, "plan": plan, "expectedVersion": stand.version,
        });
        let mut saved = stand.clone();
        cx.call_in::<Update>(window, input, move |this, answer, window, cx| {
            this.busy = false;
            cx.notify();
            match answer {
                Ok(goal) => {
                    saved.plan = goal.plan;
                    saved.version = goal.version;
                    let mut stands = this.stands.ready_mut().into_iter().flatten();
                    if let Some(shown) = stands.find(|stand| stand.id == saved.id) {
                        *shown = saved.clone();
                    }
                    then(this, saved, window, cx);
                }
                Err(error) => toast_problem(&error, window, cx),
            }
            // What was asked for before the change would bring the old plan back.
            this.read(cx);
        });
    }
    /// Puts a milestone on another day, or says that it is reached, and offers to take it back.
    fn alter(
        &mut self,
        stand: &Stand,
        mark: &Mark,
        (date, done): (Date, bool),
        said: SharedString,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let mark = mark.clone();
        let change = (&*mark.id.clone(), date, done);
        self.put(stand, change, window, cx, move |this, saved, window, cx| {
            this.moving = None;
            let this = cx.entity().downgrade();
            let undo = cx.text("ui.undo");
            toast_with(
                said,
                undo,
                move |window, cx| {
                    let before = (&*mark.id, mark.date, mark.done);
                    let _ = this.update(cx, |this, cx| {
                        this.put(&saved, before, window, cx, |_, _, _, _| {});
                    });
                },
                window,
                cx,
            );
        });
    }
    fn finish(&mut self, stand: &Stand, mark: &Mark, window: &Window, cx: &mut Context<Self>) {
        let title = mark.title.clone().into();
        let said = cx.text_with("projects.desk.reached", &[("title", title)]);
        self.alter(stand, mark, (mark.date, true), said, window, cx);
    }
    fn shift(
        &mut self,
        stand: &Stand,
        mark: &Mark,
        to: Date,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let given = [
            ("title", mark.title.clone().into()),
            ("date", short(to, cx).into()),
        ];
        let said = cx.text_with("projects.desk.moved", &given);
        self.alter(stand, mark, (to, mark.done), said, window, cx);
    }
}

/// A day without its year: all that is shown is near.
fn short(date: Date, cx: &gpui::App) -> String {
    let form = match cx.language() {
        ows_ui::Language::English => "%b %-d",
        ows_ui::Language::Chinese => "%-m\u{6708}%-d\u{65e5}",
    };
    date.strftime(form).to_string()
}
fn percent(share: f32) -> String {
    format!("{}%", (f64::from(share) * 100.).round())
}

impl Render for Progress {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let frame = self.frame;
        let stands = match &self.stands {
            Loaded::Ready(stands) => stands.clone(),
            Loaded::Waiting => return waits(cx).into_any_element(),
            Loaded::Failed(_) => {
                let again = cx.listener(|this, _, _, cx| this.read(cx));
                return problem(&frame, again, cx).into_any_element();
            }
        };
        let content = body(&frame, &frame.tints(cx), false);
        if stands.is_empty() {
            return content.into_any_element();
        }
        let content = match frame.size {
            Size::Icon => content.child(self.draw_icon(&stands, cx)),
            Size::Small => content.child(self.draw_rings(&stands, cx)),
            Size::Medium | Size::Large => content.child(self.draw_lanes(&stands, cx)),
            Size::Xlarge => content.child(self.draw_time(&stands, window, cx)),
        };
        content.into_any_element()
    }
}
