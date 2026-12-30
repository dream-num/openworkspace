//! One task as its project shows it: what it is, what it has in the fields of the project, what was said of it, and when
//! it is worked on. The page's drawer is `TaskTiming` in `ProjectSchedule.tsx`; here it is one too, and it stays
//! while the open view is walked through.

mod history;
mod properties;
mod related;
pub(crate) mod timing;

use gpui::{
    App, Context, Entity, FontWeight, IntoElement, Render, Subscription, Window, div, prelude::*,
    px,
};
use gpui_component::{Disableable, WindowExt, button::ButtonVariants};
use ows_ui::{
    MEDIUM, Named, Paints, Sides, Words,
    parts::{bare, button, column, drawer, drawer_body, icon_button, quiet, quiet_cut, row},
    written::Keeps,
};

use crate::{
    discussion::Discussion,
    fold::wrong,
    handoff::Handoff,
    sources::{Item, Kind},
    work::{Work, label},
};
use history::History;
use properties::Properties;
pub use properties::conversation;
use related::Related;
use timing::Timing;
pub use timing::written_time;

const WIDE: f32 = 480.;
const SPLIT: f32 = 1100.;

/// The parts of the task that is shown. Another task has parts of its own.
struct Parts {
    id: String,
    properties: Entity<Properties>,
    handoff: Entity<Handoff>,
    related: Entity<Related>,
    discussion: Entity<Discussion>,
    timing: Entity<Timing>,
    history: Entity<History>,
    _heard: [Subscription; 5],
}
struct Details {
    work: Entity<Work>,
    parts: Parts,
    /// It is closed once, also when the task goes while something else closes it.
    half: bool,
    gone: bool,
    _heard: Subscription,
}

/// Opens a task of the project. From it lead ways to the ones before and after it in the open view.
pub fn open(work: &Entity<Work>, id: &str, window: &mut Window, cx: &mut App) {
    let found = work.read(cx).task(id);
    let Some(task) = found.filter(|one| one.kind == Kind::Task).cloned() else {
        return;
    };
    // What went wrong before belongs to something else.
    work.update(cx, |work, cx| work.fail(None, cx));
    let details = cx.new(|cx| Details::new(work.clone(), &task, window, cx));
    window.open_dialog(cx, move |dialog, window, cx| {
        let room = f32::from(ows_ui::frame::inner(window).size.width);
        let split = room >= SPLIT;
        let width = if split && details.read(cx).half {
            room / 2.
        } else {
            WIDE
        };
        let head = details.update(cx, |details, cx| {
            details.draw_head(split, cx).into_any_element()
        });
        let foot = details.update(cx, |details, cx| details.draw_foot(cx));
        let id = details.read(cx).parts.id.clone();
        let asked = details.clone();
        let id = gpui::SharedString::from(format!("details of {id}"));
        let body = drawer_body(id, foot.is_some(), details.clone(), window, cx);
        let dialog = drawer(dialog, head, width, window, cx)
            .leaves(move |_, cx| asked.update(cx, Details::may_close))
            .child(body.named("details"));
        match foot {
            Some(foot) => dialog.footer(foot),
            None => dialog,
        }
    });
}

impl Parts {
    fn new(
        work: &Entity<Work>,
        task: &Item,
        window: &mut Window,
        cx: &mut Context<Details>,
    ) -> Self {
        let id = task.id.as_str();
        let properties = cx.new(|cx| Properties::new(work.clone(), id, cx));
        let handoff = cx.new(|cx| Handoff::new(work.clone(), id, cx));
        let related = cx.new(|cx| Related::new(work.clone(), id, cx));
        let discussion = cx.new(|cx| Discussion::new(work.clone(), id, window, cx));
        let timing = cx.new(|cx| Timing::new(work.clone(), task, window, cx));
        let history = cx.new(|_| History::new(id, task.creator.clone()));
        let heard = [
            cx.observe(&properties, |_, _, cx| cx.notify()),
            cx.observe(&related, |_, _, cx| cx.notify()),
            cx.observe(&timing, |_, _, cx| cx.notify()),
            cx.observe(&history, |_, _, cx| cx.notify()),
            cx.subscribe_in(&timing, window, |this, _, _: &timing::Saved, window, cx| {
                this.close(window, cx);
            }),
        ];
        Self {
            id: id.into(),
            properties,
            handoff,
            related,
            discussion,
            timing,
            history,
            _heard: heard,
        }
    }
}
impl Details {
    fn new(work: Entity<Work>, task: &Item, window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            parts: Parts::new(&work, task, window, cx),
            _heard: cx.observe_in(&work, window, |this, work, window, cx| {
                if work.read(cx).task(&this.parts.id).is_none() {
                    this.close(window, cx);
                }
                cx.notify();
            }),
            work,
            half: false,
            gone: false,
        }
    }
    fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !std::mem::replace(&mut self.gone, true) {
            window.close_dialog(cx);
        }
    }
    fn is_busy(&self, cx: &App) -> bool {
        self.parts.timing.read(cx).busy || self.work.read(cx).is_busy(cx)
    }
    /// Escape leaves the name that is written first, and the task after it.
    fn may_close(&mut self, cx: &mut Context<Self>) -> bool {
        if self.is_busy(cx) {
            return false;
        }
        let properties = &self.parts.properties;
        if properties.read(cx).is_editing() {
            properties.update(cx, Properties::stop);
            return false;
        }
        self.gone = true;
        true
    }
    /// The task before or after this one in the open view.
    fn beside(&self, by: isize, cx: &App) -> Option<String> {
        beside(&self.work.read(cx).items, &self.parts.id, by)
    }
    fn go(&mut self, by: isize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.beside(by, cx) else {
            return;
        };
        let task = self.work.read(cx).task(&id).cloned();
        if let Some(task) = task {
            self.work.update(cx, |work, cx| work.fail(None, cx));
            self.parts = Parts::new(&self.work, &task, window, cx);
            cx.notify();
        }
    }

    fn draw_head(&self, split: bool, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let paint = cx.paint();
        let (properties, timing) = (&self.parts.properties, self.parts.timing.read(cx));
        // Another task would throw away what is written.
        let holds = properties.read(cx).is_editing() || self.is_busy(cx) || timing.is_changed(cx);
        let ways = [
            (
                "task-previous",
                "chevron_left",
                "projects.plan.previousTask",
                -1,
            ),
            ("task-next", "chevron_right", "projects.plan.nextTask", 1),
        ];
        let ways = ways.map(|(name, icon, words, by)| {
            icon_button(name, icon, cx.text(words))
                .disabled(holds || self.beside(by, cx).is_none())
                .on_click(cx.listener(move |this, _, window, cx| this.go(by, window, cx)))
                .named(name)
        });
        let expand = split.then(|| {
            let (icon, text) = if self.half {
                ("fullscreen_exit", "restorePanel")
            } else {
                ("view_column_2", "halfPanel")
            };
            icon_button("task-width", icon, label(text, cx))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.half = !this.half;
                    cx.notify();
                }))
                .named("task-width")
        });
        let project = self.work.read(cx).current.title.clone();
        row()
            .gap(px(12.))
            // The largest words are the name of the task beneath.
            .child(
                div()
                    .flex_none()
                    .text_size(px(14.))
                    .line_height(px(20.))
                    .font_weight(MEDIUM)
                    .child(label("taskDetails", cx)),
            )
            .child(
                div()
                    .flex_none()
                    .w(px(1.))
                    .h(px(20.))
                    .bg(paint.outline_variant),
            )
            .child(
                quiet_cut(project, cx)
                    .flex_1()
                    .text_size(px(13.))
                    .font_weight(FontWeight::NORMAL),
            )
            .child(
                row()
                    .flex_none()
                    .gap(px(4.))
                    .children(ways)
                    .children(expand),
            )
    }
    /// What saves the times, once they are others.
    fn draw_foot(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let timing = self.parts.timing.read(cx);
        let shown = self.is_editable(cx)
            && timing.is_changed(cx)
            && !self.parts.properties.read(cx).is_editing();
        if !shown {
            return None;
        }
        let (is_busy, is_wrong) = (self.is_busy(cx), timing.is_wrong(cx));
        let save = self.parts.timing.clone();
        Some(
            row()
                .w_full()
                .pb(px(12.))
                .gap(px(8.))
                .child(quiet(cx.text("projects.plan.timing"), cx).flex_1())
                .child(
                    bare(button("timing-cancel"), cx)
                        .label(label("cancel", cx))
                        .disabled(is_busy)
                        .on_click(cx.listener(|this, _, window, cx| this.close(window, cx)))
                        .named("timing-cancel"),
                )
                .child(
                    button("timing-save")
                        .primary()
                        .label(cx.text("projects.save"))
                        .disabled(is_busy || is_wrong)
                        .on_click(move |_, window, cx| {
                            save.update(cx, |timing, cx| timing.save(window, cx));
                        })
                        .named("timing-save"),
                ),
        )
    }
    fn is_editable(&self, cx: &App) -> bool {
        let work = self.work.read(cx);
        let task = work.task(&self.parts.id);
        task.is_some_and(|task| work.can_edit() && task.editable && task.status == "open")
    }
}
/// The task that stands so many after another among those that are shown. Events are passed over.
fn beside(items: &[Item], id: &str, by: isize) -> Option<String> {
    let tasks = items.iter().filter(|item| item.kind == Kind::Task);
    let tasks = tasks.map(|item| item.id.as_str()).collect::<Vec<_>>();
    let at = tasks.iter().position(|one| *one == id)?;
    let found = tasks.get(at.checked_add_signed(by)?)?;
    Some((*found).to_owned())
}
impl Render for Details {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(task) = self.work.read(cx).task(&self.parts.id).cloned() else {
            return div();
        };
        let is_editable = self.is_editable(cx);
        let parts = &self.parts;
        let held = parts.timing.read(cx).busy || parts.properties.read(cx).is_editing();
        parts.timing.update(cx, |timing, cx| timing.hold(held, cx));
        let (acts, context, meetings) = parts.related.update(cx, |related, cx| {
            (
                related.draw_acts(&task, cx),
                related.draw_context(&task, cx),
                related.draw_meetings(&task, cx),
            )
        });
        let error = parts.timing.read(cx).error.clone();
        column()
            .gap(px(12.))
            // The bar at the edge does not lie on what stands there.
            .pe(px(4.))
            .child(parts.properties.clone())
            .child(parts.handoff.clone())
            .child(acts)
            .children(context)
            .child(parts.discussion.clone())
            .children(meetings)
            .children(is_editable.then(|| parts.timing.clone()))
            .child(parts.history.clone())
            .children(error.map(|words| wrong(words, cx)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tasks_beside_one_are_those_of_the_open_view() {
        let item = |id: &str, kind: Kind| Item {
            id: id.into(),
            kind,
            ..Item::default()
        };
        let all = [
            item("a", Kind::Task),
            item("event", Kind::Event),
            item("b", Kind::Task),
        ];
        assert_eq!(beside(&all, "a", 1).as_deref(), Some("b"));
        assert_eq!(beside(&all, "b", -1).as_deref(), Some("a"));
        assert_eq!(beside(&all, "a", -1), None);
        assert_eq!(beside(&all, "b", 1), None);
        // One the view does not show has none.
        assert_eq!(beside(&all, "elsewhere", 1), None);
    }
}
