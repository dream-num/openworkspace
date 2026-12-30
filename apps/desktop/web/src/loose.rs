//! Pages that nothing open has. The one of a file or a form that was just closed goes to the window in which the person
//! opens it again, as it stands: a double click takes it out of the client's window like that. And one more of each kind
//! has loaded what that kind is made of, so that the next one does not wait for it.

use crate::{Part, WebPage};
use gpui::{App, AppContext, Entity, Global, Task, Window};
use ows_ui::{Route, Workspace, apart};
use std::{collections::HashMap, time::Duration};

/// How long the page of what was closed is there for it.
const HOLDS: Duration = Duration::from_secs(20);

/// What pages are made ahead for: under which name, at which place of the workspace's page that has everything loaded,
/// and as which part of the client.
#[derive(Clone, Copy)]
pub struct Ahead {
    pub kind: &'static str,
    pub at: fn() -> Route,
    pub part: fn() -> Part,
}

#[derive(Default)]
struct Loose {
    /// By their places, such as `file/<id>`.
    left: Vec<(String, Entity<WebPage>)>,
    ahead: HashMap<&'static str, Entity<WebPage>>,
    makes: HashMap<&'static str, Task<()>>,
}
impl Global for Loose {}

/// They are the workspace's, and go with it.
fn of(cx: &mut App) -> &mut Loose {
    if !cx.has_global::<Loose>() {
        cx.set_global(Loose::default());
        let hub = Workspace::hub(cx);
        cx.observe_release(&hub, |_, cx| {
            cx.remove_global::<Loose>();
        })
        .detach();
    }
    cx.global_mut()
}

/// Keeps the page of what is closed for a while.
pub fn leave(place: &str, page: Entity<WebPage>, cx: &mut App) {
    if Workspace::try_of(cx).is_none() || !page.read(cx).can_turn() {
        return;
    }
    let (own, held) = (place.to_owned(), page.downgrade());
    of(cx).left.push((place.to_owned(), page));
    cx.spawn(async move |cx| {
        cx.background_executor().timer(HOLDS).await;
        cx.update(|cx| {
            if cx.has_global::<Loose>() {
                let left = &mut cx.global_mut::<Loose>().left;
                left.retain(|(place, page)| *place != own || page.downgrade() != held);
            }
        });
    })
    .detach();
}

/// The page that a place had until now.
pub fn left_by(place: &str, cx: &mut App) -> Option<Entity<WebPage>> {
    let left = &mut of(cx).left;
    let at = left.iter().position(|(own, _)| own == place)?;
    let (_, page) = left.remove(at);
    page.read(cx).can_turn().then_some(page)
}
/// The one that nothing has yet.
pub fn made_ahead(kind: &str, cx: &mut App) -> Option<Entity<WebPage>> {
    let page = of(cx).ahead.remove(kind)?;
    page.read(cx).can_turn().then_some(page)
}

/// Makes the next page some time from now: that takes the computer a moment.
pub fn make_ahead(what: Ahead, after: Duration, window: &mut Window, cx: &mut App) {
    if !WebPage::TURNS {
        return;
    }
    let loose = of(cx);
    if loose.ahead.contains_key(what.kind) || loose.makes.contains_key(what.kind) {
        return;
    }
    // Any window's page will do: it goes to the window that needs it.
    let Some(client) = apart::client(cx).or(Some(window.window_handle())) else {
        return;
    };
    let makes = cx.spawn(async move |cx| {
        cx.background_executor().timer(after).await;
        let _ = client.update(cx, |_, window, cx| {
            if !cx.has_global::<Loose>() {
                return;
            }
            let page = cx.new(|cx| WebPage::ahead_at((what.at)(), (what.part)(), window, cx));
            let loose = cx.global_mut::<Loose>();
            loose.ahead.insert(what.kind, page);
            // The task that ends here goes with the next one.
            cx.defer(move |cx| {
                if cx.has_global::<Loose>() {
                    cx.global_mut::<Loose>().makes.remove(what.kind);
                }
            });
        });
    });
    of(cx).makes.insert(what.kind, makes);
}
