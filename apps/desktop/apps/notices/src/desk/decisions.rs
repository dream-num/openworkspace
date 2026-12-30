//! What waits for this person's decision, one at a time or side by side, decided where it stands. The page's is
//! `modules/notifications/client/DecisionsWidget.tsx`, and its rules for the hand on it `desk-order.ts`.

use super::{
    TOLD,
    asks::{Ask, in_order, samples, waiting},
    each_minute,
};
use crate::{act, card, words::sentence};
use gpui::{
    App, Context, Entity, FocusHandle, IntoElement, Render, SharedString, Subscription, Task,
    Window, prelude::*,
};
use ows_api::notifications::{
    AttentionAct, AttentionActInput, AttentionList, AttentionListInput, AttentionSnooze,
    AttentionSnoozeInput,
    attention_list::{Action, Item},
};
use ows_ui::{
    Calls, Loaded, When, Words,
    desk::{Frame, Size, Tile, Write, Wrote, body, problem, waits},
    parts::{toast, toast_problem},
};
use std::time::Duration;

/// Longer than a double click takes.
const SETTLE: Duration = Duration::from_millis(700);
/// How long the widget says that everything is decided, before its place is given up.
const THANKS: Duration = Duration::from_millis(2600);
/// How many stand side by side.
pub const LANES: usize = 4;

/// The reason an action asks for, while it is written.
pub struct Noting {
    pub ask: String,
    action: Action,
    pub write: Entity<Write>,
    _heard: Subscription,
}
pub struct Decisions {
    pub frame: Frame,
    list: Loaded<Vec<Item>>,
    /// What the person turned to.
    front: Option<String>,
    pub noting: Option<Noting>,
    /// The decision and the action that are under way.
    pub busy: Option<(String, String)>,
    /// The pointer is on the widget.
    over: bool,
    focus: FocusHandle,
    /// The order while a hand is on it.
    held: Option<Vec<String>>,
    /// What has been shown long enough to be meant by a press, and what is about to be.
    settled: String,
    coming: Option<(String, Task<()>)>,
    /// The last one was just decided here: that is said for a moment.
    thanks: Option<Task<()>>,
    _heard: Option<(Subscription, Task<()>)>,
}

impl Tile for Decisions {
    fn new(frame: Frame, _: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut this = Self {
            frame,
            list: Loaded::Waiting,
            front: None,
            noting: None,
            busy: None,
            over: false,
            focus: cx.focus_handle(),
            held: None,
            settled: String::new(),
            coming: None,
            thanks: None,
            _heard: None,
        };
        if !frame.sample {
            let minute = each_minute(|_: &mut Self, cx| cx.notify(), cx);
            this._heard = Some((cx.follow(TOLD, Self::read), minute));
            this.read(cx);
        }
        this
    }
    fn frame(&mut self, frame: Frame, _: &mut Window, cx: &mut Context<Self>) {
        self.frame = frame;
        if let Some(noting) = &self.noting {
            noting.write.update(cx, |write, cx| write.frame(frame, cx));
        }
    }
    fn is_empty(&self) -> bool {
        self.list.ready().is_some_and(Vec::is_empty) && self.thanks.is_none()
    }
    fn headline(&self, cx: &App) -> Option<SharedString> {
        let count = self.list.ready().map_or(0, Vec::len);
        (count > 0).then(|| cx.text_with("notices.desk.waiting", &[("count", count.into())]))
    }
    fn back(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.read(cx);
    }
}

impl Decisions {
    fn read(&mut self, cx: &mut Context<Self>) {
        let input = AttentionListInput {
            status: Some("todo".into()),
            limit: Some(40),
            ..Default::default()
        };
        cx.read::<AttentionList>("desk", input, |this, answer, cx| {
            let now = cx.clock().now().timestamp().as_millisecond();
            this.list
                .take(answer.map(|answer| waiting(answer.items, now)));
            cx.notify();
        });
    }

    /// Everything that waits, in the order it is shown in now.
    fn asks(&mut self, window: &Window, cx: &mut Context<Self>) -> Option<Vec<Ask>> {
        if self.frame.sample {
            return Some(samples(cx));
        }
        let items = self.list.ready()?;
        let mut asks: Vec<Ask> = items.iter().map(|item| Ask::of(item, cx)).collect();
        // A button that was only clicked keeps the focus long after the hand has left.
        let keys = window.last_input_was_keyboard() && self.focus.contains_focused(window, cx);
        if self.over || keys {
            if let Some(held) = &self.held {
                in_order(&mut asks, held);
            } else {
                self.held = Some(asks.iter().map(|ask| ask.id.clone()).collect());
            }
        } else {
            self.held = None;
        }
        Some(asks)
    }
    /// Whether what is shown has only just come. The press that was meant for the one before it must not reach it,
    /// whether that one was decided here or a more urgent one took its place.
    fn is_fresh(&mut self, shown: &str, cx: &mut Context<Self>) -> bool {
        if self.settled.is_empty() || self.settled == shown {
            (self.settled, self.coming) = (shown.to_owned(), None);
            return false;
        }
        if self.coming.as_ref().is_none_or(|(to, _)| to != shown) {
            let to = shown.to_owned();
            let settles = cx.spawn(async move |this, cx| {
                cx.background_executor().timer(SETTLE).await;
                let _ = this.update(cx, |this, cx| {
                    this.settled = to;
                    cx.notify();
                });
            });
            self.coming = Some((shown.to_owned(), settles));
        }
        true
    }
    /// Shows another one first. The person asked for it, so it can be pressed at once.
    pub fn turn_to(&mut self, id: &str, cx: &mut Context<Self>) {
        self.front = Some(id.to_owned());
        id.clone_into(&mut self.settled);
        cx.notify();
    }
    /// Everything about one of them, over the desk.
    pub fn open(&self, id: &str, window: &mut Window, cx: &mut App) {
        if !self.frame.sample {
            card::open_by_id(id.to_owned(), window, cx);
        }
    }

    /// Does an action, or asks for the reason it needs first.
    pub fn press(
        &mut self,
        ask: &Ask,
        action: &Action,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.frame.sample || self.busy.is_some() {
            return;
        }
        if action.requires_note != Some(true) {
            return self.decide(ask, action, None, window, cx);
        }
        let label = sentence(cx.language(), &action.label);
        let says = cx.text_with("notices.desk.note", &[("action", label.as_ref().into())]);
        let frame = self.frame;
        let write = cx.new(|cx| Write::new(frame, says, label, "check", "", window, cx));
        write.update(cx, |write, cx| write.focus(window, cx));
        let asked = ask.clone();
        let heard = cx.subscribe_in(&write, window, move |this, _, wrote, window, cx| {
            let action = this.noting.as_ref().map(|noting| noting.action.clone());
            match (wrote, action) {
                (Wrote::Send(note), Some(action)) => {
                    this.decide(&asked, &action, Some(note.clone()), window, cx);
                }
                _ => {
                    this.noting = None;
                    cx.notify();
                }
            }
        });
        self.noting = Some(Noting {
            ask: ask.id.clone(),
            action: action.clone(),
            write,
            _heard: heard,
        });
        cx.notify();
    }
    fn decide(
        &mut self,
        ask: &Ask,
        action: &Action,
        note: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.busy.is_some() {
            return;
        }
        self.busy = Some((ask.id.clone(), action.id.clone()));
        let input = AttentionActInput {
            id: ask.id.clone(),
            action_id: action.id.clone(),
            via: "app".into(),
            note,
            ..Default::default()
        };
        let (ask, action) = (ask.clone(), action.clone());
        cx.call_in::<AttentionAct>(window, input, move |this, answer, window, cx| {
            this.busy = None;
            match answer {
                Ok(answer) => {
                    let after = Item {
                        can_undo: answer.item.can_undo,
                        ..ask.item
                    };
                    act::decided(&after, &action, ask.question, window, cx);
                    this.noting = None;
                    this.thanks = Some(cx.spawn(async move |this, cx| {
                        cx.background_executor().timer(THANKS).await;
                        let _ = this.update(cx, |this, cx| {
                            this.thanks = None;
                            cx.notify();
                        });
                    }));
                    this.take(&ask.id);
                }
                Err(error) => {
                    toast_problem(&error, window, cx);
                    if let Some(noting) = &this.noting {
                        noting
                            .write
                            .update(cx, |write, cx| write.sent(false, window, cx));
                    }
                }
            }
            this.read(cx);
            cx.notify();
        });
        cx.notify();
    }
    /// Lets one come back `after` so many milliseconds.
    pub fn later(&mut self, id: &str, after: i64, window: &Window, cx: &mut Context<Self>) {
        if self.busy.is_some() {
            return;
        }
        self.busy = Some((id.to_owned(), String::new()));
        let clock = cx.clock();
        let until = clock.now().timestamp().as_millisecond() + after;
        let day = clock.weekday(clock.at(until).weekday(), false);
        let when = format!("{day} {}", clock.time(until));
        let said = cx.text_with("notices.desk.snoozed", &[("when", when.into())]);
        let id = id.to_owned();
        let input = AttentionSnoozeInput {
            id: id.clone(),
            until,
        };
        cx.call_in::<AttentionSnooze>(window, input, move |this, answer, window, cx| {
            this.busy = None;
            match answer {
                Ok(_) => {
                    toast(said, window, cx);
                    this.take(&id);
                }
                Err(error) => toast_problem(&error, window, cx),
            }
            this.read(cx);
            cx.notify();
        });
        cx.notify();
    }
    fn take(&mut self, id: &str) {
        if let Some(list) = self.list.ready_mut() {
            list.retain(|item| item.id != id);
        }
    }
}

impl Render for Decisions {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let frame = self.frame;
        let asks = self.asks(window, cx);
        let tints = if frame.size == Size::Icon && asks.as_ref().is_some_and(|it| !it.is_empty()) {
            frame.solid(cx)
        } else {
            frame.tints(cx)
        };
        let widget = body(&frame, &tints, false)
            .id("decisions")
            .track_focus(&self.focus)
            .on_hover(cx.listener(|this, over: &bool, _, cx| {
                this.over = *over;
                cx.notify();
            }));
        let Some(asks) = asks else {
            return match &self.list {
                Loaded::Failed(_) => widget.child(problem(
                    &frame,
                    cx.listener(|this, _, _, cx| {
                        this.list = Loaded::Waiting;
                        this.read(cx);
                        cx.notify();
                    }),
                    cx,
                )),
                _ => widget.child(waits(cx)),
            };
        };
        let front = self.front.as_ref();
        let at = asks.iter().position(|ask| Some(&ask.id) == front);
        let at = at.unwrap_or(0);
        let many = frame.size == Size::Xlarge && asks.len() > 1;
        let shown = if many {
            let ids: Vec<_> = asks.iter().take(LANES).map(|ask| ask.id.as_str()).collect();
            ids.join(",")
        } else {
            asks.get(at).map(|ask| ask.id.clone()).unwrap_or_default()
        };
        let fresh = !frame.sample && self.is_fresh(&shown, cx);
        widget.child(self.lay(&asks, at, fresh, &tints, window, cx))
    }
}
