//! Opening a file of the synced folder, wherever its bytes are: one that is here opens at once, and one that is only in
//! Drive comes first.

use super::{
    folder::{Folder, Stands},
    trouble::why,
};
use futures_util::future::{Either, select};
use gpui::{App, Window};
use ows_sync::{report::State, run::Fetched};
use ows_ui::{
    Route, Words, open,
    parts::toast_note,
    said::{Kind, Said},
    work::apart,
};
use std::time::Duration;

/// The word that a file does not come during a pause, which goes with it.
pub(crate) const PAUSED: &str = "sync paused";
/// After so long a file is said to be on its way.
const SOON: Duration = Duration::from_millis(800);

/// What is done with a file once it is here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Then {
    /// The program that the system has for it opens it.
    Open,
    /// The folder it is in shows it.
    Show,
    Nothing,
}

/// Opens the file that a small one in the synced folder stands for. Where it cannot come, its page in the client opens.
pub fn open_file(id: &str, window: &mut Window, cx: &mut App) {
    let (folder, id) = (Folder::of(cx), id.to_owned());
    window
        .spawn(cx, async move |cx| {
            // The file may have started the client, whose folder is only being opened.
            let wait = Duration::from_millis(100);
            while let Ok(true) =
                cx.update(|_, cx| matches!(folder.read(cx).stands, Stands::Opening))
            {
                cx.background_executor().timer(wait).await;
            }
            let asked = cx.update(|_, cx| match &folder.read(cx).stands {
                Stands::On(sync, _) => Some(sync.fetch(&id)),
                _ => None,
            });
            let fetched = match asked {
                Ok(Some(answer)) => {
                    let answer = apart(move || answer.recv());
                    let timer = cx.background_executor().timer(SOON);
                    let answer = match select(answer, timer).await {
                        Either::Left((answer, _)) => answer,
                        Either::Right((_, answer)) => {
                            let _ = cx.update(|window, cx| {
                                toast_note(cx.text("drive.sync.fetch.comes"), window, cx);
                            });
                            answer.await
                        }
                    };
                    answer.ok().and_then(Result::ok)
                }
                Ok(None) => Some(Fetched::Unknown),
                Err(_) => None,
            };
            let _ = cx.update(|window, cx| {
                // Without an answer the folder was closed meanwhile.
                let fetched = fetched.unwrap_or(Fetched::Unknown);
                if !matches!(fetched, Fetched::Here(_) | Fetched::Unknown) {
                    page(&id, window, cx);
                }
                came(fetched, Then::Open, &id, window, cx);
            });
        })
        .detach();
}

fn page(id: &str, window: &mut Window, cx: &mut App) {
    open(Route::of(["file", id]), window, cx);
}

/// Goes on with a file that was asked for, or says why it does not come.
pub(crate) fn came(fetched: Fetched, then: Then, id: &str, window: &mut Window, cx: &mut App) {
    match fetched {
        Fetched::Here(path) => match then {
            Then::Open => cx.open_with_system(&path),
            Then::Show => cx.reveal_path(&path),
            Then::Nothing => {}
        },
        Fetched::Not(problem) => toast_note(why(&problem, cx), window, cx),
        Fetched::While(State::Paused) => {
            let goes_on = cx.text("drive.sync.resume");
            Said::new(Kind::Note, cx.text("drive.sync.fetch.paused"))
                .action(goes_on, |_, cx| {
                    if let Stands::On(sync, _) = &Folder::of(cx).read(cx).stands {
                        sync.pause(false);
                    }
                })
                .only(PAUSED)
                .say(window, cx);
        }
        Fetched::While(State::Offline) => {
            toast_note(cx.text("drive.sync.fetch.offline"), window, cx)
        }
        Fetched::While(_) => toast_note(cx.text("drive.sync.fetch.stands"), window, cx),
        Fetched::Unknown => page(id, window, cx),
    }
}
