//! The occurrences around the days that are looked at, which may be far from those a project was read with.

use std::{sync::Arc, time::Duration};

use gpui::{Context, Entity, Task};
use ows_ui::{Calls, When};

use crate::{
    goal::{Goal, zone},
    sources::{self, Item, Row},
};

/// How long the days must stand still before they are asked for.
const STILL: Duration = Duration::from_millis(110);

pub struct Around {
    goal: Entity<Goal>,
    /// What it was asked for. What was read for a project as it was before says nothing of who may see it now.
    rows: Arc<Vec<Row>>,
    during: (i64, i64),
    events: Vec<Item>,
    /// Some of it could not be read.
    pub failed: bool,
    turn: usize,
    _still: Task<()>,
}
impl Around {
    pub fn new(goal: Entity<Goal>, _: &mut Context<Self>) -> Self {
        Self {
            goal,
            rows: Arc::default(),
            during: (0, 0),
            events: vec![],
            failed: false,
            turn: 0,
            _still: Task::ready(()),
        }
    }
    pub fn look(&mut self, during: (i64, i64), cx: &mut Context<Self>) {
        let rows = self.goal.read(cx).all();
        let same = Arc::ptr_eq(&rows, &self.rows);
        if rows.is_empty() || same && during == self.during {
            return;
        }
        if !same && (self.failed || !self.events.is_empty()) {
            self.events.clear();
            self.failed = false;
            cx.notify();
        }
        (self.rows, self.during) = (rows.clone(), during);
        self.turn += 1;
        let (turn, place) = (self.turn, zone(cx));
        let known = sources::window(cx.clock().now().date(), &place, 0);
        let known = known.0 <= during.0 && during.1 <= known.1;
        let mut open = rows.iter().filter(|row| sources::repeats(row));
        if open.all(|row| known && row.occurrences.is_some()) {
            return;
        }
        self._still = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(STILL).await;
            let _ = this.update(cx, |_, cx| {
                cx.work(
                    move |api| sources::occurring(&api, &rows, &place, during),
                    move |this: &mut Self, answer, cx| {
                        if this.turn == turn {
                            this.failed = answer.is_err();
                            this.events = answer.unwrap_or_default();
                            cx.notify();
                        }
                    },
                );
            });
        });
    }
    /// Puts what was read among what is known, each occurrence once, the earliest first.
    pub fn among(&self, items: &[Item], fits: impl Fn(&Item) -> bool) -> Vec<Item> {
        let events = self.events.iter().filter(|event| fits(event));
        let events = events.cloned().collect::<Vec<_>>();
        let known = |item: &&Item| events.iter().all(|event| event.key() != item.key());
        let mut all = items.iter().filter(known).cloned().collect::<Vec<_>>();
        all.extend(events);
        all.sort_by_key(|item| item.start.unwrap_or(i64::MIN));
        all
    }
}
