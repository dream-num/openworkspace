//! Which task waits for which: the connections there are, and a new one between two tasks.

use gpui::{
    AnyElement, App, AppContext, Context, Div, Entity, IntoElement, Render, SharedString,
    Subscription, Window, div, prelude::*, px,
};
use gpui_component::{
    Disableable, WindowExt,
    input::{InputEvent, InputState},
    scroll::ScrollableElement,
};
use ows_api::projects::project_get::{Dependency, Plan};
use ows_ui::{
    Named, Paints, Words,
    cut::cut,
    parts::{column, field, framed, icon_button, input, quiet, row, small_input, symbol},
    pick::choice_line,
    written::Keeps,
    written::seeks,
};

use super::{MANY, action, foot, keep, more, turns_back};
use crate::{
    goal::{Goal, Record},
    sources::Item,
};

const WIDE: f32 = 560.;

struct Links {
    goal: Entity<Goal>,
    version: i64,
    find: Entity<InputState>,
    /// The letters the two tasks are looked for by, where there are many.
    finds: [Entity<InputState>; 2],
    /// The task that comes before, and the one that waits for it.
    chosen: [String; 2],
    most: usize,
    busy: bool,
    error: Option<SharedString>,
    _heard: Vec<Subscription>,
}
pub fn links(goal: &Entity<Goal>, window: &mut Window, cx: &mut App) {
    let Some(record) = goal.read(cx).ready() else {
        return;
    };
    let links = cx.new(|cx| {
        let mut finds = |hint: &str, cx: &mut Context<Links>| {
            let hint = cx.text(hint);
            cx.new(|cx| InputState::new(window, cx).placeholder(hint))
        };
        let find = finds("projects.plan.findLink", cx);
        let two = [
            finds("projects.plan.find", cx),
            finds("projects.plan.find", cx),
        ];
        let mut heard = vec![
            cx.observe(goal, |_, _, cx| cx.notify()),
            cx.subscribe(&find, |this: &mut Links, _, event, cx| {
                if matches!(event, InputEvent::Change) {
                    this.most = MANY;
                    cx.notify();
                }
            }),
        ];
        for (at, find) in two.iter().enumerate() {
            heard.push(cx.subscribe(find, move |this: &mut Links, _, event, cx| {
                if matches!(event, InputEvent::Change) {
                    this.chosen[at].clear();
                    cx.notify();
                }
            }));
        }
        Links {
            goal: goal.clone(),
            version: record.version,
            find,
            finds: two,
            chosen: <[String; 2]>::default(),
            most: MANY,
            busy: false,
            error: None,
            _heard: heard,
        }
    });
    window.open_dialog(cx, move |dialog, _, cx| {
        let asked = links.clone();
        let foot = links.update(cx, |links, cx| links.draw_foot(cx));
        framed(dialog, cx.text("projects.plan.links"), WIDE)
            .leaves(move |_, cx| !asked.read(cx).busy)
            .child(links.clone())
            .footer(foot)
    });
}
impl Links {
    fn put(&mut self, plan: &Plan, window: &mut Window, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        (self.busy, self.error) = (true, None);
        cx.notify();
        let goal = self.goal.clone();
        keep(
            &goal,
            self.version,
            plan,
            window,
            cx,
            |this, wrong, window, cx| {
                (this.busy, this.error) = (false, wrong);
                if this.error.is_none() {
                    window.close_dialog(cx);
                }
                cx.notify();
            },
        );
    }
    fn add(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let [before, after] = self.chosen.clone();
        let Some(record) = self.goal.read(cx).ready() else {
            return;
        };
        if before.is_empty() || after.is_empty() {
            return;
        }
        let mut plan = record.plan();
        let link = Dependency { before, after };
        let is_there = plan.dependencies.contains(&link);
        if is_there || turns_back(&plan.dependencies, &link.before, &link.after) {
            self.error = Some(cx.text("projects.plan.cycle"));
            return cx.notify();
        }
        plan.dependencies.push(link);
        self.put(&plan, window, cx);
    }
    fn draw_foot(&self, cx: &mut Context<Self>) -> Div {
        let record = self.goal.read(cx).ready();
        let add = record.is_some_and(|record| record.editable()).then(|| {
            let is_ready = self.chosen.iter().all(|one| !one.is_empty());
            action(cx.text("projects.plan.add"), is_ready, self.busy, cx)
                .on_click(cx.listener(|this, _, window, cx| this.add(window, cx)))
        });
        let leave = |window: &mut Window, cx: &mut App| window.close_dialog(cx);
        foot(self.error.clone(), add, self.busy, leave, cx)
    }
    fn draw_link(
        &self,
        link: &Dependency,
        tasks: &[Item],
        edits: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let title = |id: &str| title_of(tasks, id).unwrap_or_default().to_owned();
        let (before, after) = (title(&link.before), title(&link.after));
        let name = format!("unlink {before} {after}");
        let gone = link.clone();
        let remove = edits.then(|| {
            icon_button(
                SharedString::from(name.clone()),
                "close",
                cx.text("projects.plan.remove"),
            )
            .disabled(self.busy)
            .on_click(cx.listener(move |this, _, window, cx| {
                let Some(record) = this.goal.read(cx).ready() else {
                    return;
                };
                let mut plan = record.plan();
                plan.dependencies.retain(|one| *one != gone);
                this.put(&plan, window, cx);
            }))
            .named(name)
        });
        let half = |title: String| div().flex_1().min_w_0().truncate().child(cut(title));
        row()
            .flex_none()
            .min_h(px(38.))
            .gap(px(10.))
            .border_b_1()
            .border_color(cx.paint().outline_variant)
            .child(half(before))
            .child(symbol("chevron_right").size(px(16.)).flex_none())
            .child(half(after))
            .children(remove)
            .into_any_element()
    }
    /// The field that chooses one of the two. Of many tasks it offers the first that have the letters.
    fn draw_choice(&self, at: usize, tasks: &[Item], cx: &mut Context<Self>) -> Div {
        let (name, label) = [
            ("link-before", "projects.plan.before"),
            ("link-after", "projects.plan.after"),
        ][at];
        let label = cx.text(label);
        let wanted = self.finds[at].read(cx).value().trim().to_lowercase();
        let fits = |task: &&Item| task.title.to_lowercase().contains(&wanted);
        let found = tasks.iter().filter(fits).collect::<Vec<_>>();
        let none = format!("{} \u{b7} {}", cx.text("projects.plan.select"), found.len());
        let offered = found.iter().take(MANY);
        let offered = offered.map(|task| (task.id.clone(), task.title.clone().into(), false));
        let none = (String::new(), SharedString::from(none), false);
        let choices = std::iter::once(none).chain(offered).collect();
        let this = cx.entity();
        let choose = move |id: String, _: &mut Window, cx: &mut App| {
            this.update(cx, |this, cx| {
                this.chosen[at] = id;
                this.error = None;
                cx.notify();
            });
        };
        let find = (tasks.len() > MANY).then(|| small_input(seeks(&self.finds[at], cx), cx));
        let line = choice_line(
            name,
            label.clone(),
            &self.chosen[at],
            choices,
            self.busy,
            choose,
        );
        field(label, column().gap(px(6.)).children(find).child(line), cx)
    }
}
impl Render for Links {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(goal) = self.goal.read(cx).ready() else {
            return column();
        };
        let tasks = self.goal.read(cx).tasks(cx);
        let (links, edits) = (goal.plan().dependencies, goal.editable());
        let wanted = self.find.read(cx).value().trim().to_lowercase();
        let find = (links.len() > MANY).then(|| {
            div()
                .relative()
                .child(input(seeks(&self.find, cx), cx))
                .named("find-link")
        });
        let found = links
            .iter()
            .filter(|link| mentions(link, &tasks, &wanted))
            .collect::<Vec<_>>();
        let lines = found.iter().take(self.most);
        let lines = lines.map(|link| self.draw_link(link, &tasks, edits, cx));
        let lines = lines.collect::<Vec<_>>();
        let this = cx.entity();
        let show = move |cx: &mut App| {
            this.update(cx, |this, cx| {
                this.most += MANY;
                cx.notify();
            });
        };
        let rest = more(found.len(), self.most, show, cx);
        let is_few = tasks.len() < 2;
        let needs = (edits && is_few).then(|| quiet(cx.text("projects.plan.need"), cx));
        let two = (edits && !is_few).then(|| {
            let before = self.draw_choice(0, &tasks, cx);
            column()
                .gap(px(12.))
                .child(before)
                .child(self.draw_choice(1, &tasks, cx))
        });
        let list = (!lines.is_empty()).then(|| {
            column()
                .max_h(px(240.))
                .overflow_y_scrollbar()
                .children(lines)
                .children(rest)
        });
        column()
            .gap(px(16.))
            .children(find)
            .children(list)
            .children(two)
            .children(needs)
    }
}

fn title_of<'a>(tasks: &'a [Item], id: &str) -> Option<&'a str> {
    let task = tasks.iter().find(|task| task.id == id);
    task.map(|task| task.title.as_str())
}
/// Whether one of the two tasks is called what is looked for.
fn mentions(link: &Dependency, tasks: &[Item], wanted: &str) -> bool {
    let named = |id| title_of(tasks, id).is_some_and(|it| it.to_lowercase().contains(wanted));
    wanted.is_empty() || named(&link.before) || named(&link.after)
}
