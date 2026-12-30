//! What the person's secretary does because they asked it here: itself (decision 0153), or an agent program on their own
//! computer (decision 0152). Only they are given it, so it is kept apart from the messages. The assistant's app draws
//! the window of each.

use crate::{given::Given, secretary, timeline::Timeline, wire::Post};
use gpui::{
    AnyElement, App, AppContext, Context, Entity, IntoElement, ParentElement, Styled, Subscription,
    Task, WeakEntity, div, px,
};
use ows_api::copilot::{DeviceWorkList, DeviceWorkListInput};
use ows_ui::{
    Calls, News, Workspace,
    program::{self, Host, Shown, Work},
};
use std::{
    collections::{HashMap, HashSet},
    rc::Rc,
    time::Duration,
};

/// How often it is asked again while one goes on, as the page does: `PROGRAM_WORK_LOOK_MS`.
const LOOK: Duration = Duration::from_secs(2);

/// The work of one conversation, newest first.
pub struct Works {
    room: String,
    all: Vec<Work>,
    asked: usize,
    shown: usize,
    again: Option<Task<()>>,
    _live: Subscription,
}

impl Works {
    fn new(room: String, cx: &mut Context<Self>) -> Self {
        let live = cx.subscribe(&Workspace::hub(cx), |this, _, news, cx| {
            let concerns = match news {
                News::Event(event) => {
                    let kinds = ["copilot.device.", "copilot.run.", "workspace.request."];
                    kinds.iter().any(|kind| event.kind.starts_with(kind))
                }
                News::Reread | News::Online(true) => true,
                _ => false,
            };
            if concerns {
                this.look(cx);
            }
        });
        let mut this = Self {
            room,
            all: vec![],
            asked: 0,
            shown: 0,
            again: None,
            _live: live,
        };
        this.look(cx);
        this
    }

    pub fn look(&mut self, cx: &mut Context<Self>) {
        self.asked += 1;
        let turn = self.asked;
        let input = DeviceWorkListInput {
            app: "chat".into(),
            place: self.room.clone(),
        };
        cx.call::<DeviceWorkList>(input, move |this, answer, cx| {
            // Without a connection what was known last stays. Of two answers that were under way, the one to the later
            // question counts.
            if let Ok(answer) = answer
                && turn > this.shown
            {
                this.shown = turn;
                if this.all != answer.work {
                    this.all = answer.work;
                    cx.notify();
                }
            }
            let goes_on = this.all.iter().any(goes);
            this.again = goes_on.then(|| {
                cx.spawn(async move |this, cx| {
                    cx.background_executor().timer(LOOK).await;
                    _ = this.update(cx, |this, cx| this.look(cx));
                })
            });
        });
    }
}

/// The work of the conversations that are open, by the conversation: its threads share it.
#[derive(Default)]
pub struct Open(HashMap<String, WeakEntity<Works>>);
impl Open {
    fn of<T: 'static>(&mut self, room: &str, cx: &mut Context<T>) -> Entity<Works> {
        self.0.retain(|_, works| works.upgrade().is_some());
        if let Some(works) = self.0.get(room).and_then(WeakEntity::upgrade) {
            return works;
        }
        let works = cx.new(|cx| Works::new(room.to_owned(), cx));
        self.0.insert(room.to_owned(), works.downgrade());
        works
    }
}

/// The windows of one timeline, by the message under which each stands.
#[derive(Default)]
pub struct Windows {
    works: Option<(Entity<Works>, Subscription)>,
    shown: HashMap<String, Shown>,
    /// Those that the person opened or folded away.
    chosen: HashMap<String, bool>,
}

fn goes(work: &Work) -> bool {
    matches!(work.state.as_str(), "running" | "waiting")
}
/// A question and the end are matters of their own, whatever was opened or folded away before them.
fn matter(work: &Work) -> String {
    let at = match &work.ask {
        Some(ask) => &ask.id,
        None if goes(work) => "",
        None => &work.state,
    };
    format!("{} {at}", work.item)
}

/// How it stands with what the person asked for with a message.
pub struct Doing {
    pub goes: bool,
    pub failed: bool,
    /// A program on one of their computers does it.
    pub elsewhere: bool,
    /// Its window is in sight.
    pub open: bool,
}
impl Windows {
    /// A program's window is there from the start, and stays as one line once it is over. The secretary's own is opened
    /// from the dots beside its face and gives its place to the draft. A question or a failure is in sight by itself.
    fn doing(&self, work: &Work) -> Doing {
        let (goes, elsewhere) = (goes(work), work.device_name.is_some());
        let failed = work.state == "failed";
        let chosen = || self.chosen.get(&matter(work)).copied();
        let open = elsewhere && !goes
            || chosen().unwrap_or(elsewhere || failed || work.state == "waiting");
        Doing {
            goes,
            failed,
            elsewhere,
            open,
        }
    }
}

impl Timeline {
    /// Follows what is done for the person here, as long as their secretary may be asked at all. That is settled in the
    /// conversation's settings, so it changes while the conversation is open.
    pub fn follow_work(&mut self, cx: &mut Context<Self>) {
        let may = self.room.secretary.is_some() && Workspace::of(cx).has("copilot");
        if !may || program::drawn().is_none() {
            self.windows.works = None;
            for item in std::mem::take(&mut self.windows.shown).into_keys() {
                self.measure(&item, cx);
            }
            return;
        }
        if self.windows.works.is_some() {
            return;
        }
        let room = self.room.id.clone();
        let works = self.book.update(cx, |book, cx| book.at_work.of(&room, cx));
        let changes = cx.observe(&works, |this, _, cx| this.work_changed(cx));
        self.windows.works = Some((works, changes));
        self.work_changed(cx);
    }

    fn work_changed(&mut self, cx: &mut Context<Self>) {
        let (Some(draws), Some((works, _))) = (program::drawn(), &self.windows.works) else {
            return;
        };
        let all = works.read(cx).all.clone();
        let works = works.downgrade();
        let mut here = HashSet::new();
        for work in all {
            let item = work.item.clone();
            // What was asked first with the same message is over.
            if !here.insert(item.clone()) {
                continue;
            }
            if let Some(shown) = self.windows.shown.get(&item) {
                (shown.tell.clone())(work, cx);
            } else {
                let (works, view, at) = (works.clone(), cx.weak_entity(), item.clone());
                let grew: Rc<dyn Fn(&mut App)> = Rc::new(move |cx| {
                    _ = view.update(cx, |this, cx| this.measure(&at, cx));
                });
                let given = work.given.clone().filter(|given| !given.is_empty());
                let given = given.map(|given| {
                    let (room, grew) = (self.room.id.clone(), grew.clone());
                    cx.new(|_| Given::new(room, given, grew)).into()
                });
                let host = Host {
                    changed: Rc::new(move |cx| {
                        _ = works.update(cx, |works, cx| works.look(cx));
                    }),
                    grew,
                    given,
                };
                let shown = draws(work, host, cx);
                self.windows.shown.insert(item.clone(), shown);
            }
            self.measure(&item, cx);
        }
        let shown = self.windows.shown.keys();
        let gone: Vec<_> = shown
            .filter(|item| !here.contains(*item))
            .cloned()
            .collect();
        for item in gone {
            self.windows.shown.remove(&item);
            self.measure(&item, cx);
        }
    }

    fn asked_with(&self, item: &str, cx: &App) -> Option<Work> {
        let (works, _) = self.windows.works.as_ref()?;
        let mut all = works.read(cx).all.iter();
        all.find(|work| work.item == item).cloned()
    }
    /// What is done for the person who wrote a message, where it speaks to their own secretary.
    pub fn work_for(&self, post: &Post, cx: &App) -> Option<Doing> {
        let work = self.asked_with(&post.id, cx)?;
        let own = secretary::asks_own(&self.room, post, cx);
        own.then(|| self.windows.doing(&work))
    }
    /// Opens the window of the work, or folds it away.
    pub fn fold_work(&mut self, item: &str, cx: &mut Context<Self>) {
        let Some(work) = self.asked_with(item, cx) else {
            return;
        };
        let open = self.windows.doing(&work).open;
        self.windows.chosen.insert(matter(&work), !open);
        self.measure(item, cx);
    }

    /// Something may have begun with a message that names a secretary.
    pub fn sent_to_secretary(&self, post: &Post, cx: &mut Context<Self>) {
        let mut mentions = post.mentions.iter();
        if mentions.any(|mention| mention.secretary == Some(true))
            && let Some((works, _)) = &self.windows.works
        {
            works.update(cx, |works, cx| works.look(cx));
        }
    }

    /// The window under the message that asked, for the person who wrote it.
    pub fn work_under(&self, post: &Post, cx: &Context<Self>) -> Option<AnyElement> {
        let shown = self.windows.shown.get(&post.id)?;
        self.work_for(post, cx).filter(|work| work.open).map(|_| {
            div()
                .w(px(420.))
                .max_w_full()
                .mt(px(8.))
                .child(shown.view.clone())
                .into_any_element()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    fn work(more: Value) -> Work {
        let mut work = json!({
            "item": "i", "session": "s", "name": "Comet", "state": "running", "steps": [], "stepCount": 0, "startedAt": 1,
        });
        let more = more.as_object().unwrap().clone();
        work.as_object_mut().unwrap().extend(more);
        serde_json::from_value(work).unwrap()
    }
    fn is_open(windows: &Windows, more: Value) -> bool {
        windows.doing(&work(more)).open
    }

    #[test]
    fn the_own_window_waits_behind_the_dots() {
        let mut windows = Windows::default();
        assert!(!is_open(&windows, json!({})));
        assert!(!is_open(&windows, json!({ "state": "done" })));
        assert!(!is_open(&windows, json!({ "state": "cancelled" })));
        assert!(is_open(&windows, json!({ "state": "failed" })));
        windows.chosen.insert(matter(&work(json!({}))), true);
        assert!(is_open(&windows, json!({})));
        // It gives its place to the draft, whatever was open before.
        assert!(!is_open(&windows, json!({ "state": "done" })));
    }

    #[test]
    fn a_program_is_in_sight_until_it_is_folded() {
        let mut windows = Windows::default();
        let there = |more: Value| {
            let mut all = json!({ "deviceName": "Studio Mac" });
            let more = more.as_object().unwrap().clone();
            all.as_object_mut().unwrap().extend(more);
            all
        };
        assert!(is_open(&windows, there(json!({}))));
        windows
            .chosen
            .insert(matter(&work(there(json!({})))), false);
        assert!(!is_open(&windows, there(json!({}))));
        // One line of it stays, which has no chip to bring it back.
        assert!(is_open(&windows, there(json!({ "state": "done" }))));
        // What it asks is a new matter.
        let ask = json!({ "id": "a", "kind": "command", "title": "git push" });
        assert!(is_open(
            &windows,
            there(json!({ "state": "waiting", "ask": ask }))
        ));
    }
}
