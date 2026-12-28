//! A task's place in the plan: when it was meant to be done, what comes before it, and the milestones it counts for.

use gpui::{
    AnyElement, App, AppContext, Context, Entity, IntoElement, Render, SharedString, Subscription,
    Window, div, prelude::*, px,
};
use gpui_component::{
    Disableable,
    calendar::Date as Chosen,
    date_picker::{DatePickerEvent, DatePickerState},
    input::{InputEvent, InputState},
    scroll::ScrollableElement,
};
use jiff::civil::Date;
use ows_api::projects::project_get::{Baseline, Dependency, Milestone, Plan, Project};
use ows_client::{Api, CallError};
use ows_ui::{
    MEDIUM, Named, Paints, When, Words,
    parts::{Pressed, Worded, column, glyph, quiet, quiet_cut, row, small_input, symbol},
    pick::{Day, date_field},
    pieces::pill,
};
use serde_json::json;

use crate::{
    fold::{act, wrong},
    form::written,
    goal::Record,
    groups::fresh,
    plan::turns_back,
    sources::{self, Item, PROJECT},
};

/// What of the plan belongs to one task.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Place {
    pub start: String,
    pub end: String,
    pub before: Vec<String>,
    pub marks: Vec<String>,
    /// A milestone that is made along with it.
    pub title: String,
    pub date: String,
}
impl Place {
    pub fn of(plan: &Plan, task: &str) -> Self {
        let planned = plan
            .baselines
            .iter()
            .flatten()
            .find(|one| one.task_id == task);
        let before = plan.dependencies.iter().filter(|link| link.after == task);
        let marks = plan
            .milestones
            .iter()
            .filter(|mark| mark.task_ids.iter().any(|id| id == task));
        Self {
            start: planned.map(|one| one.start.clone()).unwrap_or_default(),
            end: planned.map(|one| one.end.clone()).unwrap_or_default(),
            before: before.map(|link| link.before.clone()).collect(),
            marks: marks.map(|mark| mark.id.clone()).collect(),
            ..Self::default()
        }
    }
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
    /// Half a time or half a milestone is none. The days are written year first, so they compare as text.
    pub fn is_wrong(&self) -> bool {
        let half = self.start.is_empty() != self.end.is_empty();
        half || self.end < self.start || self.title.trim().is_empty() != self.date.is_empty()
    }
    pub fn put(&self, plan: &mut Plan, task: &str) {
        let mut planned = plan.baselines.take().unwrap_or_default();
        planned.retain(|one| one.task_id != task);
        if !self.start.is_empty() {
            planned.push(Baseline {
                task_id: task.into(),
                start: self.start.clone(),
                end: self.end.clone(),
            });
        }
        plan.baselines = Some(planned);
        plan.dependencies.retain(|link| link.after != task);
        plan.dependencies
            .extend(self.before.iter().map(|before| Dependency {
                before: before.clone(),
                after: task.into(),
            }));
        for mark in &mut plan.milestones {
            mark.task_ids.retain(|id| id != task);
            if self.marks.contains(&mark.id) {
                mark.task_ids.push(task.into());
            }
        }
        if !self.title.trim().is_empty() {
            plan.milestones.push(Milestone {
                id: fresh(),
                title: self.title.trim().into(),
                date: self.date.clone(),
                done: false,
                task_ids: vec![task.into()],
            });
        }
    }
    /// Saves it in the plan as that is now. Making a task may have changed the project, so it is read again first.
    pub fn save(&self, api: &Api, project: &str, task: &str) -> Result<(), CallError> {
        let now = sources::record(api, project)?;
        let mut plan = now.plan();
        self.put(&mut plan, task);
        let input = json!({ "projectId": project, "expectedVersion": now.version, "plan": plan });
        api.call_value(&format!("{PROJECT}.update"), &input)
            .map(|_| ())
    }
}

/// How many tasks are offered at once. A few letters find the others.
const OFFERED: usize = 20;

pub struct Extras {
    task: String,
    plan: Plan,
    tasks: Vec<Item>,
    original: Place,
    value: Place,
    first: Entity<DatePickerState>,
    last: Entity<DatePickerState>,
    find: Entity<InputState>,
    find_mark: Entity<InputState>,
    title: Entity<InputState>,
    day: Entity<DatePickerState>,
    /// The parts that are unfolded: the plan, what comes before, the milestones.
    shown: [bool; 3],
    making: bool,
    /// The days the task itself is planned on, to be taken over.
    pub days: Option<(Date, Date)>,
    /// Nothing can be changed at this moment.
    pub closed: bool,
    _heard: Vec<Subscription>,
}
impl Extras {
    pub fn new(
        goal: &Project,
        tasks: Vec<Item>,
        task: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let plan = goal.plan();
        let value = Place::of(&plan, task);
        let day = |text: &str, window: &mut Window, cx: &mut Context<Self>| {
            date_field(text.parse().ok(), window, cx)
        };
        let (first, last) = (day(&value.start, window, cx), day(&value.end, window, cx));
        let mark = day("", window, cx);
        let hint = cx.text("projects.plan.find");
        let find = cx.new(|cx| InputState::new(window, cx).placeholder(hint));
        let hint = cx.text("projects.plan.findMark");
        let find_mark = cx.new(|cx| InputState::new(window, cx).placeholder(hint));
        let title = cx.new(|cx| InputState::new(window, cx));
        let heard = vec![
            cx.subscribe(&first, |this, _, _: &DatePickerEvent, cx| this.take(cx)),
            cx.subscribe(&last, |this, _, _: &DatePickerEvent, cx| this.take(cx)),
            cx.subscribe(&mark, |this, _, _: &DatePickerEvent, cx| this.take(cx)),
            cx.subscribe(&find, |_, _, _: &InputEvent, cx| cx.notify()),
            cx.subscribe(&find_mark, |_, _, _: &InputEvent, cx| cx.notify()),
            cx.subscribe(&title, |this, _, _: &InputEvent, cx| this.take(cx)),
        ];
        Self {
            task: task.into(),
            tasks: tasks.into_iter().filter(|one| one.id != task).collect(),
            plan,
            original: value.clone(),
            value,
            first,
            last,
            find,
            find_mark,
            title,
            day: mark,
            shown: [false; 3],
            making: false,
            days: None,
            closed: false,
            _heard: heard,
        }
    }
    pub fn value(&self) -> &Place {
        &self.value
    }
    pub fn original(&self) -> &Place {
        &self.original
    }
    pub fn is_changed(&self) -> bool {
        self.value != self.original
    }
    fn take(&mut self, cx: &mut Context<Self>) {
        let text = |state: &Entity<DatePickerState>, cx: &App| {
            state
                .read(cx)
                .date()
                .start()
                .map(|day| day.to_string())
                .unwrap_or_default()
        };
        self.value.start = text(&self.first, cx);
        self.value.end = text(&self.last, cx);
        self.value.title = self.title.read(cx).value().chars().take(240).collect();
        self.value.date = text(&self.day, cx);
        cx.notify();
    }
    fn plan_on(&mut self, first: Date, last: Date, window: &mut Window, cx: &mut Context<Self>) {
        for (state, day) in [(&self.first, first), (&self.last, last)] {
            state.update(cx, |state, cx| state.set_date(day, window, cx));
        }
        self.take(cx);
    }

    fn put(&mut self, change: impl FnOnce(&mut Place), cx: &mut Context<Self>) {
        if !self.closed {
            change(&mut self.value);
            cx.notify();
        }
    }
    fn title_of(&self, id: &str, cx: &App) -> SharedString {
        let mut tasks = self.tasks.iter();
        let task = tasks.find(|task| task.id == id);
        task.map_or_else(
            || cx.text("projects.team.restricted"),
            |task| task.title.clone().into(),
        )
    }

    /// What is chosen, which a press takes back.
    fn draw_taken(
        &self,
        name: String,
        title: SharedString,
        let_go: impl Fn(&mut Place) + Clone + 'static,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        pill(name.clone(), true, cx)
            .disabled(self.closed)
            .accessibility_label(title.clone())
            .child(
                div()
                    .min_w_0()
                    .max_w(px(300.))
                    .truncate()
                    .child(ows_ui::cut::cut(title)),
            )
            .child(glyph("close").size(px(14.)))
            .on_click(cx.listener(move |this, _, _, cx| this.put(let_go.clone(), cx)))
            .named(name)
            .into_any_element()
    }
    /// What can be chosen, as a line of a list.
    fn draw_offer(
        &self,
        name: String,
        title: String,
        day: Option<String>,
        find: &Entity<InputState>,
        take: impl Fn(&mut Place) + Clone + 'static,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let paint = cx.paint();
        let find = find.clone();
        row()
            .id(SharedString::from(name.clone()))
            .aria_label(title.clone())
            .relative()
            .gap(px(8.))
            .flex_none()
            .min_h(px(32.))
            .px(px(8.))
            .rounded(px(6.))
            .text_size(px(13.))
            .pressed(paint.focus_ring)
            .hover(|line| line.bg(paint.surface_hover))
            .on_click(cx.listener(move |this, _, window, cx| {
                this.put(take.clone(), cx);
                find.update(cx, |find, cx| find.set_value("", window, cx));
            }))
            .child(symbol("add").size(px(14.)).flex_none())
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child(ows_ui::cut::cut(title)),
            )
            .children(day.map(|day| quiet(day, cx).flex_none()))
            .named(name)
            .into_any_element()
    }
    /// The field that looks for one, over those it finds.
    fn draw_offers(
        find: &Entity<InputState>,
        name: &'static str,
        label: &str,
        offers: Vec<AnyElement>,
        cx: &App,
    ) -> gpui::Div {
        let field = small_input(find, cx).h(px(36.)).aria_label(cx.text(label));
        column()
            .gap(px(4.))
            .child(div().relative().child(field).named(name))
            .child(
                // The scroller finds its place again by the name of what it is in.
                div()
                    .id(SharedString::from(format!("{name} offered")))
                    .child(
                        column()
                            .max_h(px(160.))
                            .overflow_y_scrollbar()
                            .children(offers),
                    ),
            )
    }
    fn draw_plan(&self, cx: &mut Context<Self>) -> gpui::Div {
        let is_empty = self.value.start.is_empty() && self.value.end.is_empty();
        let copy = self.days.filter(|_| is_empty).map(|(first, last)| {
            act("copy-days", cx.text("projects.plan.copy"), cx)
                .disabled(self.closed)
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.plan_on(first, last, window, cx);
                }))
                .named("copy-days")
        });
        let day = |state: &Entity<DatePickerState>, name: &'static str, label: &str, cx: &App| {
            let label = cx.text(label);
            let field = Day::new(state)
                .cleanable(true)
                .disabled(self.closed)
                .accessibility_label(label.clone());
            column()
                .flex_1()
                .min_w(px(150.))
                .gap(px(4.))
                .child(quiet(label, cx))
                .child(div().relative().child(field).named(name))
        };
        let first = day(&self.first, "plan-first", "projects.plan.baseStart", cx);
        let last = day(&self.last, "plan-last", "projects.plan.baseEnd", cx);
        section("projects.plan.onlyGantt", copy, cx)
            .child(row().flex_wrap().gap(px(12.)).child(first).child(last))
    }
    fn draw_before(&self, cx: &mut Context<Self>) -> gpui::Div {
        let part = section("projects.plan.before", None::<gpui::Div>, cx);
        let taken = self.value.before.iter().map(|id| {
            let (title, gone) = (self.title_of(id, cx), id.clone());
            let let_go = move |place: &mut Place| place.before.retain(|one| *one != gone);
            self.draw_taken(format!("not after {title}"), title, let_go, cx)
        });
        let taken = taken.collect::<Vec<_>>();
        let taken = (!taken.is_empty()).then(|| row().flex_wrap().gap(px(8.)).children(taken));
        if self.tasks.is_empty() {
            return part
                .children(taken)
                .child(quiet(cx.text("projects.plan.need"), cx));
        }
        let wanted = self.find.read(cx).value().trim().to_lowercase();
        let mut links = self.plan.dependencies.clone();
        links.retain(|link| link.after != self.task);
        let offers = self
            .tasks
            .iter()
            .filter(|task| !self.value.before.contains(&task.id))
            .filter(|task| task.title.to_lowercase().contains(&wanted))
            // A task that waits for this one cannot come before it.
            .filter(|task| !turns_back(&links, &task.id, &self.task))
            .take(OFFERED)
            .map(|task| {
                let (id, name) = (task.id.clone(), format!("after {}", task.title));
                let take = move |place: &mut Place| place.before.push(id.clone());
                self.draw_offer(name, task.title.clone(), None, &self.find, take, cx)
            })
            .collect::<Vec<_>>();
        let none = (offers.is_empty() && !wanted.is_empty())
            .then(|| quiet(cx.text("projects.plan.noResults"), cx));
        part.children(taken)
            .child(Self::draw_offers(
                &self.find,
                "find-before",
                "projects.plan.before",
                offers,
                cx,
            ))
            .children(none)
    }
    fn draw_marks(&self, cx: &mut Context<Self>) -> gpui::Div {
        let words = if self.making {
            cx.text("projects.work.cancel")
        } else {
            cx.text("projects.plan.createMark")
        };
        let make = act("new-mark", words, cx)
            .disabled(self.closed)
            .on_click(cx.listener(|this, _, window, cx| this.make(!this.making, window, cx)))
            .named("new-mark");
        let part = section("projects.plan.chooseMark", Some(make), cx);
        let new = self.making.then(|| self.draw_new_mark(cx));
        let all = &self.plan.milestones;
        if all.is_empty() {
            return part.children(new);
        }
        let on = |mark: &&Milestone| self.value.marks.contains(&mark.id);
        let taken = all.iter().filter(on).map(|mark| {
            let gone = mark.id.clone();
            let let_go = move |place: &mut Place| place.marks.retain(|one| *one != gone);
            let title: SharedString = mark.title.clone().into();
            self.draw_taken(format!("mark {title}"), title, let_go, cx)
        });
        let taken = taken.collect::<Vec<_>>();
        let taken = (!taken.is_empty()).then(|| row().flex_wrap().gap(px(8.)).children(taken));
        let wanted = self.find_mark.read(cx).value().trim().to_lowercase();
        let offers = all
            .iter()
            .filter(|mark| !on(mark) && mark.title.to_lowercase().contains(&wanted))
            .map(|mark| {
                let id = mark.id.clone();
                let day = mark.date.parse::<Date>();
                let day = day.map_or_else(|_| mark.date.clone(), |day| cx.clock().date_of(day));
                let take = move |place: &mut Place| place.marks.push(id.clone());
                self.draw_offer(
                    format!("mark {}", mark.title),
                    mark.title.clone(),
                    Some(day),
                    &self.find_mark,
                    take,
                    cx,
                )
            })
            .collect::<Vec<_>>();
        let hint = "projects.plan.findMark";
        part.children(taken)
            .child(Self::draw_offers(
                &self.find_mark,
                "find-mark",
                hint,
                offers,
                cx,
            ))
            .children(new)
    }
    /// Begins a milestone that is made along with the task, or lets go of it.
    fn make(&mut self, making: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.making = making;
        if !making {
            self.title
                .update(cx, |title, cx| title.set_value("", window, cx));
            self.day.update(cx, |day, cx| {
                day.set_date(Chosen::Single(None), window, cx);
            });
            self.take(cx);
        }
        cx.notify();
    }
    fn draw_new_mark(&self, cx: &App) -> gpui::Div {
        let name = column()
            .flex_1()
            .min_w(px(150.))
            .gap(px(4.))
            .child(quiet(cx.text("projects.plan.name"), cx))
            .child(written(&self.title, "mark-title", self.closed, cx));
        let day = Day::new(&self.day).disabled(self.closed);
        let day = column()
            .flex_1()
            .min_w(px(150.))
            .gap(px(4.))
            .child(quiet(cx.text("projects.plan.date"), cx))
            .child(div().relative().child(day).named("mark-day"));
        row().flex_wrap().gap(px(12.)).child(name).child(day)
    }
    /// What is chosen, in a line for each part that is folded away.
    fn told(&self, cx: &App) -> [Option<String>; 3] {
        let value = &self.value;
        let line = |label: &str, what: Vec<String>| {
            let what = what.join(" \u{b7} ");
            (!what.is_empty()).then(|| format!("{} \u{b7} {what}", cx.text(label)))
        };
        let days = value.start.parse::<Date>().ok().zip(value.end.parse().ok());
        let days = days.map(|(first, last)| cx.clock().dates(first, last));
        let before = value.before.iter().map(|id| self.title_of(id, cx).into());
        let marks = self.plan.milestones.iter();
        let marks = marks
            .filter(|mark| value.marks.contains(&mark.id))
            .map(|mark| mark.title.clone())
            .chain([value.title.clone()])
            .filter(|title| !title.is_empty());
        [
            line("projects.plan.baseline", days.into_iter().collect()),
            line("projects.plan.before", before.collect()),
            line("projects.plan.mark", marks.collect()),
        ]
    }
}
/// One of the parts, with what can be done with all of it at its end.
fn section(title: &str, end: Option<impl IntoElement>, cx: &App) -> gpui::Div {
    column()
        .gap(px(10.))
        .p(px(12.))
        .rounded(px(14.))
        .bg(cx.paint().surface_container_low)
        .child(
            row()
                .min_h(px(28.))
                .justify_between()
                .gap(px(8.))
                .child(
                    div()
                        .text_size(px(15.))
                        .font_weight(MEDIUM)
                        .child(cx.text(title)),
                )
                .children(end),
        )
}
impl Render for Extras {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let value = &self.value;
        let filled = [
            !value.start.is_empty(),
            !value.before.is_empty(),
            !value.marks.is_empty() || !value.title.is_empty(),
        ];
        let parts = [
            ("extra-plan", "projects.plan.baseline"),
            ("extra-before", "projects.plan.depends"),
            ("extra-marks", "projects.plan.mark"),
        ];
        let toggles = parts.iter().enumerate().map(|(at, (name, label))| {
            let icon = if filled[at] { "check" } else { "add" };
            pill(*name, self.shown[at] || filled[at], cx)
                .h(px(32.))
                .rounded(px(16.))
                .icon(glyph(icon).size(px(14.)))
                .worded(cx.text(label))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.shown[at] = !this.shown[at];
                    cx.notify();
                }))
                .named(*name)
        });
        let toggles = toggles.collect::<Vec<_>>();
        let told = self.told(cx).into_iter().zip(self.shown);
        let told = told
            .filter(|(_, shown)| !shown)
            .filter_map(|(told, _)| told);
        let told = told.map(|words| row().justify_end().child(quiet_cut(words, cx)));
        let told = told.collect::<Vec<_>>();
        let plan = self.shown[0].then(|| self.draw_plan(cx));
        let before = self.shown[1].then(|| self.draw_before(cx));
        let marks = self.shown[2].then(|| self.draw_marks(cx));
        let is_wrong = self.value.is_wrong();
        let wrong = is_wrong.then(|| wrong(cx.text("projects.plan.incomplete"), cx));
        column()
            .gap(px(10.))
            .child(row().flex_wrap().gap(px(8.)).children(toggles))
            .children(told)
            .children(plan)
            .children(before)
            .children(marks)
            .children(wrong)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_task_finds_its_place_in_the_plan_again() {
        let mut plan = Plan {
            milestones: vec![Milestone {
                id: "m".into(),
                title: "Launch".into(),
                date: "2026-04-01".into(),
                ..Milestone::default()
            }],
            ..Plan::default()
        };
        let place = Place {
            start: "2026-03-02".into(),
            end: "2026-03-04".into(),
            before: vec!["a".into()],
            marks: vec!["m".into()],
            ..Place::default()
        };
        place.put(&mut plan, "b");
        assert_eq!(Place::of(&plan, "b"), place);
        assert!(Place::of(&plan, "a").is_empty());
        Place::default().put(&mut plan, "b");
        assert!(Place::of(&plan, "b").is_empty());
        assert_eq!(plan.milestones.len(), 1);
    }

    #[test]
    fn half_an_answer_is_wrong() {
        let place = |start: &str, end: &str, title: &str, date: &str| Place {
            start: start.into(),
            end: end.into(),
            title: title.into(),
            date: date.into(),
            ..Place::default()
        };
        assert!(place("2026-03-02", "", "", "").is_wrong());
        assert!(place("2026-03-02", "2026-03-01", "", "").is_wrong());
        assert!(place("", "", "Launch", "").is_wrong());
        assert!(!place("2026-03-02", "2026-03-02", "", "").is_wrong());
    }
}
