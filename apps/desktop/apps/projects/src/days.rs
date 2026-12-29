//! The project's calendar: its days as Calendar draws them, and what is planned and looked at through its forms
//! (`useScheduleSurface` of the page). Where there is no Calendar an event is only said.

use crate::{
    bits::exactly,
    details,
    goal::{Goal, Record, me, name_of},
    rooms::{self, discuss},
    sources::{EVENT, Item, Kind},
    work::Work,
};
use gpui::{
    AnyElement, AnyView, App, AppContext, Context, Entity, Subscription, Window, div, prelude::*,
    px,
};
use gpui_component::{WindowExt, button::ButtonVariants};
use jiff::civil::Date;
use ows_api::projects::project_get::Project;
use ows_ui::{
    Calls, Named, Paints, Sides, When, Words, open,
    parts::{Ask, Worded, column, row, small_button, toast_note, toast_problem},
    surface::{self, Happened, Surface, Want},
};
use std::collections::BTreeSet;

const CALENDAR: &str = "calendar.calendar";
const ITEM: &str = "todos.item";

/// Whether the project's calendar can be shown and written in.
pub fn there(goal: &Entity<Goal>, cx: &App) -> bool {
    let record = goal.read(cx).ready();
    record.is_some_and(|goal| goal.schedule_id.is_some()) && surface::is_there(cx)
}
/// Everyone else of the project, by id and name.
pub fn others(goal: &Project, cx: &App) -> Vec<(String, String)> {
    let me = me(cx);
    let all = goal.participants.iter().filter(|one| one.user_id != me);
    all.map(|one| (one.user_id.clone(), name_of(one))).collect()
}

/// What the project says to its calendar.
fn say(goal: &Project, want: Want, day: Date, work: Option<&Work>, cx: &App) -> Option<Surface> {
    let of = |kind: &str| -> BTreeSet<String> {
        let all = goal.bindings.iter().map(|one| &one.resource);
        all.filter(|one| one.r#type == kind)
            .map(|one| one.id.clone())
            .collect()
    };
    let matching = work.filter(|work| work.is_searched()).map(|work| {
        let of = |kind: Kind| {
            let all = work.items.iter().filter(|item| item.kind == kind);
            all.map(|item| item.id.clone()).collect()
        };
        (of(Kind::Task), of(Kind::Event))
    });
    Some(Surface {
        want,
        calendar: goal.schedule_id.clone()?,
        day,
        writable: goal.editable(),
        people: others(goal, cx),
        items: of(ITEM),
        events: of(EVENT),
        calendars: of(CALENDAR),
        featured: goal.plan().featured_events.into_iter().flatten().collect(),
        matching,
        deadline: goal.deadline().map(|at| cx.clock().at(at).date()),
    })
}

/// Gives an event a row of its own on the timeline, or puts it back among the others.
fn feature(goal: &Entity<Goal>, event: &str, window: &mut Window, cx: &mut App) {
    let change = |plan: &mut ows_api::projects::project_get::Plan| {
        let all = plan.featured_events.get_or_insert_default();
        match all.iter().position(|one| one == event) {
            Some(at) => {
                all.remove(at);
            }
            None => all.push(event.to_owned()),
        }
    };
    goal.update(cx, |goal, cx| {
        goal.save_plan(change, window, cx, |_, _, _| {});
    });
}

/// The days of the project's calendar, among its tasks and events.
pub struct Days {
    work: Entity<Work>,
    surface: Entity<Surface>,
    view: AnyView,
    _heard: [Subscription; 3],
}
impl Days {
    pub fn new(
        work: Entity<Work>,
        day: Date,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<Entity<Self>> {
        let goal = work.read(cx).goal.clone();
        let record = goal.read(cx).ready()?;
        let said = say(&record, Want::Days, day, Some(work.read(cx)), cx)?;
        let surface = cx.new(|_| said);
        let view = surface::draw(surface.clone(), window, cx)?;
        Some(cx.new(|cx| Self {
            _heard: [
                cx.observe(&goal, |this: &mut Self, _, cx| this.follow(cx)),
                cx.observe(&work, |this, _, cx| this.follow(cx)),
                cx.subscribe_in(&surface, window, Self::hear),
            ],
            work,
            surface,
            view,
        }))
    }
    /// The day that is looked at.
    pub fn day(&self, cx: &App) -> Date {
        self.surface.read(cx).day
    }
    pub fn turn(&mut self, day: Date, cx: &mut Context<Self>) {
        self.surface.update(cx, |surface, cx| {
            surface.day = day;
            cx.notify();
        });
    }
    fn follow(&mut self, cx: &mut Context<Self>) {
        let work = self.work.read(cx);
        let Some(record) = work.goal.read(cx).ready() else {
            return;
        };
        if let Some(said) = say(&record, Want::Days, self.day(cx), Some(work), cx) {
            self.surface.update(cx, |surface, cx| {
                *surface = said;
                cx.notify();
            });
        }
    }
    fn hear(
        &mut self,
        surface: &Entity<Surface>,
        said: &Happened,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let goal = self.work.read(cx).goal.clone();
        match said {
            Happened::Turned(day) => surface.update(cx, |surface, _| surface.day = *day),
            Happened::Changed(_) => goal.update(cx, Goal::saved),
            Happened::Item(id) => details::open(&self.work, id, window, cx),
            Happened::Featured(event) => feature(&goal, event, window, cx),
            Happened::Closed => {}
        }
    }
}
impl Render for Days {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let room = f32::from(ows_ui::frame::inner(window).size.height);
        div()
            .relative()
            .w_full()
            .h(px((room * 0.65).clamp(510., 860.)))
            .overflow_hidden()
            .bg(cx.paint().surface)
            .child(self.view.clone())
            .named("days")
    }
}

/// Has Calendar ask for something of the project or show it, over whatever is open. What was planned from a task is
/// talked about there.
fn ask(
    goal: &Entity<Goal>,
    (want, day): (Want, Date),
    task: Option<String>,
    window: &mut Window,
    cx: &mut App,
) {
    let record = goal.read(cx).ready();
    let said = record.and_then(|record| say(&record, want, day, None, cx));
    let Some(surface) = said.map(|said| cx.new(|_| said)) else {
        return;
    };
    let Some(view) = surface::draw(surface.clone(), window, cx) else {
        return;
    };
    goal.update(cx, |goal, cx| {
        let hear = move |goal: &mut Goal,
                         _: &Entity<Surface>,
                         said: &Happened,
                         window: &mut Window,
                         cx: &mut Context<Goal>| {
            goal.over = None;
            match said {
                Happened::Changed(Some(event)) => match &task {
                    Some(task) => tie(goal, task.clone(), event.clone(), window, cx),
                    None => goal.saved(cx),
                },
                Happened::Changed(None) => goal.saved(cx),
                Happened::Featured(event) => {
                    let (goal, event) = (cx.entity(), event.clone());
                    window.defer(cx, move |window, cx| feature(&goal, &event, window, cx));
                }
                _ => {}
            }
        };
        let heard = cx.subscribe_in(&surface, window, hear);
        goal.over = Some((view, heard));
    });
}
/// Says in the plan that a task is talked about at an event. That stands also where saying so fails.
fn tie(goal: &Goal, task: String, event: String, window: &mut Window, cx: &mut Context<Goal>) {
    let project = goal.id.clone();
    cx.work_in(
        window,
        move |api| discuss(&api, &project, &task, EVENT, &event),
        |goal, answer, window, cx| {
            if let Err(error) = answer {
                let words = cx.text("projects.plan.linkProblem");
                toast_problem(&error, window, cx);
                toast_note(words, window, cx);
            }
            goal.saved(cx);
        },
    );
}

/// Plans an event in the project's calendar. From a task it is a meeting about that task.
pub fn plan(
    goal: &Entity<Goal>,
    task: Option<&Item>,
    day: Option<Date>,
    window: &mut Window,
    cx: &mut App,
) {
    let clock = cx.clock();
    let today = clock.now().date();
    let planned = task
        .and_then(|task| task.start)
        .map(|at| clock.at(at).date());
    let day = day.or(planned).unwrap_or(today).max(today);
    let want = Want::New {
        title: task.map(|task| task.title.clone()).unwrap_or_default(),
        meets: task.is_some() && rooms::may(cx),
    };
    ask(
        goal,
        (want, day),
        task.map(|task| task.id.clone()),
        window,
        cx,
    );
}
/// Opens an event, on its day.
pub fn look(
    goal: &Entity<Goal>,
    event: &str,
    occurrence: Option<&str>,
    day: Date,
    window: &mut Window,
    cx: &mut App,
) {
    let want = Want::Event {
        id: event.to_owned(),
        occurrence: occurrence.map(str::to_owned),
    };
    ask(goal, (want, day), None, window, cx);
}
/// Says what an event is, where there is no calendar to show it in.
pub fn say_event(item: &Item, window: &mut Window, cx: &mut App) {
    let title = if item.title.is_empty() {
        cx.text(&format!("projects.panel.kind.{}", item.kind.id()))
    } else {
        item.title.clone().into()
    };
    let to = item.route.clone().filter(|_| surface::is_there(cx));
    let item = item.clone();
    let body = move |_: &mut Window, cx: &mut App| -> AnyElement {
        let ends = [item.start, item.end].into_iter().flatten();
        let ends = ends.map(|at| exactly(at, cx).to_string());
        let ends = ends.collect::<Vec<_>>().join(" \u{2013} ");
        let calendar = to.clone().map(|to| {
            let words = cx.text("projects.plan.openCalendar");
            let there = small_button("open-calendar").ghost().worded(words);
            let there = there.on_click(move |_, window, cx| {
                window.close_dialog(cx);
                open(to.clone(), window, cx);
            });
            row().child(there.named("open-calendar"))
        });
        let said = (!ends.is_empty()).then(|| div().says(ends));
        column()
            .gap(px(12.))
            .children(said)
            .children(calendar)
            .into_any_element()
    };
    Ask::new(title, cx.text("projects.panel.close"))
        .width(440.)
        .closes()
        .open(body, |_, _| true, window, cx);
}
