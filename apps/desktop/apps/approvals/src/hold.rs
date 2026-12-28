//! What a person decides stays as they read it until they have decided or given it up. A change that comes meanwhile is
//! read afterwards. The page's rule is `modules/approvals/client/useApprovalRevision.ts`.

use gpui::{Context, Entity, prelude::*};

#[derive(Default)]
pub struct Held {
    /// How many questions are open.
    asked: usize,
    /// Whether something changed while it was held.
    missed: bool,
}
impl Held {
    /// Whether a change is read now. One that is not is remembered.
    fn takes(&mut self, decides: bool) -> bool {
        self.missed = decides || self.asked > 0;
        !self.missed
    }
    /// Whether there is something to catch up with.
    fn is_due(&self, decides: bool) -> bool {
        self.missed && !decides && self.asked == 0
    }
}
/// A question that is open. What draws it holds it, so that it is gone with the dialog, however that is closed.
pub struct Asked;

/// A place that shows what others may change while a person decides about it.
pub trait Holds: Sized + 'static {
    fn held(&mut self) -> &mut Held;
    /// Whether the person is deciding: writing, choosing, or waiting for the answer.
    fn decides(&self) -> bool;
    fn read(&mut self, cx: &mut Context<Self>);

    /// Something changed elsewhere.
    fn heard(&mut self, cx: &mut Context<Self>) {
        let decides = self.decides();
        if self.held().takes(decides) {
            self.read(cx);
        }
    }
    /// Reads what was missed, once nothing is being decided any more. It is asked for after each change of the place.
    fn catch_up(&mut self, cx: &mut Context<Self>) {
        let decides = self.decides();
        if self.held().is_due(decides) {
            self.held().missed = false;
            self.read(cx);
        }
    }
    /// Begins a question. What it is about is held for as long as the answer lives.
    fn asks(&mut self, cx: &mut Context<Self>) -> Entity<Asked> {
        let asked = cx.new(|_| Asked);
        self.held().asked += 1;
        cx.observe_release(&asked, |this, _, cx| {
            this.held().asked -= 1;
            cx.notify();
        })
        .detach();
        asked
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_change_waits_until_nothing_is_decided() {
        let mut held = Held::default();
        assert!(held.takes(false));
        assert!(!held.is_due(false));
        assert!(!held.takes(true), "a choice is being made");
        assert!(!held.is_due(true));
        assert!(held.is_due(false));
        assert!(held.takes(false), "what is read now is not missed");
        assert!(!held.is_due(false));
        held.asked = 1;
        assert!(!held.takes(false), "a question is open");
        assert!(!held.is_due(false));
        held.asked = 0;
        assert!(held.is_due(false));
    }
}
