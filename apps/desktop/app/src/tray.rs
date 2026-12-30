//! Chat and sync share one system icon. Sync still owns the default for running in the background.

mod panel;
#[cfg(test)]
mod tour;

use crate::home::AfterSetup;
use futures_channel::mpsc;
use futures_util::StreamExt;
use gpui::{App, BorrowAppContext, EntityId, Global, Subscription};
use ows_computer::tray::{Line, OPENED, Shown, Sign, Tray};
use ows_drive::computer::{Folder, Stands, stands};
use ows_shell::{GoesOn, announce};
use ows_sync::report::{State, Status};
use ows_ui::{Route, Words, Workspace, open};
use std::sync::Arc;

struct Held {
    tray: Option<Tray>,
    pressed: mpsc::UnboundedSender<(Option<EntityId>, &'static str)>,
    workspace: Option<EntityId>,
    panel: Option<panel::Panel>,
    /// The client started with the computer, and its window waits on the taskbar until there is a sign.
    waits: bool,
    _folder: Option<Subscription>,
}
impl Global for Held {}

/// Follows the folder of whoever is signed in. The client calls it once, when its window is there.
pub fn begin(waits: bool, cx: &mut App) {
    listen(waits, cx);
    follow(cx);
    cx.observe_global::<Workspace>(follow).detach();
}

fn listen(waits: bool, cx: &mut App) {
    let (pressed, mut heard) = mpsc::unbounded();
    cx.set_global(Held {
        tray: None,
        panel: None,
        workspace: None,
        pressed,
        waits,
        _folder: None,
    });
    cx.spawn(async move |cx| {
        while let Some((workspace, name)) = heard.next().await {
            cx.update(|cx| {
                if workspace == cx.global::<Held>().workspace {
                    does(name, cx);
                }
            });
        }
    })
    .detach();
    cx.on_window_closed(|cx, id| {
        let held = cx.global_mut::<Held>();
        if held.panel.as_ref().is_some_and(|panel| panel.has(id)) {
            held.panel = None;
        }
    })
    .detach();
}

/// Whether there is a sign, which a window can go behind.
#[cfg(windows)]
pub fn is_there(cx: &App) -> bool {
    cx.try_global::<Held>()
        .is_some_and(|held| held.tray.is_some())
}

fn follow(cx: &mut App) {
    let workspace = Workspace::try_of(cx).map(|_| Workspace::hub(cx).entity_id());
    if workspace != cx.global::<Held>().workspace {
        panel::close(cx);
        let held = cx.global_mut::<Held>();
        held.workspace = workspace;
        held.tray = None;
    }
    let folder = Folder::current(cx);
    let followed = folder.map(|folder| cx.observe(&folder, |_, cx| draw(cx)));
    cx.global_mut::<Held>()._folder = followed;
    draw(cx);
}

fn chat(cx: &App) -> bool {
    Workspace::try_of(cx).is_some_and(|workspace| workspace.has("chat"))
}

fn previews(cx: &App) -> bool {
    chat(cx)
        && Workspace::of(cx)
            .store
            .choice(announce::WORDS)
            .unwrap_or(true)
        && Workspace::of(cx)
            .store
            .choice(announce::CHOICE)
            .unwrap_or(true)
}

fn draw(cx: &mut App) {
    let sync = Folder::current(cx).and_then(|folder| match &folder.read(cx).stands {
        Stands::On(_, shown) => Some(shown_as(&shown.status, cx)),
        _ => None,
    });
    let goes_on = sync.is_some();
    cx.set_global(GoesOn(goes_on));
    let shown = with_chat(sync, chat(cx), cfg!(windows) && previews(cx), cx);
    let name = cx.text("window.title");
    let hides = cx.update_global(|held: &mut Held, _| {
        match (shown, &mut held.tray) {
            (Some(shown), Some(tray)) => tray.show(shown),
            (None, tray) => *tray = None,
            (Some(shown), tray) => {
                let pressed = held.pressed.clone();
                let workspace = held.workspace;
                let heard = Arc::new(move |name| drop(pressed.unbounded_send((workspace, name))));
                *tray = Tray::new(&name, shown, heard);
            }
        }
        held.tray.is_some() && std::mem::take(&mut held.waits)
    });
    if hides && let Some(window) = crate::own_window(cx) {
        let _ = window.update(cx, |_, window, cx| {
            // One that the person has opened meanwhile stays.
            if !window.is_window_active() {
                crate::put_away(window, cx);
            }
        });
    }
}

fn shown_as(status: &Status, cx: &App) -> Shown {
    let (icon, words, lead) = stands(status, cx);
    let words = String::from(words);
    let does = |name, id: &str| Line::Does(name, cx.text(id).into());
    let pauses = match status.state {
        State::Paused => does("resume", "tray.resume"),
        _ => does("pause", "tray.pause"),
    };
    Shown {
        sign: sign_of(icon, status.conflicts.len()),
        preview: false,
        words: match lead {
            Some(lead) => format!("{words}\n{lead}"),
            None => words.clone(),
        },
        lines: vec![
            Line::Does("state", words),
            Line::Apart,
            does("folder", "tray.folder"),
            pauses,
            Line::Apart,
        ],
    }
}

fn with_chat(sync: Option<Shown>, chat: bool, previews: bool, cx: &App) -> Option<Shown> {
    let action = |name, id: &str| Line::Does(name, cx.text(id).into());
    let mut shown = match sync {
        Some(sync) => sync,
        None if chat => Shown {
            sign: Sign::Chat,
            words: cx.text("chat.name").into(),
            lines: vec![],
            preview: false,
        },
        None => return None,
    };
    if chat {
        let mut lines = vec![action("chat", "chat.name")];
        if !cfg!(target_os = "macos") {
            lines.push(action("unread", "chat.unread"));
        }
        lines.push(Line::Apart);
        lines.append(&mut shown.lines);
        shown.lines = lines;
        shown.preview = previews;
    }
    shown.lines.push(action("open", "tray.open"));
    shown.lines.push(action("quit", "window.quit"));
    Some(shown)
}

/// The sign for the icon that Drive shows of the same. What the person has to decide is trouble, whatever else goes on.
fn sign_of(icon: &str, conflicts: usize) -> Sign {
    match icon {
        _ if conflicts > 0 => Sign::Troubled,
        "refresh" => Sign::Works,
        "cloud_done" => Sign::Even,
        "pause" | "cloud_off" => Sign::Paused,
        _ => Sign::Troubled,
    }
}

fn go(route: Route, cx: &mut App) {
    crate::show(cx);
    if cx.has_global::<AfterSetup>() {
        cx.global_mut::<AfterSetup>().0 = Some(route);
        return;
    }
    if let Some(window) = crate::own_window(cx) {
        let _ = window.update(cx, |_, window, cx| open(route, window, cx));
    }
}

fn does(name: &str, cx: &mut App) {
    match name {
        "hover" if previews(cx) => return panel::show(true, cx),
        "leave" => return panel::leave(cx),
        "unread" if chat(cx) => return panel::show(false, cx),
        _ => panel::close(cx),
    }
    if matches!(name, OPENED | "chat") && chat(cx) {
        return go(Route::of(["chat"]), cx);
    }
    let folder = Folder::current(cx);
    let on = folder
        .as_ref()
        .and_then(|folder| match &folder.read(cx).stands {
            Stands::On(sync, shown) => Some((sync, shown)),
            _ => None,
        });
    match (name, on) {
        ("folder", Some((_, shown))) => cx.open_with_system(&shown.folder.clone()),
        ("pause", Some((sync, _))) => sync.pause(true),
        ("resume", Some((sync, _))) => sync.pause(false),
        ("quit", _) => crate::quit(cx),
        ("open", _) => crate::show(cx),
        (OPENED | "state", Some(_)) => go(Route::of(["sync"]), cx),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sign_says_what_drive_says() {
        assert_eq!(sign_of("cloud_done", 0), Sign::Even);
        assert_eq!(sign_of("refresh", 0), Sign::Works);
        assert_eq!(sign_of("cloud_off", 0), Sign::Paused);
        for icon in ["warning", "lock", "help", "error"] {
            assert_eq!(sign_of(icon, 0), Sign::Troubled, "{icon}");
        }
        assert_eq!(sign_of("cloud_done", 1), Sign::Troubled);
    }
}
