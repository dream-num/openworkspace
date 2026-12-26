//! What is done to a to-do where it stands: it shows at once, is said with a way back, and is put back when it fails.

use super::tasks::{Due, Task, day};
use super::{For, Tasks};
use gpui::{App, Context, SharedString, Window};
use jiff::civil::Date;
use ows_api::{
    Capability,
    todos::{
        ItemComplete, ItemCompleteInput, ItemCreate, ItemCreateInput, ItemReopen, ItemReopenInput,
        ItemUpdate, ItemUpdateInput, item_list::Item,
    },
};
use ows_ui::{
    Calls, Words,
    parts::{toast, toast_problem, toast_with},
};

impl Tasks {
    /// Does something in place, one thing at a time, and reads again. `then` hears whether it was done.
    fn run<C: Capability>(
        &mut self,
        id: Option<String>,
        input: C::Input,
        then: impl FnOnce(&mut Self, Option<C::Output>, &mut Window, &mut Context<Self>) + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.frame.sample || self.busy.is_some() {
            return then(self, None, window, cx);
        }
        self.busy = Some(id);
        cx.notify();
        self.ask::<C>(
            input,
            |tile, answer, window, cx| {
                tile.busy = None;
                then(tile, answer, window, cx);
            },
            window,
            cx,
        );
    }
    fn ask<C: Capability>(
        &mut self,
        input: C::Input,
        then: impl FnOnce(&mut Self, Option<C::Output>, &mut Window, &mut Context<Self>) + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        cx.call_in::<C>(window, input, |tile, answer, window, cx| {
            let answer = match answer {
                Ok(answer) => Some(answer),
                Err(error) => {
                    toast_problem(&error, window, cx);
                    None
                }
            };
            then(tile, answer, window, cx);
            tile.read(cx);
            cx.notify();
        });
    }
    /// Says what was done, with a way back.
    fn offer_back(
        text: SharedString,
        back: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let tile = cx.weak_entity();
        let undo = move |window: &mut Window, cx: &mut App| {
            let _ = tile.update(cx, |tile, cx| back(tile, window, cx));
        };
        toast_with(text, cx.text("ui.undo"), undo, window, cx);
    }
    pub(super) fn toggle(&mut self, task: &Task, window: &mut Window, cx: &mut Context<Self>) {
        let (id, title) = (task.id.clone(), task.title.clone());
        if !task.done {
            return self.finish(task, window, cx);
        }
        let input = ItemReopenInput { item: id.clone() };
        let task = task.clone();
        let then = move |tile: &mut Self,
                         taken: Option<_>,
                         window: &mut Window,
                         cx: &mut Context<Self>| {
            if taken.is_some() {
                tile.reopened(&task);
                let text = cx.text_with("todos.desk.again", &[("title", title.into())]);
                toast(text, window, cx);
            }
        };
        self.run::<ItemReopen>(Some(id), input, then, window, cx);
    }
    fn finish(&mut self, task: &Task, window: &mut Window, cx: &mut Context<Self>) {
        // Whether its open steps are finished too is for the person to say, on its page.
        if task.steps {
            return self.go(Some(&task.id), window, cx);
        }
        let input = ItemCompleteInput {
            item: task.id.clone(),
            ..Default::default()
        };
        let task = task.clone();
        let id = Some(task.id.clone());
        let then = move |tile: &mut Self,
                         taken: Option<_>,
                         window: &mut Window,
                         cx: &mut Context<Self>| {
            if taken.is_none() {
                return;
            }
            let done = Task {
                done: true,
                ..task.clone()
            };
            tile.ticked.insert(0, done);
            let title = task.title.clone();
            let text = cx.text_with("todos.desk.done", &[("title", title.into())]);
            let back = move |tile: &mut Self, window: &mut Window, cx: &mut Context<Self>| {
                let input = ItemReopenInput {
                    item: task.id.clone(),
                };
                let task = task.clone();
                let then = move |tile: &mut Self,
                                 taken: Option<_>,
                                 _: &mut Window,
                                 _: &mut Context<Self>| {
                    if taken.is_some() {
                        tile.reopened(&task);
                    }
                };
                tile.ask::<ItemReopen>(input, then, window, cx);
            };
            Self::offer_back(text, back, window, cx);
        };
        self.run::<ItemComplete>(id, input, then, window, cx);
    }
    fn reopened(&mut self, task: &Task) {
        self.ticked.retain(|one| one.id != task.id);
        if let Some(done) = self.done.ready_mut() {
            done.retain(|one| one.id != task.id);
        }
        if let Some(open) = self.open.ready_mut() {
            open.retain(|one| one.id != task.id);
            open.push(Task {
                done: false,
                ..task.clone()
            });
        }
    }
    /// Shows a to-do as it is now, before it is read again.
    fn put(&mut self, task: &Task) {
        let open = self.open.ready_mut().into_iter().flatten();
        for one in open.filter(|one| one.id == task.id) {
            *one = task.clone();
        }
    }
    /// Puts a to-do on another day, at the time it has.
    pub(super) fn shift(
        &mut self,
        task: &Task,
        date: Option<Date>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let due = date.map(|date| Due {
            date,
            time: task.due.as_ref().and_then(|due| due.time.clone()),
            zone: task.due.as_ref().and_then(|due| due.zone.clone()),
        });
        let (was, now) = (
            task.clone(),
            Task {
                due,
                ..task.clone()
            },
        );
        let input = dated(&now);
        let then = move |tile: &mut Self,
                         taken: Option<_>,
                         window: &mut Window,
                         cx: &mut Context<Self>| {
            if taken.is_none() {
                return;
            }
            tile.put(&now);
            let title = ("title", now.title.clone().into());
            let text = match date {
                Some(date) => {
                    let when = day(date, tile.today, true, cx);
                    cx.text_with("todos.desk.moved", &[title, ("when", when.into())])
                }
                None => cx.text_with("todos.desk.undated", &[title]),
            };
            Self::offer_back(text, Self::put_back(was, dated), window, cx);
        };
        self.run::<ItemUpdate>(Some(task.id.clone()), input, then, window, cx);
    }
    pub(super) fn rename(
        &mut self,
        task: &Task,
        title: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (was, now) = (
            task.clone(),
            Task {
                title: title.into(),
                ..task.clone()
            },
        );
        let input = titled(&now);
        let then = move |tile: &mut Self,
                         taken: Option<_>,
                         window: &mut Window,
                         cx: &mut Context<Self>| {
            tile.told(&For::Title(now.id.clone()), taken.is_some(), window, cx);
            if taken.is_some() {
                tile.put(&now);
                let text = cx.text_with("todos.desk.renamed", &[("title", now.title.into())]);
                Self::offer_back(text, Self::put_back(was, titled), window, cx);
            }
        };
        self.run::<ItemUpdate>(Some(task.id.clone()), input, then, window, cx);
    }
    /// Makes one thing about a to-do what it was.
    fn put_back(
        was: Task,
        input: fn(&Task) -> ItemUpdateInput,
    ) -> impl Fn(&mut Self, &mut Window, &mut Context<Self>) {
        move |tile, window, cx| {
            let (input, was) = (input(&was), was.clone());
            let then =
                move |tile: &mut Self, taken: Option<_>, _: &mut Window, _: &mut Context<Self>| {
                    if taken.is_some() {
                        tile.put(&was);
                    }
                };
            tile.ask::<ItemUpdate>(input, then, window, cx);
        }
    }
    pub(super) fn add(
        &mut self,
        title: String,
        date: Option<Date>,
        what: For,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let input = ItemCreateInput {
            title: title.clone(),
            due: date.map(|date| Some(date.to_string())),
            ..Default::default()
        };
        let then = move |tile: &mut Self,
                         taken: Option<Item>,
                         window: &mut Window,
                         cx: &mut Context<Self>| {
            tile.told(&what, taken.is_some(), window, cx);
            if let (Some(made), Some(open)) = (taken, tile.open.ready_mut()) {
                let due = date.map(|date| Due {
                    date,
                    time: None,
                    zone: None,
                });
                open.push(Task::new(made.id, title, due, made.position));
            }
        };
        self.run::<ItemCreate>(None, input, then, window, cx);
    }
}

fn dated(task: &Task) -> ItemUpdateInput {
    let due = task.due.as_ref();
    let written = due.map(|due| match &due.time {
        Some(time) => format!("{}T{time}", due.date),
        None => due.date.to_string(),
    });
    let zone = due.filter(|due| due.time.is_some());
    ItemUpdateInput {
        item: task.id.clone(),
        due: Some(written),
        due_time_zone: zone.and_then(|due| due.zone.clone()),
        ..Default::default()
    }
}

fn titled(task: &Task) -> ItemUpdateInput {
    ItemUpdateInput {
        item: task.id.clone(),
        title: Some(task.title.to_string()),
        ..Default::default()
    }
}
