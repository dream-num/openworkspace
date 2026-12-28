//! The panel at the right of whichever app is open, such as the assistant's: it stays while the person goes from place
//! to place, and knows what they look at. An app brings one, the shell draws the button that opens it and the sheet it
//! lies on. On the page it is `AppManifest.sidePanel`.

use crate::{
    edge::Limits,
    route::Route,
    workspace::{Opened, Workspace, open},
};
use gpui::{AnyElement, AnyView, App, Entity, EventEmitter, Pixels, SharedString, Window, px};
use std::{rc::Rc, sync::Mutex};

/// A panel an app brings. It is a [`Page`](crate::Page) like any other: `go` gets the address it was asked for.
#[derive(Clone, Copy)]
pub struct Beside {
    /// The first part of the addresses it takes, which are those of the app's own page: `copilot`.
    pub id: &'static str,
    /// What the button that opens it is called now.
    pub name: fn(&App) -> SharedString,
    /// The face of whoever answers there, as large as asked, once it is known.
    pub face: fn(f32, &App) -> Option<AnyElement>,
    /// Whether it does not belong beside a place, which shows the same as it, and more, or is of another app than the
    /// one it is for: there its button is not drawn, and the panel closes.
    pub whole: fn(&Route) -> bool,
    /// The module of the workspace it belongs to.
    pub module: &'static str,
    pub page: fn(&mut Window, &mut App) -> Box<dyn Opened>,
}

static ALL: Mutex<Vec<Beside>> = Mutex::new(vec![]);

/// Brings a panel. Once, when the client starts.
pub fn add(one: Beside) {
    let mut all = ALL.lock().unwrap();
    if !all.iter().any(|known| known.id == one.id) {
        all.push(one);
    }
}
/// The panels of the modules that are on, for the shell.
pub fn all(cx: &App) -> Vec<Beside> {
    let workspace = Workspace::of(cx);
    let all = ALL.lock().unwrap();
    let all = all.iter().filter(|one| workspace.has(one.module));
    all.copied().collect()
}

/// Where the person is in the workspace: the place of the app that is open, and the panel beside it.
#[derive(Default)]
pub struct Now {
    pub at: Option<Route>,
    /// The app that this is a place of: its id, and the text id of its name. A file has none.
    pub app: Option<(&'static str, &'static str)>,
    pub beside: Option<&'static str>,
    /// The list of the settings stands at the left of the app that is open, which then draws none of its own.
    pub listed: bool,
    /// How wide a place that stands alone is, such as a file, with the app that stays at its left.
    pub wide: Pixels,
    /// What the app that is open brings into the assistant beside it, and whether its tool is what the panel shows.
    pub(crate) offers: Offers,
    pub(crate) tool: bool,
    /// The file whose page has the assistant in itself.
    pub(crate) has_own: Option<String>,
}
/// The panel that is open is asked for a place in it.
pub struct Asked(pub Route);
impl EventEmitter<Asked> for Now {}
/// The person opened a place in a window of its own, such as a file. Where they are in this one stays as it was.
pub struct Visited(pub Route);
impl EventEmitter<Visited> for Now {}
/// The person closes a place that stands alone in the client's window, such as a file. The app that stood beside it has
/// the whole room again.
#[derive(Clone, Copy, Debug)]
pub struct Leaves;
impl EventEmitter<Leaves> for Now {}

/// Where the person is in this window, which may be one of its own for a file or a conversation.
pub fn now(window: &Window, cx: &App) -> Entity<Now> {
    crate::apart::now(window, cx).unwrap_or_else(|| Workspace::now(cx))
}

/// Opens the panel an address belongs to and leads it there. Without such a panel, or where the person is on that app's
/// own page already, the page is opened.
pub fn ask(route: Route, window: &mut Window, cx: &mut App) {
    let first = route.part(0).unwrap_or_default();
    let panel = all(cx).into_iter().find(|one| one.id == first);
    let there = now(window, cx)
        .read(cx)
        .at
        .as_ref()
        .and_then(|at| at.part(0))
        == Some(first);
    match panel {
        Some(panel) if !there => {
            // A small window has no room for it. The client's own shows it then.
            if crate::apart::now(window, cx).is_none() {
                crate::apart::turn_to_client(window, cx);
            }
            now(window, cx).update(cx, |now, cx| {
                now.beside = Some(panel.id);
                cx.emit(Asked(route));
                cx.notify();
            });
        }
        _ => open(route, window, cx),
    }
}
/// Closes the panel that is open.
pub fn close(window: &mut Window, cx: &mut App) {
    now(window, cx).update(cx, |now, cx| {
        now.beside = None;
        cx.notify();
    });
}

/// What an app brings into the assistant beside it, for as long as the person is in the app. On the page it is
/// `assistantTool` and `assistantStarters` of `PageSurface`.
#[derive(Clone, Default)]
pub struct Offers {
    /// The first part of the app's own addresses: `mail`.
    pub of: &'static str,
    pub tool: Option<Tool>,
    pub starters: Option<Starters>,
    /// What the app says of its place where nothing of it is open: Mail names the inbox that a question means.
    pub surface: Option<Surface>,
}
/// A part of an app by the name the workspace knows it by, such as `mail:inbox`, and what is shown there.
#[derive(Clone, Debug, PartialEq)]
pub struct Surface {
    pub id: &'static str,
    pub shows: Option<serde_json::Value>,
}
/// A part of the app that opens inside the assistant, such as Mail's questions about a mailbox.
#[derive(Clone)]
pub struct Tool {
    pub label: SharedString,
    pub content: AnyView,
}
/// What an empty conversation begins with here. The app does it itself, with what it has selected and may do.
#[derive(Clone, Default)]
pub struct Starters {
    pub intro: Option<SharedString>,
    pub actions: Vec<Starter>,
}
/// What a press on one of them does.
pub type Start = Rc<dyn Fn(&mut Window, &mut App)>;
#[derive(Clone)]
pub struct Starter {
    /// What a tour calls it.
    pub name: &'static str,
    pub label: SharedString,
    pub run: Start,
}

/// The address of the assistant, which is where the offers show.
const ASSISTANT: &str = "copilot";

/// Whether the assistant can stand beside the app in this window. A window of its own has no room for it.
pub fn assistant(window: &Window, cx: &App) -> bool {
    crate::apart::now(window, cx).is_none() && all(cx).iter().any(|one| one.id == ASSISTANT)
}
/// Says that this file's page brings the assistant itself, as the editor of a site does, which tells it what was picked
/// in the page. The client then draws no star of its own, and the panel closes.
pub fn has_own(file: &str, window: &mut Window, cx: &mut App) {
    now(window, cx).update(cx, |now, cx| {
        now.has_own = Some(file.into());
        now.beside = now.beside.filter(|open| *open != ASSISTANT);
        cx.notify();
    });
}
/// Says what the app that is open brings, in place of what it brought before.
pub fn offer(offers: Offers, window: &mut Window, cx: &mut App) {
    now(window, cx).update(cx, |now, cx| {
        now.tool &= offers.tool.is_some();
        now.offers = offers;
        cx.notify();
    });
}
/// Shows the tool of the app that is open in the assistant's panel, which opens for it, or leads back to the
/// conversation there. A panel that closes forgets it.
pub fn use_tool(on: bool, window: &mut Window, cx: &mut App) {
    now(window, cx).update(cx, |now, cx| {
        let has = now.offered().is_some_and(|offers| offers.tool.is_some());
        let on = on && has;
        if on {
            now.beside = Some(ASSISTANT);
        }
        if on || now.tool {
            now.tool = on;
            cx.notify();
        }
    });
}
impl Now {
    /// Whether the place that is open has this panel in itself.
    pub fn has_in_it(&self, one: &Beside) -> bool {
        self.at.as_ref().is_some_and(|at| {
            let own = at.part(0) == Some("file") && at.part(1) == self.has_own.as_deref();
            (one.whole)(at) || (own && one.id == ASSISTANT)
        })
    }
    /// What the app that is open offers. What another offered before is not heard any more.
    pub fn offered(&self) -> Option<&Offers> {
        let at = self.at.as_ref()?.part(0)?;
        (self.offers.of == at).then_some(&self.offers)
    }
    /// The tool that the assistant's panel shows in place of its conversation.
    pub fn tool(&self) -> Option<&Tool> {
        let shown = self.tool && self.beside == Some(ASSISTANT);
        shown.then(|| self.offered()?.tool.as_ref())?
    }
}

/// How wide the panel is before anyone draws it wider, and what it can be.
const WIDTH: f32 = 380.;
const NARROW: f32 = 340.;
const WIDE: f32 = 760.;
/// Under which name the client keeps the width.
const KEPT: &str = "besideWidth";

/// The width the person drew the panel to on this computer.
pub fn kept(cx: &App) -> Pixels {
    let kept: Option<f32> = Workspace::of(cx).store.choice(KEPT);
    px(kept.unwrap_or(WIDTH))
}
pub fn keep(width: Option<Pixels>, cx: &App) {
    let store = &Workspace::of(cx).store;
    store.choose(KEPT, &width.map(f32::from));
}
/// The width it has where there is `room` for it and the app. Most of the window stays the app's.
pub fn fitting(width: Pixels, room: Pixels) -> Pixels {
    limits(room).hold(width)
}
pub fn limits(room: Pixels) -> Limits {
    Limits::new(NARROW, px(WIDE).min(room * 0.6))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_app_keeps_its_room() {
        assert_eq!(fitting(px(380.), px(1400.)), px(380.));
        assert_eq!(fitting(px(900.), px(1400.)), px(760.));
        assert_eq!(fitting(px(700.), px(1000.)), px(600.));
        assert_eq!(fitting(px(100.), px(1000.)), px(340.));
    }

    #[test]
    fn a_page_that_has_the_assistant_gets_no_second_one() {
        let assistant = Beside {
            id: ASSISTANT,
            name: |_| SharedString::default(),
            face: |_, _| None,
            whole: |at| at.part(0) == Some(ASSISTANT),
            module: ASSISTANT,
            page: |_, _| unreachable!(),
        };
        let mut now = Now {
            has_own: Some("site".into()),
            ..Now::default()
        };
        for (at, has) in [
            (Route::of(["file", "site"]), true),
            (Route::of(["file", "sheet"]), false),
            (Route::of(["sites"]), false),
            (Route::of([ASSISTANT]), true),
        ] {
            now.at = Some(at.clone());
            assert_eq!(now.has_in_it(&assistant), has, "{at}");
        }
    }
}
