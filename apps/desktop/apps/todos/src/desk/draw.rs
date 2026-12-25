//! How the to-dos stand on the desk (`modules/calendar/client/tasks-widget.css`).

use super::{
    For, Tasks,
    lists::share,
    tasks::{Task, after, day, offer, offered},
};
use gpui::{
    AnyElement, ClickEvent, Context, Div, FontWeight, IntoElement, Render, Role, SharedString,
    Stateful, Window, div, prelude::*, px,
};
use gpui_component::{
    button::{ButtonCustomVariant, ButtonVariants},
    menu::{DropdownMenu, PopupMenuItem},
    tooltip::Tooltip,
};
use ows_ui::{
    Loaded, MEDIUM, Named, Paints, Words,
    desk::{
        Act, Size, Tints, act, body, empty, head, note, problem, rings, says, text, title, u, waits,
    },
    parts::{base_button, column, row, symbol},
};

/// Where a row stands.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Place {
    /// In the long list, where its day is said.
    List,
    /// In a span of time, where there is only room to change it.
    Lane,
}

impl Tasks {
    /// What leads to a to-do, or to all of them.
    pub(super) fn leads(
        &self,
        name: impl Into<SharedString>,
        label: impl Into<SharedString>,
        id: Option<&str>,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let id = id.map(str::to_owned);
        div()
            .id(name.into())
            .role(Role::Link)
            .aria_label(label)
            .relative()
            .min_w_0()
            .when(!self.frame.sample, |link| link.tab_index(0))
            .cursor_pointer()
            .on_click(cx.listener(move |tile, _, window, cx| {
                tile.go(id.as_deref(), window, cx);
            }))
    }
    pub(super) fn is_busy(&self, task: &Task) -> bool {
        let busy = self.busy.as_ref().and_then(Option::as_ref);
        busy.is_some_and(|busy| *busy == task.id)
    }

    /// The day of a to-do, from which it is moved or worded better.
    pub(super) fn when(
        &self,
        task: &Task,
        place: Place,
        tints: &Tints,
        cx: &Context<Self>,
    ) -> Option<Div> {
        if task.done || task.read_only {
            return None;
        }
        let bare = place == Place::Lane;
        let ink = if task.is_late(self.today) {
            cx.paint().error
        } else {
            tints.soft
        };
        let name = format!("when {}", task.title);
        let given = [("title", task.title.clone().into())];
        let label = cx.text_with("todos.desk.change", &given);
        let look = ButtonCustomVariant::new(cx)
            .foreground(ink)
            .hover(tints.press)
            .active(tints.press);
        let shown = match task.date().filter(|_| !bare) {
            Some(date) => says(day(date, self.today, false, cx), 1, 13., 18.).text_color(ink),
            None => div().child(symbol("calendar_month").size(u(18.)).text_color(ink)),
        };
        let (tile, task, today) = (cx.entity(), task.clone(), self.today);
        let menu = base_button(SharedString::from(format!("when {}", task.id)))
            .custom(look)
            .h(u(32.))
            .min_w(u(32.))
            .px(u(if bare { 0. } else { 10. }))
            // As round as it can be, whatever its size.
            .rounded(px(99.))
            .font_weight(FontWeight::NORMAL)
            .accessibility_label(label)
            .tab_stop(!tints.sample)
            .child(shown)
            .dropdown_menu(move |mut menu, _, cx| {
                let item = |name: String, text: SharedString| {
                    let read = text.clone();
                    PopupMenuItem::element(move |_, _| {
                        div().relative().child(text.clone()).named(name.clone())
                    })
                    .accessibility_label(read)
                };
                let does = |then: fn(
                    &mut Tasks,
                    &Task,
                    Option<jiff::civil::Date>,
                    &mut Window,
                    &mut Context<Tasks>,
                ),
                            date| {
                    let (tile, task) = (tile.clone(), task.clone());
                    move |_: &ClickEvent, window: &mut Window, cx: &mut gpui::App| {
                        tile.update(cx, |tile, cx| then(tile, &task, date, window, cx));
                    }
                };
                for date in offered(today) {
                    let words = offer(date, today, cx);
                    menu = menu.item(
                        item(format!("day {date}"), words)
                            .checked(task.date() == Some(date))
                            .on_click(does(Tasks::shift, Some(date))),
                    );
                }
                menu.item(
                    item("no-date".into(), cx.text("todos.desk.noDate"))
                        .checked(task.due.is_none())
                        .on_click(does(Tasks::shift, None)),
                )
                .separator()
                .item(
                    item("change-title".into(), cx.text("todos.desk.rename")).on_click(does(
                        |tile, task, _, window, cx| tile.edit(task, window, cx),
                        None,
                    )),
                )
                .item(
                    item("open-task".into(), cx.text("todos.desk.open")).on_click(does(
                        |tile, task, _, window, cx| tile.go(Some(&task.id), window, cx),
                        None,
                    )),
                )
            });
        Some(div().relative().flex_none().child(menu).named(name))
    }
    fn edit(&mut self, task: &Task, window: &mut Window, cx: &mut Context<Self>) {
        let line = Self::line(
            self.frame,
            For::Title(task.id.clone()),
            &task.title,
            window,
            cx,
        );
        // The menu gives the focus back when it closes, which is after this.
        let write = line.write.clone();
        window.defer(cx, move |window, cx| {
            write.update(cx, |write, cx| write.focus(window, cx));
        });
        self.editing = Some((task.id.clone(), line));
        cx.notify();
    }

    fn draw_icon(&self, open: &[Task], done: usize, tints: &Tints, cx: &Context<Self>) -> Div {
        let compact = self.frame.compact;
        let label = cx.text_with("todos.desk.left", &[("count", open.len().into())]);
        let due = self.due(open);
        let more = if due > 0 {
            cx.text_with("todos.desk.dueToday", &[("count", due.into())])
        } else {
            cx.text("todos.desk.noneToday")
        };
        let count = title(open.len().to_string(), 1, &self.frame).font_weight(MEDIUM);
        let whole = self
            .leads("tasks", label, None, cx)
            .flex_1()
            .m(u(-8.))
            .rounded(u(16.))
            .flex()
            .items_center()
            .justify_center()
            .gap(u(12.))
            .child(
                rings(
                    [(share(done, open.len()), tints.mark)],
                    if compact { 54. } else { 62. },
                    11.,
                    "",
                    tints,
                )
                .child(count),
            )
            .when(!compact, |whole| {
                whole.child(
                    column()
                        .min_w_0()
                        .child(head(cx.text("todos.desk.word")))
                        .child(note(more, 1, tints)),
                )
            });
        div().flex().flex_1().min_h_0().child(whole.named("tasks"))
    }

    fn draw_small(
        &self,
        open: &[Task],
        done: usize,
        tints: &Tints,
        cx: &Context<Self>,
    ) -> Vec<AnyElement> {
        let (frame, compact) = (self.frame, self.frame.compact);
        let Some(task) = open.first() else {
            let words = cx.text(if done > 0 {
                "todos.desk.allDone"
            } else {
                "todos.desk.none"
            });
            let line = self.line.write.clone().into_any_element();
            return vec![empty(words, None, Some(line), &frame, tints).into_any_element()];
        };
        let editing = (self.editing.as_ref()).is_some_and(|(id, _)| *id == task.id);
        let top = if editing {
            column()
                .flex_1()
                .justify_center()
                .child(self.draw_row(task, Place::List, tints, cx))
        } else {
            self.draw_first(task, tints, cx)
        };
        let near = task.date().is_some_and(|date| date <= self.today);
        // Today's work as a row of parts; without anything due today there is no end to count towards.
        let parts = if near { self.due(open) + done } else { 0 };
        let row_of = (parts > 1).then(|| {
            let given = [("place", (done + 1).into()), ("total", parts.into())];
            let label = cx.text_with("todos.desk.place", &given);
            let half = ows_ui::look::over(tints.mark, 0.45, tints.tile);
            let parts = (0..parts.min(12)).map(|at| {
                let color = match at.cmp(&done) {
                    std::cmp::Ordering::Less => tints.mark,
                    std::cmp::Ordering::Equal => half,
                    std::cmp::Ordering::Greater => tints.line,
                };
                div().flex_1().h(u(4.)).rounded(u(2.)).bg(color)
            });
            row()
                .id("parts")
                .role(Role::Image)
                .aria_label(label)
                .relative()
                .flex_1()
                .min_w_0()
                .max_w(u(190.))
                .gap(u(4.))
                .children(parts)
                .named("parts")
        });
        let shift = (!compact && !task.read_only).then(|| {
            let (id, words, date) = if near {
                ("tomorrow", "todos.desk.doTomorrow", after(self.today, 1))
            } else {
                ("today", "todos.desk.doToday", self.today)
            };
            let task = task.clone();
            act(id, cx.text(words), Act::Tonal, &frame, tints)
                .off(self.busy.is_some())
                .on_click(cx.listener(move |tile, _, window, cx| {
                    tile.shift(&task, Some(date), window, cx);
                }))
        });
        let foot = row()
            .flex_none()
            .min_h(u(if compact { 8. } else { 36. }))
            .gap(u(12.))
            .children(row_of)
            .children(shift.map(|shift| div().flex_none().ml_auto().child(shift)));
        vec![top.into_any_element(), foot.into_any_element()]
    }
    /// The one thing to do, with a large circle that shows what a press does.
    fn draw_first(&self, task: &Task, tints: &Tints, cx: &Context<Self>) -> Div {
        let (frame, compact) = (self.frame, self.frame.compact);
        let given = [("title", task.title.clone().into())];
        let label = cx.text_with("todos.desk.finish", &given);
        let ticked = task.clone();
        let busy = self.is_busy(task);
        let large = large_check(label, if compact { 32. } else { 40. }, busy, tints)
            .mt(u(-4.))
            .on_click(cx.listener(move |tile, _, window, cx| tile.toggle(&ticked, window, cx)))
            .named(format!("check {}", task.title));
        let due = task.date().map(|date| {
            if task.is_late(self.today) {
                let when = day(date, self.today, false, cx);
                text(
                    cx.text_with("todos.desk.was", &[("when", when.into())]),
                    1,
                    tints,
                )
                .text_color(cx.paint().error)
            } else {
                text(day(date, self.today, true, cx), 1, tints)
            }
        });
        let words = column()
            .min_w_0()
            .child(
                self.leads("first", task.title.clone(), Some(&task.id), cx)
                    .child(title(task.title.clone(), 2, &frame))
                    .named(format!("task {}", task.title)),
            )
            .children(due.map(|due| due.mt(u(5.))));
        div()
            .flex()
            .flex_1()
            .min_h_0()
            .map(|place| {
                if compact {
                    place.flex_col().items_start().gap(u(8.))
                } else {
                    place.items_start().gap(u(14.))
                }
            })
            .child(large)
            .child(words)
    }
}

/// The circle of the one thing to do. Its mark stands there faintly before the pointer comes, as the kit's do not.
fn large_check(label: SharedString, size: f32, busy: bool, tints: &Tints) -> Stateful<Div> {
    let ink = tints.mark;
    let said = label.clone();
    row()
        .id("first-check")
        .group("first-check")
        .role(Role::CheckBox)
        .aria_label(label)
        .aria_selected(false)
        .relative()
        .flex_none()
        .justify_center()
        .size(u(size))
        .rounded_full()
        .border(u(2.))
        .border_color(ink)
        .tooltip(move |window, cx| Tooltip::new(said.clone()).build(window, cx))
        .when(!busy, |check| check.cursor_pointer())
        .when(!busy && !tints.sample, |check| check.tab_index(0))
        .hover(move |check| check.bg(ink.opacity(0.12)))
        .focus_visible(move |check| check.bg(ink.opacity(0.12)))
        .child(
            div()
                .opacity(0.28)
                .group_hover("first-check", |mark| mark.opacity(1.))
                .child(
                    symbol("check")
                        .size(u((size * 0.62).round()))
                        .text_color(ink),
                ),
        )
}

impl Render for Tasks {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (frame, tints) = (self.frame, self.frame.tints(cx));
        let shown = body(&frame, &tints, false);
        match (&self.open, &self.done) {
            (Loaded::Failed(_), _) | (_, Loaded::Failed(_)) => {
                let retry = cx.listener(|tile: &mut Self, _, _, cx| tile.retry(cx));
                return shown.child(problem(&frame, retry, cx));
            }
            (Loaded::Ready(_), Loaded::Ready(_)) => {}
            _ => return shown.child(waits(cx)),
        }
        let (open, done) = (self.left(), self.finished());
        match frame.size {
            Size::Icon => shown.child(self.draw_icon(&open, done.len(), &tints, cx)),
            Size::Small => shown.children(self.draw_small(&open, done.len(), &tints, cx)),
            Size::Medium => shown.child(self.draw_lanes(&open, &tints, cx)),
            _ => shown.child(self.draw_large(&open, &done, &tints, cx)),
        }
    }
}
