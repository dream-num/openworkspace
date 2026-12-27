//! The sizes of the to-dos that are lists: the spans of time, and the long one beside its ring.

use super::{
    For, Tasks,
    draw::Place,
    tasks::{Task, lanes},
};
use gpui::{Context, Div, Role, SharedString, Stateful, Window, div, prelude::*};
use gpui_component::tooltip::Tooltip;
use ows_ui::{
    Named, Words,
    cut::cut,
    desk::{Tints, check, figure, head, note, rings, says, title, u},
    parts::{column, row, symbol},
};

impl Tasks {
    pub(super) fn draw_row(
        &self,
        task: &Task,
        place: Place,
        tints: &Tints,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let group = SharedString::from(format!("row {}", task.id));
        let shown = row()
            .id(group.clone())
            .group(group.clone())
            .relative()
            .flex_none()
            .min_w_0()
            .min_h(u(46.))
            .gap(u(8.));
        if let Some((_, line)) = self.editing.as_ref().filter(|(id, _)| *id == task.id) {
            return shown.child(line.write.clone());
        }
        let label = cx.text_with(
            if task.done {
                "todos.desk.reopen"
            } else {
                "todos.desk.finish"
            },
            &[("title", task.title.clone().into())],
        );
        let ticked = task.clone();
        let mark = check(
            SharedString::from(format!("check {}", task.id)),
            label,
            task.done,
            22.,
            self.is_busy(task),
            tints,
        )
        .on_click(cx.listener(move |tile, _, window, cx| tile.toggle(&ticked, window, cx)))
        .named(format!("check {}", task.title));
        let small = self.frame.compact && place == Place::Lane;
        let name = self
            .leads(
                format!("task {}", task.id),
                task.title.clone(),
                Some(&task.id),
                cx,
            )
            .flex_1()
            .when(task.done, |name| name.text_color(tints.soft).line_through())
            .child(if small {
                says(task.title.clone(), 2, 13., 18.).into_any_element()
            } else {
                cut(task.title.clone()).into_any_element()
            })
            .named(format!("task {}", task.title));
        let when = (!small)
            .then(|| self.when(task, place, tints, cx))
            .flatten();
        shown.child(mark).child(name).children(when.map(|when| {
            if place == Place::List {
                return when.mr(u(-10.));
            }
            when.opacity(0.).group_hover(group, |when| when.opacity(1.))
        }))
    }
    /// Rows under each other, with a line between them.
    fn draw_rows(
        &self,
        tasks: &[Task],
        place: Place,
        tints: &Tints,
        cx: &Context<Self>,
    ) -> Vec<Div> {
        let rows = tasks.iter().enumerate().map(|(at, task)| {
            div()
                .flex_none()
                .when(at > 0, |row| row.border_t_1().border_color(tints.line))
                .child(self.draw_row(task, place, tints, cx))
        });
        rows.collect()
    }
    pub(super) fn draw_lanes(&self, open: &[Task], tints: &Tints, cx: &mut Context<Self>) -> Div {
        let compact = self.frame.compact;
        let (count, gap) = if compact { (2, 24.) } else { (3, 40.) };
        let mut shown = div().flex().size_full().min_h_0().gap(u(gap));
        for (at, lane) in lanes(open, self.today).into_iter().take(count).enumerate() {
            let name = cx.text(lane.name);
            let adding = self.adding.as_ref().filter(|(place, _)| *place == at);
            // What was ticked today stays in its place until something else needs the room.
            let ticked = self.ticked.iter().filter(|_| at == 0);
            let tasks = lane.tasks.iter().copied().chain(ticked);
            let tasks = tasks.take(if adding.is_some() { 1 } else { 2 });
            let tasks: Vec<_> = tasks.cloned().collect();
            let label = cx.text_with("todos.desk.addTo", &[("list", name.clone().into())]);
            let (is_open, date) = (adding.is_some(), lane.date);
            let button = add_button(at, label, is_open, tints).on_click(cx.listener(
                move |tile, _, window, cx| {
                    if tile.adding.take_if(|(place, _)| *place == at).is_none() {
                        tile.add_to(at, date, window, cx);
                    }
                    cx.notify();
                },
            ));
            let left = lane.tasks.len();
            let header = row()
                .flex_none()
                .min_h(u(28.))
                .gap(u(8.))
                .child(head(name))
                .when(left > 0, |header| {
                    header.child(
                        div()
                            .flex_none()
                            .text_color(tints.soft)
                            .child(left.to_string()),
                    )
                })
                .child(
                    div()
                        .flex_none()
                        .ml_auto()
                        .child(button.named(format!("add {at}"))),
                );
            shown = shown.child(
                column()
                    .relative()
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .gap(u(4.))
                    .when(at > 0, |lane| {
                        lane.child(
                            div()
                                .absolute()
                                .top_0()
                                .bottom_0()
                                .left(u(-gap / 2.))
                                .border_l_1()
                                .border_color(tints.line),
                        )
                    })
                    .child(header)
                    .children(
                        adding.map(|(_, line)| div().flex().flex_none().child(line.write.clone())),
                    )
                    .when(!tasks.is_empty(), |lane| {
                        lane.child(column().ml(u(-5.)).children(self.draw_rows(
                            &tasks,
                            Place::Lane,
                            tints,
                            cx,
                        )))
                    })
                    .when(tasks.is_empty() && !is_open, |lane| {
                        lane.child(note(cx.text("todos.desk.free"), 2, tints))
                    })
                    .named(format!("lane {at}")),
            );
        }
        shown
    }
    fn add_to(
        &mut self,
        at: usize,
        date: Option<jiff::civil::Date>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let line = Self::line(self.frame, For::Lane(date), "", window, cx);
        line.write.update(cx, |write, cx| write.focus(window, cx));
        self.adding = Some((at, line));
    }
    pub(super) fn draw_large(
        &self,
        open: &[Task],
        done: &[Task],
        tints: &Tints,
        cx: &mut Context<Self>,
    ) -> Div {
        let (frame, compact) = (self.frame, self.frame.compact);
        let given = [("count", open.len().into())];
        let aside = (!compact).then(|| {
            row()
                .flex_none()
                .justify_center()
                // The page has its padding and its line outside of the 220.
                .w(u(249.))
                .pr(u(28.))
                .border_r_1()
                .border_color(tints.line)
                .child(
                    rings(
                        [(share(done.len(), open.len()), tints.mark)],
                        152.,
                        8.,
                        cx.text_with("todos.desk.left", &given),
                        tints,
                    )
                    .child(figure(open.len().to_string(), 92., &frame))
                    .child(note(
                        cx.text_with("todos.desk.unit", &given),
                        1,
                        tints,
                    )),
                )
        });
        let all: Vec<_> = open.iter().chain(done).cloned().collect();
        let shown = &all[..all.len().min(if compact { 5 } else { 7 })];
        let list = column()
            .flex_1()
            .min_w_0()
            .gap(u(10.))
            .child(
                column()
                    .flex_1()
                    .min_h_0()
                    .children(self.draw_rows(shown, Place::List, tints, cx))
                    .when(all.is_empty(), |list| {
                        list.child(title(cx.text("todos.desk.none"), 3, &frame))
                    }),
            )
            .child(div().flex().flex_none().child(self.line.write.clone()));
        div()
            .flex()
            .size_full()
            .min_h_0()
            .gap(u(28.))
            .children(aside)
            .child(list)
    }
}

/// How much of the day's to-dos is done.
pub(super) fn share(done: usize, open: usize) -> f32 {
    let total = done + open;
    if total == 0 {
        0.
    } else {
        done as f32 / total as f32
    }
}

fn add_button(at: usize, label: SharedString, open: bool, tints: &Tints) -> Stateful<Div> {
    let (said, tints) = (label.clone(), *tints);
    row()
        .id(("add", at))
        .role(Role::Button)
        .aria_label(label)
        .aria_expanded(open)
        .relative()
        .flex_none()
        .justify_center()
        .size(u(28.))
        .rounded_full()
        .when(!tints.sample, |button| button.tab_index(0))
        .cursor_pointer()
        .text_color(tints.soft)
        .when(open, |button| button.bg(tints.fill).text_color(tints.on))
        .hover(move |button| button.bg(tints.fill).text_color(tints.on))
        .focus_visible(move |button| button.bg(tints.fill).text_color(tints.on))
        .tooltip(move |window, cx| Tooltip::new(said.clone()).build(window, cx))
        .child(symbol("add").size(u(18.)))
}
