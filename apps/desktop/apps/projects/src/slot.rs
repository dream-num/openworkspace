//! What is said about a task of a project, below the to-do in the app that holds it. That app keeps the dates and the
//! words of the task, and asks for this part by `ows_ui::inside`. The page's side is `EmbeddedDiscussion`.

use gpui::{
    AppContext, Context, Entity, IntoElement, Render, Subscription, Window, div, prelude::*,
};
use ows_ui::{Named, Page, Route};

use crate::{
    discussion::Discussion,
    goal::{Goal, Record},
    prefs::Prefs,
    sources::TASK,
    work::Work,
};

struct Shown {
    task: String,
    goal: Entity<Goal>,
    discussion: Entity<Discussion>,
    _heard: Subscription,
}

pub struct Slot(Option<Shown>);
impl Slot {
    pub fn new(_: &mut Window, _: &mut Context<Self>) -> Self {
        Self(None)
    }
}
impl Page for Slot {
    /// The project's address, with the task in it.
    fn go(&mut self, route: &Route, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(project), Some(task)) = (route.part(2), route.get("task")) else {
            return;
        };
        let known = self.0.as_ref();
        if known.is_some_and(|shown| shown.task == task && shown.goal.read(cx).id == project) {
            return;
        }
        let goal = cx.new(|cx| Goal::new(project.to_owned(), cx));
        let prefs = cx.new(|cx| Prefs::new(project, cx));
        let work = cx.new(|cx| Work::new(goal.clone(), prefs, cx));
        self.0 = Some(Shown {
            _heard: cx.observe(&goal, |_, _, cx| cx.notify()),
            discussion: cx.new(|cx| Discussion::new(work, task, window, cx)),
            task: task.to_owned(),
            goal,
        });
        cx.notify();
    }
}
impl Render for Slot {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Whoever may not open the project, and a task that has left it, see nothing here.
        let shown = self.0.as_ref().filter(|shown| {
            let goal = shown.goal.read(cx).ready();
            goal.is_some_and(|goal| {
                let mut bindings = goal.bindings.iter();
                bindings.any(|one| one.resource.r#type == TASK && one.resource.id == shown.task)
            })
        });
        div().children(shown.map(|shown| {
            div()
                .relative()
                .child(shown.discussion.clone())
                .named("task-discussion")
        }))
    }
}
