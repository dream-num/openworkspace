//! What a task is: its name and its day, who has it, where it stands, and what it has in the fields of the project.

use gpui::{
    AnyElement, App, Context, Div, Entity, IntoElement, Render, SharedString, Subscription, Window,
    div, prelude::*, px, relative,
};
use gpui_component::{
    Disableable,
    button::ButtonVariants,
    date_picker::DatePickerState,
    input::{InputEvent, InputState},
};
use jiff::civil::Date;
use ows_ui::{
    MEDIUM, Named, Paints, Route, When, Words, Workspace,
    cut::cut,
    parts::{Off, Worded, column, glyph, row, small_button, small_input, symbol},
    pick::{Day, date_field},
};

use crate::{
    bits::short_time,
    fold::{fold, way, wrong},
    goal::me,
    sources::{Item, TASK},
    work::{
        Work,
        cells::{Cells, Look, cell},
        changes::Edit,
        label,
        tone::{count, icon_of},
    },
};

/// The name and the day while they are written.
struct Writing {
    title: Entity<InputState>,
    due: Entity<DatePickerState>,
    _heard: Subscription,
}
pub struct Properties {
    work: Entity<Work>,
    id: String,
    cells: Entity<Cells>,
    writing: Option<Writing>,
    /// Whether the fields of the project are folded away.
    folded: bool,
    _heard: [Subscription; 2],
}

impl Properties {
    pub fn new(work: Entity<Work>, id: &str, cx: &mut Context<Self>) -> Self {
        let cells = cx.new(|cx| Cells::new(work.clone(), cx));
        Self {
            _heard: [
                cx.observe(&work, |_, _, cx| cx.notify()),
                cx.observe(&cells, |_, _, cx| cx.notify()),
            ],
            work,
            id: id.into(),
            cells,
            writing: None,
            folded: false,
        }
    }
    pub fn is_editing(&self) -> bool {
        self.writing.is_some()
    }
    pub fn stop(&mut self, cx: &mut Context<Self>) {
        self.writing = None;
        cx.notify();
    }
    fn write(&mut self, item: &Item, window: &mut Window, cx: &mut Context<Self>) {
        let before = item.title.clone();
        let title = cx.new(|cx| InputState::new(window, cx).default_value(before));
        title.update(cx, |title, cx| title.focus(window, cx));
        let heard = cx.subscribe_in(&title, window, |this, _, event, window, cx| match event {
            InputEvent::PressEnter { .. } => this.save(window, cx),
            InputEvent::Change => cx.notify(),
            _ => {}
        });
        self.writing = Some(Writing {
            title,
            due: date_field(day_of(item), window, cx),
            _heard: heard,
        });
        cx.notify();
    }
    fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (work, Some(writing)) = (self.work.read(cx), &self.writing) else {
            return;
        };
        let title = writing.title.read(cx).value().trim().to_owned();
        let item = work.task(&self.id).filter(|item| may_write(work, item));
        let Some(item) = item.filter(|_| !title.is_empty() && !work.is_busy(cx)) else {
            return;
        };
        let due = writing.due.read(cx).date().start();
        let edit = Edit {
            title: Some(title),
            due: (due != day_of(item)).then(|| due.map(|day| day.to_string())),
            ..Edit::default()
        };
        let (item, this) = (item.clone(), cx.entity().downgrade());
        self.work.update(cx, |work, cx| {
            work.edit(&item, edit, window, cx, move |_, window, cx| {
                window.defer(cx, move |_, cx| {
                    let _ = this.update(cx, |this, cx| this.stop(cx));
                });
            });
        });
    }

    fn draw_writing(&self, writing: &Writing, cx: &mut Context<Self>) -> Div {
        let is_busy = self.work.read(cx).is_busy(cx);
        let is_empty = writing.title.read(cx).value().trim().is_empty();
        let title = small_input(&writing.title, cx)
            .aria_label(label("title", cx))
            .off(is_busy, cx);
        column()
            .gap(px(10.))
            .child(div().relative().child(title.h(px(36.))).named("task-title"))
            .child(
                row()
                    .gap(px(8.))
                    .text_size(px(13.))
                    .child(label("due", cx))
                    .child(
                        div()
                            .relative()
                            .w(px(190.))
                            .child(Day::new(&writing.due).cleanable(true).disabled(is_busy))
                            .named("task-due"),
                    ),
            )
            .child(
                row()
                    .gap(px(8.))
                    .child(
                        small_button("task-edit-cancel")
                            .worded(label("cancel", cx))
                            .disabled(is_busy)
                            .on_click(cx.listener(|this, _, _, cx| this.stop(cx)))
                            .named("task-edit-cancel"),
                    )
                    .child(
                        small_button("task-edit-save")
                            .primary()
                            .worded(label("save", cx))
                            .disabled(is_busy || is_empty)
                            .on_click(cx.listener(|this, _, window, cx| this.save(window, cx)))
                            .named("task-edit-save"),
                    ),
            )
    }
    fn draw_head(&self, item: &Item, cx: &mut Context<Self>) -> Div {
        if let Some(writing) = &self.writing {
            return self.draw_writing(writing, cx);
        }
        let work = self.work.read(cx);
        let (is_busy, may_edit) = (work.is_busy(cx), work.can_edit());
        let mine = item.assignee.as_ref().is_some_and(|who| who.id == me(cx));
        let asked = item.status == "pending" && mine && may_edit;
        let ends = item.editable && may_edit && ["open", "done"].contains(&item.status.as_str());
        let writes = may_write(work, item);
        let answer = |name: &'static str, text: &str, takes: bool, cx: &mut Context<Self>| {
            let item = item.clone();
            let button = small_button(name).worded(cx.text(text)).disabled(is_busy);
            let press = cx.listener(move |this: &mut Self, _, window, cx| {
                let item = item.clone();
                this.work
                    .update(cx, |work, cx| work.respond(&item, takes, window, cx));
            });
            button.on_click(press).named(name)
        };
        let answers = asked.then(|| {
            [
                answer("task-confirm", "projects.confirm", true, cx),
                answer("task-decline", "projects.decline", false, cx),
            ]
        });
        let end = ends.then(|| {
            let done = item.clone();
            let words = if item.done() { "reopen" } else { "complete" };
            small_button("task-complete")
                .icon(glyph("check_circle").size(px(16.)))
                .worded(label(words, cx))
                .disabled(is_busy)
                .on_click(cx.listener(move |this, _, window, cx| {
                    let done = done.clone();
                    this.work
                        .update(cx, |work, cx| work.complete(&done, window, cx));
                }))
                .named("task-complete")
        });
        let edit = writes.then(|| {
            let item = item.clone();
            small_button("task-edit")
                .icon(glyph("edit").size(px(16.)))
                .worded(label("edit", cx))
                .on_click(cx.listener(move |this, _, window, cx| this.write(&item, window, cx)))
                .named("task-edit")
        });
        column()
            .gap(px(12.))
            .child(
                div()
                    .text_size(px(23.))
                    .line_height(px(30.))
                    .font_weight(MEDIUM)
                    .child(item.title.clone()),
            )
            .child(
                row()
                    .flex_wrap()
                    .gap(px(8.))
                    .children(answers.into_iter().flatten())
                    .children(end)
                    .children(edit),
            )
    }
    /// The conversation a task comes from, or the room of the list it is in.
    fn draw_source(&self, cx: &App) -> Option<Div> {
        if !Workspace::of(cx).has("chat") {
            return None;
        }
        let work = self.work.read(cx);
        let mut bindings = work.current.bindings.iter();
        let bound = bindings
            .find(|one| one.resource.r#type == TASK && one.resource.id == self.id)?
            .task_schedule
            .as_ref()?;
        let source = bound.source.as_ref();
        let source = source.filter(|source| source.r#type == "chat.conversation");
        let room = source
            .map(|source| source.id.clone())
            .or_else(|| bound.space.clone())?;
        let message = source.and_then(|source| source.anchor.as_ref());
        let message = message.filter(|anchor| anchor.kind == "message");
        let thread = message.and_then(|anchor| anchor.thread.as_deref());
        let to = conversation(&room, thread, message.map(|anchor| anchor.id.as_str()));
        let words = cx.text("projects.panel.kind.conversation");
        let name = line(
            "link",
            cx.text("projects.workspace.openSourceLink"),
            row()
                .min_w_0()
                .gap(px(4.))
                .child(way("task-source", words, to, cx))
                .child(
                    symbol("open_in_new")
                        .size(px(14.))
                        .text_color(cx.paint().primary),
                ),
            cx,
        );
        Some(name)
    }
    fn draw_property(&self, item: &Item, key: &str, cx: &App) -> Div {
        let model = &self.work.read(cx).model;
        let icon = icon_of(model.kind(key));
        let value = match (key, item.start) {
            ("due", Some(start)) => {
                let planned = item.end.map(|_| short_time(start, cx).to_string());
                let due = item.due_date.as_ref().map(|due| {
                    let day = due.parse::<Date>();
                    let day = day.map_or_else(|_| due.clone(), |day| cx.clock().date_of(day));
                    cx.text_with("projects.plan.due", &[("date", day.into())])
                        .to_string()
                });
                let words = planned.into_iter().chain(due).collect::<Vec<_>>();
                div()
                    .px(px(7.))
                    .text_size(px(13.))
                    .child(words.join(" \u{b7} "))
                    .into_any_element()
            }
            _ => {
                let place = format!("details {key}");
                let shown = cell(&self.cells, place, item, key, Look::Detail, cx);
                // One that cannot be changed begins where the others do.
                div()
                    .when(
                        !crate::work::cells::may_change(self.work.read(cx), item, key),
                        |shown| shown.px(px(7.)),
                    )
                    .child(shown)
                    .into_any_element()
            }
        };
        line(icon, model.name(key), value, cx)
    }
    fn draw_fields(&self, item: &Item, cx: &mut Context<Self>) -> Option<Div> {
        let keys = self.work.read(cx).model.fields.iter();
        let keys = keys.map(|field| field.id.clone()).collect::<Vec<_>>();
        if keys.is_empty() {
            return None;
        }
        let this = cx.entity().downgrade();
        let turn = move |_: &mut Window, cx: &mut App| {
            let _ = this.update(cx, |this, cx| {
                this.folded = !this.folded;
                cx.notify();
            });
        };
        let many = count(keys.len().to_string(), cx).bg(cx.paint().surface_container);
        let head = fold("task-fields", label("fields", cx), !self.folded, turn, cx);
        let lines = (!self.folded).then(|| {
            let lines = keys.iter().map(|key| self.draw_property(item, key, cx));
            column().children(lines.collect::<Vec<_>>())
        });
        Some(
            crate::fold::part(cx)
                .child(head.child(many).named("task-fields"))
                .children(lines),
        )
    }
}
/// One thing of a task: what it is, and what it is here.
fn line(icon: &str, name: SharedString, value: impl IntoElement, cx: &App) -> Div {
    let paint = cx.paint();
    row()
        .min_h(px(32.))
        .gap(px(8.))
        .text_size(px(13.))
        .child(
            row()
                .w(relative(0.34))
                .flex_none()
                .min_w_0()
                .gap(px(9.))
                .text_color(paint.on_surface_variant)
                .child(symbol(icon).size(px(16.)).flex_none())
                .child(div().min_w_0().truncate().child(cut(name))),
        )
        .child(div().flex_1().min_w_0().child(value))
}
fn day_of(item: &Item) -> Option<Date> {
    item.due_date.as_ref()?.parse().ok()
}
fn may_write(work: &Work, item: &Item) -> bool {
    item.editable && work.can_edit() && item.status == "open"
}
/// A room of the chat, or a message in it.
pub fn conversation(room: &str, thread: Option<&str>, message: Option<&str>) -> Route {
    match (thread, message) {
        (Some(thread), Some(message)) => Route::of(["chat", "c", room, "t", thread, "m", message]),
        (Some(thread), None) => Route::of(["chat", "c", room, "t", thread]),
        (None, Some(message)) => Route::of(["chat", "c", room, "m", message]),
        (None, None) => Route::of(["chat", "c", room]),
    }
}

impl Render for Properties {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let work = self.work.read(cx);
        let Some(item) = work.task(&self.id).cloned() else {
            return div();
        };
        let mut keys = vec!["owner", "due", "priority", "stage", "parentTask"];
        keys.extend(
            work.model
                .progress
                .contains_key(&item.id)
                .then_some("children"),
        );
        keys.extend(work.model.blocked.contains(&item.id).then_some("blocked"));
        let problem = work.problem(cx);
        let head = self.draw_head(&item, cx);
        let lines: Vec<AnyElement> = keys
            .into_iter()
            .map(|key| self.draw_property(&item, key, cx).into_any_element())
            .collect();
        let lines = column().children(self.draw_source(cx)).children(lines);
        column()
            .gap(px(12.))
            .child(head)
            .child(lines)
            .children(self.draw_fields(&item, cx))
            .children(problem.map(|words| wrong(words, cx)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_conversation_opens_at_the_message_a_task_comes_from() {
        let to = conversation("room", Some("root"), Some("one"));
        assert_eq!(to.to_string(), "#/chat/c/room/t/root/m/one");
        assert_eq!(
            conversation("room", None, None).to_string(),
            "#/chat/c/room"
        );
    }
}
