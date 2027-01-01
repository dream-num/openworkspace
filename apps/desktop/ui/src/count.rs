//! How many things wait for the person in an app that they have not opened since the client started, for its number on
//! the rail. An open app counts for itself ([`crate::Page::waiting`]). One that shows a number says here, once, in its
//! `entry`, how the workspace is asked for it.

use crate::{Answer, Calls, Workspace};
use gpui::{Context, Subscription};
use ows_client::Api;
use std::{
    collections::BTreeMap,
    sync::{Mutex, PoisonError},
};

#[derive(Clone, Copy)]
pub struct Count {
    pub app: &'static str,
    pub ask: fn(&Api) -> Answer<usize>,
    /// The beginnings of the kinds of the events that change it.
    pub changes: &'static [&'static str],
}
static COUNTS: Mutex<Vec<Count>> = Mutex::new(Vec::new());

/// Has an app counted before it is opened.
pub fn count(app: Count) {
    let mut all = COUNTS.lock().unwrap_or_else(PoisonError::into_inner);
    if all.iter().all(|known| known.app != app.app) {
        all.push(app);
    }
}

/// The numbers of the apps, as the workspace counts them.
pub struct Counts {
    known: BTreeMap<&'static str, usize>,
    /// The apps that do not count for themselves yet.
    follows: BTreeMap<&'static str, Subscription>,
}

impl Counts {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let mut this = Self {
            known: BTreeMap::new(),
            follows: BTreeMap::new(),
        };
        this.services(|_| false, cx);
        this
    }

    /// Stop following unavailable services and start counting newly available apps without reopening a page.
    pub fn services(&mut self, open: impl Fn(&str) -> bool, cx: &mut Context<Self>) {
        let workspace = Workspace::of(cx);
        self.known.retain(|id, _| workspace.has(id));
        self.follows.retain(|id, _| workspace.has(id));
        let all = COUNTS.lock().unwrap_or_else(PoisonError::into_inner);
        let all: Vec<_> = all
            .iter()
            .filter(|one| {
                workspace.has(one.app) && !open(one.app) && !self.follows.contains_key(one.app)
            })
            .copied()
            .collect();
        for &one in &all {
            let again = move |this: &mut Self, cx: &mut Context<Self>| this.ask(one, cx);
            self.follows.insert(one.app, cx.follow(one.changes, again));
        }
        // Opening the start page in the same update hands its count to the page. Asking here
        // as well would fetch every mailbox and its folder list twice on the way into Mail.
        let counts = cx.weak_entity();
        cx.defer(move |cx| {
            let _ = counts.update(cx, |this, cx| {
                for one in all {
                    if this.follows.contains_key(one.app) {
                        this.ask(one, cx);
                    }
                }
            });
        });
    }
    fn ask(&mut self, one: Count, cx: &mut Context<Self>) {
        cx.work(
            move |api| (one.ask)(&api),
            move |this, count, _| {
                if let Ok(count) = count
                    && this.follows.contains_key(one.app)
                {
                    this.known.insert(one.app, count);
                }
            },
        );
    }

    /// The number of an app. `own` is what its page says, once it has read what it counts.
    pub fn of(&self, app: &str, own: Option<usize>) -> usize {
        own.or_else(|| self.known.get(app).copied()).unwrap_or(0)
    }
    /// Its page follows the news from here on.
    pub fn is_open(&mut self, app: &str) {
        self.follows.remove(app);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_counts_for_itself_once_it_has_read_what_it_counts() {
        let counts = Counts {
            known: [("chat", 20)].into(),
            follows: BTreeMap::new(),
        };
        // It is not open, or it was opened just now.
        assert_eq!(counts.of("chat", None), 20);
        assert_eq!(counts.of("chat", Some(0)), 0);
        assert_eq!(counts.of("mail", None), 0);
    }
}
