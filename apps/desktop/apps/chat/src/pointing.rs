//! Which message is looked at: the pointer is on it or on its buttons, the keyboard came to it, or something of it is
//! open. It shows its buttons, and its time where that is not told all along.

use crate::timeline::{Row, Timeline};
use gpui::{App, Context, SharedString, Task};
use ows_ui::When;
use std::time::Duration;

/// What of a message the pointer may be on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Message,
    Tools,
}

/// The message the pointer is on.
#[derive(Default)]
pub struct Pointed {
    post: Option<String>,
    message: bool,
    tools: bool,
    /// It stays a moment, so that the way from a bubble to the buttons over it does not take them away.
    leaves: Option<Task<()>>,
}
const STAYS: Duration = Duration::from_millis(150);

impl Pointed {
    /// Whether the pointer has just gone from all of the message.
    fn turn(&mut self, id: &str, part: Part, over: bool) -> bool {
        if self.post.as_deref() != Some(id) {
            if !over {
                return false;
            }
            *self = Self {
                post: Some(id.to_owned()),
                ..Self::default()
            };
        }
        match part {
            Part::Message => self.message = over,
            Part::Tools => self.tools = over,
        }
        self.leaves = None;
        !self.message && !self.tools
    }
}

impl Timeline {
    pub fn point(&mut self, id: &str, part: Part, over: bool, cx: &mut Context<Self>) {
        if self.pointed.turn(id, part, over) {
            self.pointed.leaves = Some(cx.spawn(async move |this, cx| {
                cx.background_executor().timer(STAYS).await;
                this.update(cx, |this, cx| {
                    this.pointed = Pointed::default();
                    cx.notify();
                })
                .ok();
            }));
        }
        cx.notify();
    }
    /// The keyboard came to a message, or left it.
    pub fn focus_on(&mut self, id: &str, there: bool, cx: &mut Context<Self>) {
        if there {
            self.focused = Some(id.to_owned());
        } else if self.focused.as_deref() == Some(id) {
            self.focused = None;
        }
        cx.notify();
    }
    /// The message whose buttons show. The keyboard has the menu instead, which Enter opens.
    fn at_hand(&self) -> Option<&str> {
        let held = self.held.as_ref().map(|held| held.post.as_str());
        held.or(self.pointed.post.as_deref())
    }
    pub fn is_at_hand(&self, id: &str) -> bool {
        self.at_hand() == Some(id)
    }
    /// The message whose time shows.
    fn looked_at(&self) -> Option<&str> {
        self.at_hand().or(self.focused.as_deref())
    }
    pub fn looks_at(&self, id: &str) -> bool {
        self.looked_at() == Some(id)
    }
    /// The time told over the first message of someone's row: that of the one in the row that is looked at.
    pub fn time_over(&self, first: &str, cx: &App) -> Option<SharedString> {
        let looked = self.looked_at()?;
        let at = self.row_of(looked)?;
        let begins = self.rows[..=at].iter().rev().find_map(|row| match row {
            Row::Post { id, headed: true } => Some(id.as_str()),
            _ => None,
        });
        let post = self.post(looked).filter(|_| begins == Some(first))?;
        Some(cx.clock().time(post.sent_at).into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_message_is_left_when_the_pointer_is_on_nothing_of_it() {
        let mut pointed = Pointed::default();
        assert!(!pointed.turn("a", Part::Message, true));
        // The buttons lie over the message: the pointer comes to them before it leaves the words, or after.
        assert!(!pointed.turn("a", Part::Tools, true));
        assert!(!pointed.turn("a", Part::Message, false));
        assert!(pointed.turn("a", Part::Tools, false));
        assert!(!pointed.turn("b", Part::Message, true));
        // What the one before says late is no longer heard.
        assert!(!pointed.turn("a", Part::Message, false));
        assert_eq!(pointed.post.as_deref(), Some("b"));
    }
}
