//! What Drive's own lists say of the files that are on this computer, and what their menu can do about it.

use super::{
    folder::{Folder, Stands},
    kept::Sign,
    open::{Then, came},
    trouble::stands,
};
use crate::{
    Drive,
    file::File,
    menus::{Action, Under, action},
};
use gpui::{AnyElement, App, Context, Entity, prelude::*, px};
use ows_sync::{
    known::Choice,
    remote::Id,
    report::State,
    run::{Shown, Sync},
    stand::Inside,
};
use ows_ui::{
    Named, Paints, Words,
    parts::symbol,
    tip::Tip,
    work::{apart, aside},
};
use std::collections::HashMap;

/// So many files of a list are asked about: those of a longer one that the person hardly gets to have no sign.
const MOST: usize = 2_000;

/// The files of the open list that are in the sync folder.
#[derive(Default)]
pub struct Here {
    about: HashMap<Id, Inside>,
    /// What the answer follows from: files that came or went. What moves changes nothing in it.
    seen: Option<(usize, usize)>,
    looks: bool,
    again: bool,
}

fn on<'a>(folder: &'a Entity<Folder>, cx: &'a App) -> Option<(&'a Sync, &'a Shown)> {
    match &folder.read(cx).stands {
        Stands::On(sync, shown) => Some((sync, shown)),
        _ => None,
    }
}

impl Drive {
    /// Hears of the client's sync folder from now on, where it has one.
    pub(crate) fn follow_folder(&mut self, cx: &mut Context<Self>) {
        if self.synced.is_none()
            && let Some(folder) = Folder::current(cx)
        {
            let followed = cx.observe(&folder, |this, _, cx| this.followed(cx));
            self._subscriptions.push(followed);
            self.synced = Some(folder);
            self.followed(cx);
        }
    }

    /// The folder is another one, or something in it came or went.
    fn followed(&mut self, cx: &mut Context<Self>) {
        let folder = self.synced.as_ref();
        let now = folder.and_then(|folder| on(folder, cx));
        let now = now.map(|(_, shown)| (shown.status.files, shown.status.waiting));
        if self.here.seen != now {
            self.here.seen = now;
            self.look_here(cx);
        }
        cx.notify();
    }

    /// Asks the folder about the files of the list. What was known stays until the answer comes.
    pub(crate) fn look_here(&mut self, cx: &mut Context<Self>) {
        let Some((sync, _)) = self.synced.as_ref().and_then(|folder| on(folder, cx)) else {
            self.here.about.clear();
            return;
        };
        if self.here.looks {
            self.here.again = true;
            return;
        }
        let files = self.listing.files().take(MOST);
        let answer = sync.about(files.map(|file| file.id.clone()).collect());
        self.here.looks = true;
        let answer = aside(move || answer.recv());
        cx.spawn(async move |this, cx| {
            let answer = answer.await;
            let _ = this.update(cx, |this, cx| {
                this.here.looks = false;
                if let Ok(Ok(about)) = answer {
                    let about = about.into_iter().map(|one| (one.id.clone(), one));
                    this.here.about = about.collect();
                }
                if std::mem::take(&mut this.here.again) {
                    this.look_here(cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// The sign beside a name: the file is on this computer, comes, or waits for something. One that is only in Drive has
    /// none, as everything in this list is in Drive.
    pub(crate) fn sign_here(&self, file: &File, cx: &App) -> Option<AnyElement> {
        let one = self.here.about.get(&file.id)?;
        let (_, shown) = on(self.synced.as_ref()?, cx)?;
        let of_it = |id: &Option<Id>| id.as_deref() == Some(file.id.as_str());
        let moves = shown.status.moving.iter().any(|moving| of_it(&moving.id));
        let sign = Sign::of(one, "", moves, shown, cx)?;
        let color = match sign.name {
            "away" => return None,
            "problem" | "waits" => sign.color,
            _ => cx.paint().on_surface_variant,
        };
        Some(
            gpui::div()
                .id("here")
                .relative()
                .flex_none()
                .child(symbol(sign.icon).size(px(14.)).text_color(color))
                .tip(sign.words)
                .named(format!("{} {}", sign.name, file.name))
                .into_any_element(),
        )
    }

    /// What can be done with these files on this computer, where there is a sync folder.
    pub(crate) fn acts_here(&self, files: &[File], cx: &App) -> Vec<Action> {
        // A document of the workspace is a link here: it has no bytes that could be here or not.
        let has_bytes = |file: &File| file.is_folder() || file.kind == "upload";
        let is_on = self.synced.as_ref().is_some_and(|it| on(it, cx).is_some());
        if !is_on || files.is_empty() || !files.iter().all(has_bytes) {
            return vec![];
        }
        let about = |file: &File| self.here.about.get(&file.id);
        let ids: Vec<Id> = files.iter().map(|file| file.id.clone()).collect();
        let may = files.iter().all(|file| file.capabilities.can_download);
        let kept = |file| about(file).is_some_and(|one| one.choice == Choice::Kept);
        let mut acts: Vec<Action> = vec![];
        if let [file] = files
            && about(file).is_some_and(|one| one.amount.here.files > 0 || one.is_folder)
        {
            let id = file.id.clone();
            let is_folder = file.is_folder();
            let text = cx.text("drive.sync.reveal");
            acts.push(action(
                "reveal",
                "folder_open",
                text,
                move |this, window, cx| {
                    this.show_here(&id, is_folder, window, cx);
                },
            ));
        }
        if !files.iter().all(kept) {
            let ids = ids.clone();
            let text = cx.text("drive.sync.always");
            let always = action("always-here", "check_circle", text, move |this, _, cx| {
                this.keep_here(&ids, cx);
            });
            acts.push(always.allowed(may));
        }
        if files
            .iter()
            .any(|file| about(file).is_some_and(|one| one.amount.here.bytes > 0))
        {
            let text = cx.text("drive.sync.freeUp");
            acts.push(action("free-up", "cloud", text, move |this, _, cx| {
                this.with_folder(cx, |sync, about| {
                    for id in ids.iter().filter(|id| about.contains_key(*id)) {
                        sync.free_up(id);
                    }
                });
            }));
        }
        acts.into_iter().map(|act| act.under(Under::Here)).collect()
    }

    /// These are always here from now on. What is in no kept folder becomes one of the kept things itself.
    fn keep_here(&mut self, ids: &[Id], cx: &mut Context<Self>) {
        self.with_folder(cx, |sync, about| {
            for id in ids {
                if !about.contains_key(id) {
                    sync.keep(id);
                }
                sync.choose(id, Choice::Kept);
            }
        });
    }
    fn with_folder(
        &mut self,
        cx: &mut Context<Self>,
        act: impl FnOnce(&Sync, &HashMap<Id, Inside>),
    ) {
        if let Some((sync, _)) = self.synced.as_ref().and_then(|folder| on(folder, cx)) {
            act(sync, &self.here.about);
        }
        self.look_here(cx);
    }

    fn show_here(
        &self,
        id: &str,
        is_folder: bool,
        window: &mut gpui::Window,
        cx: &mut Context<Self>,
    ) {
        let Some((sync, _)) = self.synced.as_ref().and_then(|folder| on(folder, cx)) else {
            return;
        };
        if is_folder {
            let place = sync.where_is(id);
            let place = aside(move || place.recv());
            cx.spawn(async move |_, cx| {
                if let Ok(Ok(place)) = place.await {
                    cx.update(|cx| cx.open_with_system(super::on::there(&place)));
                }
            })
            .detach();
            return;
        }
        let (answer, id) = (sync.fetch(id), id.to_owned());
        let answer = apart(move || answer.recv());
        cx.spawn_in(window, async move |_, cx| {
            if let Ok(Ok(fetched)) = answer.await {
                let _ = cx.update(|window, cx| came(fetched, Then::Show, &id, window, cx));
            }
        })
        .detach();
    }

    /// How the folder stands, at the end of its line on the left: with a sign, and in words under a resting pointer.
    pub(crate) fn sign_of_folder(&self, cx: &App) -> Option<AnyElement> {
        let (_, shown) = on(self.synced.as_ref()?, cx)?;
        let (icon, title, lead) = stands(&shown.status, cx);
        let paint = cx.paint();
        let color = match &shown.status.state {
            State::Asking(_) | State::Stuck(_) | State::Broken => paint.warning,
            _ if !shown.status.conflicts.is_empty() => paint.warning,
            _ => paint.on_chrome.opacity(0.7),
        };
        let words = match lead {
            Some(lead) => format!("{title}\n{lead}").into(),
            None => title,
        };
        Some(
            gpui::div()
                .id("sync-stands")
                .relative()
                .flex_none()
                .child(symbol(icon).size(px(16.)).text_color(color))
                .tip(words)
                .into_any_element(),
        )
    }

    /// What of the folder the person has to decide.
    pub(crate) fn decides(&self, cx: &App) -> usize {
        let shown = self.synced.as_ref().and_then(|folder| on(folder, cx));
        shown.map_or(0, |(_, shown)| {
            usize::from(matches!(shown.status.state, State::Asking(_)))
                + shown.status.conflicts.len()
        })
    }
}
