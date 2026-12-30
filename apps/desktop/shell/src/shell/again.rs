//! What an organization changes in its look, its words and the stop of its agents is told as it happens to its
//! administrators alone. Everyone else's client asks for it when they come back to the window: the page is loaded
//! anew every so often, and the client stays open for weeks.

use crate::settings::Settings;
use gpui::{Context, Entity, Window};
use jiff::{SignedDuration, Timestamp};
use ows_ui::{When, brand::Brand, stopped::Stopped};

/// How old the look and the words may be. The stop is one short answer, and is asked for each time.
const OLD: SignedDuration = SignedDuration::from_mins(15);

fn is_old(asked: Timestamp, now: Timestamp) -> bool {
    now.duration_since(asked) >= OLD
}

/// What to do when the window is in front again, or no longer.
pub(super) fn on_return<V: 'static>(
    stopped: Entity<Stopped>,
    settings: Entity<Settings>,
    cx: &Context<V>,
) -> impl FnMut(&mut V, &mut Window, &mut Context<V>) + 'static {
    let mut asked = cx.clock().now().timestamp();
    move |_, window, cx| {
        if !window.is_window_active() {
            return;
        }
        stopped.update(cx, |stopped, cx| stopped.read(cx));
        let now = cx.clock().now().timestamp();
        if is_old(asked, now) {
            asked = now;
            Brand::of(cx).update(cx, |brand, cx| brand.read(cx));
            settings.update(cx, |settings, cx| settings.read_words(window, cx));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_look_is_not_asked_for_with_every_glance() {
        let asked: Timestamp = "2027-01-04T09:00:00Z".parse().unwrap();
        for (now, old) in [
            ("2027-01-04T09:00:00Z", false),
            ("2027-01-04T09:14:59Z", false),
            ("2027-01-04T09:15:00Z", true),
            // The clock of the computer was set back.
            ("2027-01-04T08:00:00Z", false),
        ] {
            assert_eq!(is_old(asked, now.parse().unwrap()), old, "{now}");
        }
    }
}
