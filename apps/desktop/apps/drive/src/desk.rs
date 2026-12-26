//! The widget of the Workbench's desk that this app draws: the files a person last worked on, as the papers they are.
//! The page's is `modules/drive/client/RecentWidget.tsx`.

mod drawing;
mod layouts;
mod page;
mod paper;

use crate::{
    acts::path_of,
    catalog::Catalog,
    content::is_shown_here,
    file::File,
    place::{Place, Seen},
};
use gpui::{App, AppContext, Context, Entity, SharedString, Subscription, Task, Window, px};
use ows_api::drive::{FileVersions, FileVersionsInput, PolicyCreationGet, PolicyCreationGetInput};
use ows_client::Api;
use ows_ui::{
    Answer, Calls, Loaded, Route, When, Words, Workspace,
    desk::{Frame, Size, Tile, Widget, Write, Wrote, offer as offers},
    open,
    parts::{toast_problem, toast_with},
    tile,
};
use serde_json::{Value, json};
use std::time::Duration;

pub fn offer() {
    offers(&[Widget {
        // In two parts, or the test of the texts would take it for the id of one.
        id: concat!("drive.", "recent"),
        app: "drive",
        icon: Some("history"),
        color: 0x0097a7ff,
        label: "drive.widget.recent.label",
        about: "drive.widget.recent.description",
        view: tile!(Recent),
    }]);
}

/// The kinds that can be made here, in this order.
const NEW: [&str; 3] = ["doc", "sheet", "slide"];
/// How many files are kept: what the largest size shows.
const MOST: usize = 7;
/// The longest name the workspace takes.
const NAME: usize = 200;
const HOUR: i64 = 3_600_000;

/// When the person last had to do with a file. One of someone else's that was never opened here comes after all of
/// those.
fn touched(file: &File) -> i64 {
    let own = if file.owner.me { file.modified() } else { 0 };
    file.opened().unwrap_or(0).max(own)
}
/// When it was touched, or changed by whoever has it.
fn when(file: &File) -> i64 {
    match touched(file) {
        0 => file.modified(),
        at => at,
    }
}

/// The time of today, and the date of any other day, as the page writes it.
fn say(at: i64, cx: &App) -> String {
    let clock = cx.clock();
    if clock.at(at).date() == clock.now().date() {
        clock.time(at)
    } else {
        clock.date(at)
    }
}

/// A star or a new name counts as a change, and would send the page away from under the hand. The order stays until a
/// file is opened.
#[derive(Clone, Debug)]
struct Held {
    ids: Vec<String>,
    at: i64,
}
/// The files the person touched last, the latest first, and whether the order that was held still holds.
fn latest(files: Vec<File>, held: Option<Held>) -> (Vec<File>, Option<Held>) {
    let held = held.filter(|held| {
        let opened = files.iter().filter_map(File::opened).max();
        opened.is_none_or(|opened| opened <= held.at)
    });
    let place = |file: &File| {
        let ids = held.as_ref().map_or(&[][..], |held| &held.ids);
        ids.iter().position(|id| *id == file.id).unwrap_or(99)
    };
    let catalog = Catalog::new(files);
    let mut kept: Vec<&File> = catalog.kept().filter(|file| !file.is_folder()).collect();
    kept.sort_by_key(|file| {
        let latest = std::cmp::Reverse((touched(file), file.modified()));
        (place(file), latest)
    });
    (kept.into_iter().take(MOST).cloned().collect(), held)
}

/// Who changed a file last, and when.
#[derive(Clone, Debug)]
struct Changed {
    id: String,
    name: String,
    at: i64,
}
/// What the widget shows.
struct Shown {
    files: Vec<File>,
    changed: Option<Changed>,
    kinds: Vec<&'static str>,
}

fn read(api: &Api, size: Size, held: Option<Held>) -> Answer<(Shown, Option<Held>)> {
    let files = api.get::<Vec<File>>("/workspace-api/files")?;
    let (files, held) = latest(files, held);
    // Neither is worth an error: the files are what the person came for.
    let kinds = (size == Size::Large)
        .then(|| api.call::<PolicyCreationGet>(&PolicyCreationGetInput::default()))
        .and_then(Result::ok)
        .filter(|policy| policy.allow_file_creation)
        .map_or(vec![], |policy| {
            let may = |kind: &&str| !policy.disabled_kinds.contains_key(*kind);
            NEW.into_iter().filter(may).collect()
        });
    let first = files.first().filter(|_| size == Size::Small);
    let changed = first
        .and_then(|file| {
            let input = FileVersionsInput {
                id: file.id.clone(),
            };
            api.call::<FileVersions>(&input).ok()
        })
        .and_then(|file| file.versions.into_iter().next())
        .and_then(|version| {
            Some(Changed {
                id: version.created_by,
                name: version.created_by_name.filter(|name| !name.is_empty())?,
                at: version.created_at as i64,
            })
        });
    let shown = Shown {
        files,
        changed,
        kinds,
    };
    Ok((shown, held))
}

/// What a person changes of a file from here.
#[derive(Clone, Debug)]
enum Change {
    Star(bool),
    Name(String),
}
impl Change {
    fn apply(&self, file: &mut File) {
        match self {
            Self::Star(on) => file.starred = Some(*on),
            Self::Name(name) => name.clone_into(&mut file.name),
        }
    }
    /// The same thing of the file as it is.
    fn back(&self, file: &File) -> Self {
        match self {
            Self::Star(_) => Self::Star(file.is_starred()),
            Self::Name(_) => Self::Name(file.name.clone()),
        }
    }
    fn input(&self) -> Value {
        match self {
            Self::Star(on) => json!({ "starred": on }),
            Self::Name(name) => json!({ "name": name }),
        }
    }
}

/// What is under way: one thing at a time.
#[derive(Clone, Debug, PartialEq)]
enum Busy {
    File(String),
    Make(&'static str),
}

struct Naming {
    id: String,
    write: Entity<Write>,
    _heard: Subscription,
}

pub struct Recent {
    frame: Frame,
    shown: Loaded<Shown>,
    held: Option<Held>,
    busy: Option<Busy>,
    naming: Option<Naming>,
    /// Counts the readings: only the answer to the last one is shown.
    turn: usize,
    _heard: Option<(Subscription, Task<()>)>,
}

impl Tile for Recent {
    fn new(frame: Frame, _: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut this = Self {
            frame,
            shown: Loaded::Waiting,
            held: None,
            busy: None,
            naming: None,
            turn: 0,
            _heard: None,
        };
        if frame.sample {
            this.shown = Loaded::Ready(sample(cx));
        } else {
            this._heard = Some((cx.follow(&["files.file."], Self::read), each_minute(cx)));
            this.read(cx);
        }
        this
    }
    fn frame(&mut self, frame: Frame, _: &mut Window, cx: &mut Context<Self>) {
        // What is read beside the files depends on what there is room for.
        let other = self.frame.size != frame.size;
        self.frame = frame;
        if let Some(naming) = &self.naming {
            naming.write.update(cx, |write, cx| write.frame(frame, cx));
        }
        if other && !frame.sample {
            self.read(cx);
        }
    }
    fn is_empty(&self) -> bool {
        self.shown
            .ready()
            .is_some_and(|shown| shown.files.is_empty())
    }
    fn back(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.read(cx);
    }
}

/// Draws it anew once a minute: "9:41 AM" is "yesterday" one day later, without a word from the workspace.
fn each_minute<V: 'static>(cx: &mut Context<V>) -> Task<()> {
    cx.spawn(async move |view, cx| {
        loop {
            let minute = cx.background_executor().timer(Duration::from_secs(60));
            minute.await;
            if view.update(cx, |_, cx| cx.notify()).is_err() {
                return;
            }
        }
    })
}

impl Recent {
    fn read(&mut self, cx: &mut Context<Self>) {
        self.turn += 1;
        let (turn, size, held) = (self.turn, self.frame.size, self.held.clone());
        cx.work(
            move |api| read(&api, size, held),
            move |this, answer, cx| {
                if this.turn != turn {
                    return;
                }
                this.shown.take(answer.map(|(shown, held)| {
                    this.held = held;
                    shown
                }));
                cx.notify();
            },
        );
    }

    /// Opens a file as Drive does: what is shown here in its preview, the rest in the app of its kind.
    fn open(&mut self, file: &File, window: &mut Window, cx: &mut Context<Self>) {
        if self.frame.sample {
            return;
        }
        let now = cx.clock().now().timestamp().as_millisecond();
        let id = file.id.clone();
        cx.work(
            move |api| api.patch::<Value>(&path_of(&id), &json!({ "openedAt": now })),
            // It is no matter for the person when this alone does not work.
            |_, _, _| {},
        );
        if is_shown_here(file) {
            open(Place::Preview(Seen::now(file)).route(), window, cx);
        } else {
            Workspace::expect_file(&file.id, &file.name, &file.kind, cx);
            open(Route::of(["file", &file.id]), window, cx);
        }
    }

    fn star(&mut self, file: &File, window: &mut Window, cx: &mut Context<Self>) {
        let on = !file.is_starred();
        let said = cx.text(if on {
            "drive.addedToStarred"
        } else {
            "drive.removedFromStarred"
        });
        self.change(&file.id, Change::Star(on), Some(said), window, cx);
    }

    /// Shows a change at once and sends it. It says what was done, with a way back; what goes back says nothing.
    fn change(
        &mut self,
        id: &str,
        change: Change,
        said: Option<SharedString>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.busy.is_some() || self.frame.sample {
            return;
        }
        let now = cx.clock().now().timestamp().as_millisecond();
        let Some(back) = self.alter(id, &change, now) else {
            return;
        };
        self.busy = Some(Busy::File(id.to_owned()));
        let (id, path, input) = (id.to_owned(), path_of(id), change.input());
        cx.work_in(
            window,
            move |api| api.patch::<Value>(&path, &input),
            move |this, answer, window, cx| {
                this.busy = None;
                if let Err(error) = &answer {
                    this.alter(&id, &back, now);
                    toast_problem(error, window, cx);
                }
                if matches!(change, Change::Name(_)) {
                    this.named(answer.is_ok(), window, cx);
                }
                if let (Ok(_), Some(said)) = (answer, said) {
                    let view = cx.weak_entity();
                    let undo = move |window: &mut Window, cx: &mut App| {
                        let _ = view.update(cx, |this, cx| {
                            this.change(&id, back.clone(), None, window, cx);
                        });
                    };
                    toast_with(said, cx.text("drive.undo"), undo, window, cx);
                }
                this.read(cx);
                cx.notify();
            },
        );
        cx.notify();
    }
    /// Changes what is shown of a file, and holds the order it is shown in. The way back, where the file is there.
    fn alter(&mut self, id: &str, change: &Change, now: i64) -> Option<Change> {
        let files = &mut self.shown.ready_mut()?.files;
        let ids = files.iter().map(|file| file.id.clone()).collect();
        let file = files.iter_mut().find(|file| file.id == id)?;
        let back = change.back(file);
        change.apply(file);
        self.held = Some(Held { ids, at: now });
        Some(back)
    }

    /// The name of a file becomes a line to write in, on the page itself.
    fn rename(&mut self, file: &File, window: &mut Window, cx: &mut Context<Self>) {
        if self.frame.sample {
            return;
        }
        let (frame, colors) = (self.frame, layouts::field(&self.frame, cx));
        let (label, action) = (cx.text("drive.rename"), cx.text("ui.save"));
        let name = file.name.clone();
        let write = cx.new(|cx| {
            let write = Write::new(frame, label, action, "check", name, window, cx);
            write.tints(colors).most(NAME)
        });
        write.update(cx, |write, cx| write.focus(window, cx));
        let before = file.clone();
        let heard = cx.subscribe_in(&write, window, move |this, _, wrote, window, cx| {
            match wrote {
                Wrote::Send(name) if *name != before.name => {
                    let said = cx.text_with("drive.desk.renamed", &[("name", name.into())]);
                    let change = Change::Name(name.clone());
                    this.change(&before.id, change, Some(said), window, cx);
                }
                _ => this.naming = None,
            }
            cx.notify();
        });
        self.naming = Some(Naming {
            id: file.id.clone(),
            write,
            _heard: heard,
        });
        cx.notify();
    }
    /// The new name was taken, or it was not and stays in the line.
    fn named(&mut self, taken: bool, window: &mut Window, cx: &mut Context<Self>) {
        if taken {
            self.naming = None;
        } else if let Some(naming) = &self.naming {
            let write = naming.write.clone();
            write.update(cx, |write, cx| write.sent(false, window, cx));
        }
    }

    /// Makes an empty file among the person's own, and opens it.
    fn make(&mut self, kind: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        if self.busy.is_some() || self.frame.sample {
            return;
        }
        self.busy = Some(Busy::Make(kind));
        let name = cx.text(&format!("drive.untitled.{kind}"));
        let input = json!({ "kind": kind, "name": name.as_ref(), "parentId": null });
        cx.work_in(
            window,
            move |api| api.post::<File>("/workspace-api/files", &input),
            |this, answer, window, cx| {
                this.busy = None;
                match answer {
                    Ok(file) => {
                        Workspace::expect_file(&file.id, &file.name, &file.kind, cx);
                        open(Route::of(["file", &file.id]), window, cx);
                    }
                    Err(error) => toast_problem(&error, window, cx),
                }
                cx.notify();
            },
        );
        cx.notify();
    }
}

/// Files as a person may have them, for the dialogs.
fn sample(cx: &App) -> Shown {
    let now = cx.clock().now().timestamp().as_millisecond();
    let file = |id: &str, kind: &str, name: &str, hours: i64, words: Option<String>| {
        let name = cx.text(&format!("drive.desk.sample.{name}")).to_string();
        File {
            id: id.into(),
            kind: kind.into(),
            preview: words.map(|words| format!("{name}\n{words}")),
            name,
            modified_at: (now - hours * HOUR) as f64,
            starred: Some(id == "sample-b"),
            ..Default::default()
        }
    };
    let words = |id: &str| Some(cx.text(&format!("drive.desk.sample.{id}")).to_string());
    // Nothing is said in it: the cells stand for words of any language.
    let long = |letters: usize| "\u{4e00}".repeat(letters);
    let mut rows = vec![[long(2), long(2), long(2)].join("\t")];
    for (letters, planned, spent) in [
        (4, 180_000, 138_000),
        (3, 96_000, 64_500),
        (4, 64_000, 5_800),
        (2, 40_000, 33_200),
        (3, 25_000, 25_000),
        (4, 12_000, 9_000),
        (2, 417_000, 275_500),
    ] {
        rows.push(format!("{}\t{planned}\t{spent}", long(letters)));
    }
    Shown {
        files: vec![
            file("sample-a", "doc", "scope", 1, words("scopeText")),
            file("sample-b", "sheet", "budget", 2, Some(rows.join("\n"))),
            file("sample-deck", "slide", "launch", 3, None),
            file("sample-d", "doc", "report", 20, words("reportText")),
            file("sample-e", "board", "walk", 27, None),
            file("sample-f", "base", "suppliers", 40, None),
        ],
        changed: Some(Changed {
            id: "sample-person".into(),
            name: cx.text("drive.desk.sample.person").to_string(),
            at: now - HOUR,
        }),
        kinds: NEW.to_vec(),
    }
}

/// A plain measure, such as a face's, at the size the widget is drawn in now.
fn drawn(size: f32, window: &Window) -> f32 {
    size * (window.rem_size() / px(16.))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::tests::file as made;

    fn file(id: &str, modified: i64, opened: Option<i64>, me: bool) -> File {
        let mut file = made(id, "doc", None);
        file.modified_at = modified as f64;
        file.opened_at = opened.map(|at| at as f64);
        file.owner.me = me;
        file
    }
    fn ids(files: &[File]) -> Vec<&str> {
        files.iter().map(|file| file.id.as_str()).collect()
    }

    #[test]
    fn what_was_never_opened_comes_after_all_that_was() {
        let mut folder = made("folder", "folder", None);
        folder.modified_at = 99.;
        let mut gone = file("gone", 98, None, true);
        gone.trashed_at = Some(98.);
        let (files, _) = latest(
            vec![
                file("theirs", 90, None, false),
                file("own", 20, Some(5), true),
                file("opened", 10, Some(30), false),
                folder,
                gone,
            ],
            None,
        );
        assert_eq!(ids(&files), ["opened", "own", "theirs"]);
        assert_eq!(when(&files[2]), 90);
    }

    #[test]
    fn the_order_holds_until_a_file_is_opened() {
        let held = |at| {
            Some(Held {
                ids: vec!["b".into(), "a".into()],
                at,
            })
        };
        let files = || {
            vec![
                file("a", 50, None, true),
                file("b", 20, Some(30), true),
                file("new", 60, None, true),
            ]
        };
        let (order, still) = latest(files(), held(40));
        assert_eq!(ids(&order), ["b", "a", "new"]);
        assert!(still.is_some());
        let (order, still) = latest(files(), held(25));
        assert_eq!(ids(&order), ["new", "a", "b"]);
        assert!(still.is_none());
    }
}
