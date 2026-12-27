//! What an agent program on the person's own computer does because they asked their secretary for it here (decision
//! 0149). Only they are given it, so it is kept apart from the messages. The assistant's app draws the window of each.

use crate::{secretary, timeline::Timeline, wire::Post};
use gpui::{
    AnyElement, AppContext, Context, Entity, IntoElement, ParentElement, Styled, Subscription,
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
                    event.kind == "copilot.device.changed"
                        || event.kind.starts_with("workspace.request.")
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
            let mut states = this.all.iter().map(|work| work.state.as_str());
            let goes_on = states.any(|state| matches!(state, "running" | "waiting"));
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
}

impl Timeline {
    /// Follows what is done for the person here, where their secretary may be asked at all.
    pub fn follow_work(&mut self, cx: &mut Context<Self>) {
        let may = self.room.secretary.is_some() && Workspace::of(cx).has("copilot");
        if !may || program::drawn().is_none() {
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
                let host = Host {
                    changed: Rc::new(move |cx| {
                        _ = works.update(cx, |works, cx| works.look(cx));
                    }),
                    grew: Rc::new(move |cx| {
                        _ = view.update(cx, |this, cx| this.measure(&at, cx));
                    }),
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
        secretary::asks_own(&self.room, post, cx).then(|| {
            div()
                .w(px(420.))
                .max_w_full()
                .mt(px(8.))
                .child(shown.view.clone())
                .into_any_element()
        })
    }
}
