//! A film or a sound, played where it stands. What cannot be played here is given to the system's own player, and it is
//! said that it plays there.

use super::*;
use ows_client::transfer;
use ows_ui::{
    capture::{Scrap, film::Player},
    parts::{toast_note, toast_problem},
    work,
};
use std::path::PathBuf;

/// The largest file that is fetched to be played here. A longer film is left to the system.
const LARGEST: i64 = 512 * 1024 * 1024;

/// A file that was fetched, with its player. The file is gone when it is no longer shown.
pub(super) struct Played {
    file: Arc<Scrap>,
    player: Entity<Player>,
}

impl Preview {
    /// Fetches the file and opens it here, without playing it.
    pub(super) fn open_to_play(&mut self, cx: &mut Context<Self>) {
        if self.file.bytes() > LARGEST {
            self.shown = Loaded::Ready(Shown::Nothing);
            return cx.notify();
        }
        let api = Workspace::of(cx).api.clone();
        let path = path_of(&self.file, self.seen.version.as_deref());
        let ending = self.file.extension();
        let fetched = work::apart(move || {
            let failed = |error: std::io::Error| CallError::Unreadable(error.to_string());
            let file = Scrap::new(&ending).map_err(failed)?;
            transfer::download(&api, &path, file.path(), |_, _| true)?;
            Ok(Arc::new(file))
        });
        cx.spawn(async move |this, cx| {
            let Ok(fetched) = fetched.await else {
                return;
            };
            let _ = this.update(cx, |this, cx| {
                let shown = fetched.map(|file: Arc<Scrap>| {
                    let path = file.path().to_owned();
                    let player =
                        cx.new(|cx| Player::new(path, Some(file.clone()), false, cx).filling());
                    // It says when it is open, and when it cannot be.
                    cx.observe(&player, |_, _, cx| cx.notify()).detach();
                    Shown::Played(Played { file, player })
                });
                this.shown.take(shown);
                cx.notify();
            });
        })
        .detach();
    }

    /// Gives the file to the system's player.
    fn play_outside(&mut self, cx: &mut Context<Self>) {
        self.hand_over(
            |this, answer, cx| match answer {
                Ok(path) => cx.open_with_system(&path),
                Err(error) => this.problem = Some(cx.problem(&error)),
            },
            cx,
        );
    }
    /// Gives a PDF to the system's own app for it, which prints. The client draws pages and has no way to a printer.
    pub(super) fn print(&mut self, window: &Window, cx: &mut Context<Self>) {
        let window = window.window_handle();
        self.hand_over(
            move |_, answer, cx| {
                if let Ok(path) = &answer {
                    cx.open_with_system(path);
                }
                let _ = window.update(cx, |_, window, cx| match answer {
                    Ok(_) => toast_note(cx.text("drive.preview.printedOutside"), window, cx),
                    Err(error) => toast_problem(&error, window, cx),
                });
            },
            cx,
        );
    }

    /// Lays the file where the system's apps can open it: as it was fetched already, or fetched for it.
    fn hand_over(
        &mut self,
        then: impl FnOnce(&mut Self, Answer<PathBuf>, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) {
        let (path, name) = (
            path_of(&self.file, self.seen.version.as_deref()),
            name_on_disk(&self.file.name),
        );
        let here = match &self.shown {
            Loaded::Ready(Shown::Played(played)) => Some(played.file.clone()),
            _ => None,
        };
        (self.fetching, self.problem) = (true, None);
        cx.work(
            move |api| fetch(&api, &path, &name, here.as_ref().map(|file| file.path())),
            |this, answer, cx| {
                this.fetching = false;
                then(this, answer, cx);
                cx.notify();
            },
        );
        cx.notify();
    }

    pub(super) fn draw_played(&self, played: &Played, cx: &mut Context<Self>) -> AnyElement {
        let player = played.player.read(cx);
        if player.trouble().is_some() {
            return self.draw_outside(cx);
        }
        if !player.is_open() {
            return waiting(cx).into_any_element();
        }
        let is_sound = player.is_sound();
        let (player, ground) = (played.player.clone(), cx.paint().surface_container);
        if is_sound {
            let line = div().w(px(420.)).max_w_full().h(px(48.)).px(px(4.));
            return column()
                .size_full()
                .items_center()
                .justify_center()
                .gap(px(16.))
                .p(px(16.))
                .child(self.file.mark(56., cx))
                .child(line.rounded_full().bg(ground).child(player))
                .named("sound")
                .into_any_element();
        }
        div()
            .size_full()
            .p(px(16.))
            .bg(ground)
            .child(player)
            .named("video")
            .into_any_element()
    }

    /// In place of what is not played here.
    pub(super) fn draw_outside(&self, cx: &mut Context<Self>) -> AnyElement {
        let text = cx.text(if self.fetching {
            "drive.waitingForFileContent"
        } else {
            "drive.preview.play"
        });
        let play = button("play")
            .primary()
            .label(text)
            .waits(self.fetching, cx)
            .on_click(cx.listener(|this, _, _, cx| this.play_outside(cx)))
            .named("play")
            .into_any_element();
        self.draw_card("drive.preview.playedOutside", Some(play), cx)
    }
}
