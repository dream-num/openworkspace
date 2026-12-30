//! Where the window stood last on this computer. It opens there again, as large as it was and maximized if it was, while
//! the display it stood on is there and still has room for it.

use gpui::{
    App, Bounds, DisplayId, Entity, Pixels, Size, Task, Window, WindowBounds, point, px, size,
};
use ows_client::store::Store;
use serde::{Deserialize, Serialize};
use std::time::Duration;

const KEY: &str = "window.place";
const FIRST: Size<Pixels> = size(px(1180.), px(760.));
pub const LEAST: Size<Pixels> = size(px(860.), px(560.));
/// How long a window has to rest before its place is written down.
const RESTS: Duration = Duration::from_millis(500);

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
struct Place {
    /// The display, by the name the system keeps for it.
    display: Option<String>,
    at: (f32, f32),
    size: (f32, f32),
    #[serde(default)]
    maximized: bool,
}

/// What the window is opened with: its place, and the display that is meant.
pub fn kept(store: &Store, cx: &App) -> (WindowBounds, Option<DisplayId>) {
    let Some(place) = store.choice::<Place>(KEY) else {
        return (WindowBounds::centered(None, FIRST, cx), None);
    };
    let displays = cx.displays();
    let display = displays.iter().find(|one| {
        place.display.is_some() && one.uuid().ok().map(|id| id.to_string()) == place.display
    });
    let Some(display) = display.cloned().or_else(|| cx.primary_display()) else {
        return (WindowBounds::centered(None, FIRST, cx), None);
    };
    let mut room = display.bounds();
    if cfg!(target_os = "macos") {
        // There a window's place counts from the corner of its display.
        room.origin = Default::default();
    }
    let bounds = within(&place, room);
    let bounds = if place.maximized {
        WindowBounds::Maximized(bounds)
    } else {
        WindowBounds::Windowed(bounds)
    };
    (bounds, Some(display.id()))
}

/// The place in the room of a display. A window whose middle is not on it any more goes to the middle of it.
fn within(place: &Place, room: Bounds<Pixels>) -> Bounds<Pixels> {
    let fits = |wanted: f32, least: Pixels, most: Pixels| px(wanted).min(most).max(least);
    let size = size(
        fits(place.size.0, LEAST.width, room.size.width),
        fits(place.size.1, LEAST.height, room.size.height),
    );
    let there = Bounds::new(point(px(place.at.0), px(place.at.1)), size);
    if room.contains(&there.center()) && there.top() >= room.top() {
        there
    } else {
        Bounds::centered_at(room.center(), size)
    }
}

/// Makes a window as large as its display again where Linux did not: X11 takes the wish only from a window that is seen.
pub fn fills(window: &mut Window, cx: &mut App) {
    if !cfg!(target_os = "linux") {
        return;
    }
    let wait = window.spawn(cx, async move |cx| {
        cx.background_executor().timer(RESTS).await;
        let _ = cx.update(|window, _| {
            if !window.is_maximized() {
                window.zoom_window();
            }
        });
    });
    wait.detach();
}

/// Writes down where the window is whenever the person has moved it or changed its size.
pub fn follow<T: 'static>(front: &Entity<T>, store: Store, window: &mut Window, cx: &mut App) {
    front.update(cx, |_, cx| {
        let mut rests: Option<Task<()>> = None;
        cx.observe_window_bounds(window, move |_, window, cx| {
            let store = store.clone();
            let rest = cx.spawn_in(window, async move |_, cx| {
                cx.background_executor().timer(RESTS).await;
                let _ = cx.update(|window, cx| {
                    // One that is put away or minimized says nothing about where it belongs.
                    if window.is_window_active() {
                        let place = Place::of(window, cx).or_before(store.choice(KEY));
                        store.choose(KEY, &place);
                    }
                });
            });
            // The one before it is over: the window has moved on.
            drop(rests.replace(rest));
        })
        .detach();
    });
}

impl Place {
    /// On Linux a maximized window tells how large it is now, and not how large it was before.
    fn or_before(self, before: Option<Self>) -> Self {
        match before {
            Some(before) if self.maximized && cfg!(target_os = "linux") => Self {
                at: before.at,
                size: before.size,
                ..self
            },
            _ => self,
        }
    }
    fn of(window: &Window, cx: &App) -> Self {
        // With its shadow, where the client draws one: a window is opened with the same.
        let bounds = window.window_bounds();
        let there = bounds.get_bounds();
        let display = window.display(cx).and_then(|display| display.uuid().ok());
        Self {
            display: display.map(|id| id.to_string()),
            at: (there.left().into(), there.top().into()),
            size: (there.size.width.into(), there.size.height.into()),
            maximized: matches!(bounds, WindowBounds::Maximized(_)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_maximized_window_keeps_the_place_it_had() {
        let before = place((300., 80.), (1200., 800.));
        let now = Place {
            maximized: true,
            ..place((0., 0.), (1920., 1080.))
        };
        let kept = now.clone().or_before(Some(before.clone()));
        let is_linux = cfg!(target_os = "linux");
        assert_eq!(kept.size, if is_linux { before.size } else { now.size });
        assert!(kept.maximized);
        assert_eq!(before.clone().or_before(Some(now)), before);
    }

    fn place(at: (f32, f32), size: (f32, f32)) -> Place {
        Place {
            display: None,
            at,
            size,
            maximized: false,
        }
    }

    #[test]
    fn a_window_opens_where_it_stood_or_in_the_middle_of_what_there_is() {
        let room = Bounds::new(point(px(100.), px(0.)), size(px(1600.), px(1000.)));
        let there = |at, size| {
            let bounds = within(&place(at, size), room);
            (
                (f32::from(bounds.left()), f32::from(bounds.top())),
                (f32::from(bounds.size.width), f32::from(bounds.size.height)),
            )
        };
        let own = ((300., 80.), (1200., 800.));
        assert_eq!(there(own.0, own.1), own);
        // Partly over the edge, as the person left it.
        assert_eq!(there((900., 80.), (1200., 800.)).0, (900., 80.));
        // The display it stood on is gone, or is smaller now.
        assert_eq!(there((2600., 80.), (1200., 800.)).0, (300., 100.));
        assert_eq!(there((200., -40.), (1200., 800.)).0, (300., 100.));
        assert_eq!(there((0., 0.), (3000., 2000.)), ((0., 0.), (1600., 1000.)));
        assert_eq!(there((300., 80.), (10., 10.)).1, (860., 560.));
    }
}
