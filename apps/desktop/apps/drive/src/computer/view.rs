//! The synced folder as Drive, its settings and the first run show it.

use super::{
    begin::Begin,
    choose::{Choose, Chosen, whole},
    folder::{Folder, Stands},
    kept::{STEP, Step},
    trouble::unfit,
};
use gpui::{
    App, Context, Entity, EventEmitter, PathPromptOptions, Render, Subscription, Window, div,
    prelude::*, px,
};
use gpui_component::scroll::ScrollableElement;
use ows_sync::{
    known::Choice,
    remote::Id,
    run::{Place, Shown, Sync},
    stand::Inside,
};
use ows_ui::{
    Loaded, Named, Words,
    cards::{Tone, block, note},
    parts::{
        Ask, Worded, card, column, confirm, glyph, heading, main_head, quiet, small_button, toast,
        waiting_rows,
    },
    pieces,
    work::aside,
};
use std::{collections::BTreeSet, path::PathBuf};

/// How wide the page is at most: its lines are short.
pub(crate) const WIDTH: f32 = 760.;
/// How high the tree of folders is in its dialog.
const TREE: f32 = 300.;

/// Syncing has begun: the first run goes on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Begun;
impl EventEmitter<Begun> for SyncFolder {}
/// The person wants to set something: Drive opens its settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SetsUp;
impl EventEmitter<SetsUp> for SyncFolder {}

/// Where it is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum At {
    /// As a place of Drive, with a head of its own.
    Drive,
    FirstRun,
    /// What is set of it, in Drive's settings.
    Settings,
}

/// What is shown under how things stand.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Part {
    #[default]
    Files,
    Activity,
}

pub struct SyncFolder {
    pub(crate) folder: Entity<Folder>,
    pub(crate) begin: Option<Begin>,
    pub(crate) part: Part,
    /// The lists the person wants to see all of.
    pub(crate) whole: Vec<&'static str>,
    /// The folders from a kept one down to the one that is looked into, and what is in that.
    pub(crate) way: Vec<Step>,
    pub(crate) inside: Loaded<Vec<Inside>>,
    /// So many of it are drawn.
    pub(crate) most: usize,
    /// It is being asked for, and has to be asked for once more after that.
    pub(crate) looks: bool,
    pub(crate) looks_again: bool,
    /// The files the person wants now.
    pub(crate) fetching: BTreeSet<Id>,
    /// What the list of a folder follows from, besides what is in Drive.
    before: Option<Box<Shown>>,
    pub(crate) at: At,
    _changed: Subscription,
}

/// Asks the system for a folder.
pub(crate) fn pick(
    folder: &Entity<Folder>,
    window: &mut Window,
    cx: &mut Context<SyncFolder>,
    then: impl FnOnce(&mut SyncFolder, PathBuf, &mut Window, &mut Context<SyncFolder>) + 'static,
) {
    let picked = folder.read(cx).means.picked.clone();
    let asked = picked.is_none().then(|| {
        cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: None,
        })
    });
    cx.spawn_in(window, async move |this, cx| {
        let answer = match asked {
            Some(asked) => asked.await.ok().and_then(Result::ok).flatten(),
            None => picked.map(|picked| vec![picked]),
        };
        if let Some(place) = answer.and_then(|mut paths| paths.pop()) {
            let _ = this.update_in(cx, |this, window, cx| {
                then(this, place, window, cx);
                cx.notify();
            });
        }
    })
    .detach();
}

impl SyncFolder {
    pub(crate) fn new(at: At, cx: &mut Context<Self>) -> Self {
        let folder = Folder::of(cx);
        let _changed = cx.observe(&folder, |this, _, cx| this.changed(cx));
        let mut this = Self {
            folder,
            begin: None,
            part: Part::default(),
            whole: vec![],
            way: vec![],
            inside: Loaded::Waiting,
            most: STEP,
            looks: false,
            looks_again: false,
            fetching: BTreeSet::new(),
            before: None,
            at,
            _changed,
        };
        this.changed(cx);
        this
    }

    fn changed(&mut self, cx: &mut Context<Self>) {
        let off = matches!(self.folder.read(cx).stands, Stands::Off);
        if off && self.begin.is_none() && self.at != At::Settings {
            self.begin = Some(Begin::new(&self.folder, cx));
        }
        self.follow(cx);
        cx.notify();
    }
    /// The list of the folder that is looked into is another once something came or went. What moves says so many times a
    /// second, and changes nothing in it.
    fn follow(&mut self, cx: &mut Context<Self>) {
        let now = self.sync(cx).map(|(_, shown)| Box::new(shown.clone()));
        let Some(now) = now else {
            self.way.clear();
            self.before = None;
            return;
        };
        let same = self.before.as_ref().is_some_and(|before| {
            let of = |shown: &Shown| (shown.status.files, shown.status.waiting);
            before.places == now.places
                && before.chosen == now.chosen
                && before.without == now.without
                && before.status.troubles == now.status.troubles
                && before.status.conflicts == now.status.conflicts
                && of(before) == of(&now)
        });
        self.before = Some(now);
        if !same {
            self.look(cx);
        }
    }

    pub(crate) fn sync<'a>(&self, cx: &'a App) -> Option<(&'a Sync, &'a Shown)> {
        match &self.folder.read(cx).stands {
            Stands::On(sync, shown) => Some((sync, shown)),
            _ => None,
        }
    }

    /// The person says where the folder is now.
    pub(crate) fn moved(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        pick(&self.folder, window, cx, |this, place, window, cx| {
            let Some((sync, _)) = this.sync(cx) else {
                return;
            };
            let mut same = vec![sync.moved_to(&place)];
            if Folder::at(&place) != place {
                // They may have named the folder it is in.
                same.push(sync.moved_to(&Folder::at(&place)));
            }
            let same = aside(move || same.into_iter().any(|same| same.recv() == Ok(true)));
            cx.spawn_in(window, async move |_, cx| {
                if same.await == Ok(false) {
                    let _ = cx.update(|window, cx| {
                        toast(cx.text("drive.sync.moved.other"), window, cx);
                    });
                }
            })
            .detach();
        });
    }

    pub(crate) fn choose(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((_, shown)) = self.sync(cx) else {
            return;
        };
        let ids = |places: &[Place]| -> Vec<Id> { places.iter().map(|p| p.id.clone()).collect() };
        let before = Chosen::of(ids(&shown.places), ids(&shown.without));
        let means = self.folder.read(cx).means.clone();
        let folder = shown.folder.clone();
        // What is chosen anew is as what is there already.
        let fetches = shown.places.iter().any(|one| one.choice == Choice::Fetched);
        let room = (!fetches).then(|| means.files.room(&folder)).flatten();
        let choose = cx.new(|cx| Choose::new(means.remote, before.clone(), TREE, cx));
        let (drawn, this, was) = (choose.clone(), cx.entity(), before.clone());
        let body = move |_: &mut Window, cx: &mut App| {
            let now = &drawn.read(cx).chosen;
            let leaves = !was.places.is_subset(&now.places) || !now.without.is_subset(&was.without);
            let whole = whole(drawn.read(cx), room, cx);
            column()
                .gap(px(10.))
                .child(drawn.clone())
                .children(whole.map(|(text, _)| quiet(text, cx)))
                .when(leaves, |body| {
                    let leave = cx.text("drive.sync.choose.leave");
                    body.child(note("info", leave, Tone::Look, cx).named("leaves"))
                })
                .into_any_element()
        };
        Ask::new(
            cx.text("drive.sync.choose.title"),
            cx.text("drive.sync.choose.save"),
        )
        .width(560.)
        .open(
            body,
            move |_, cx| {
                let chosen = choose.read(cx).chosen.clone();
                if chosen.places.is_empty() {
                    return false;
                }
                let bytes = choose.read(cx).whole().map_or(0, |(_, bytes)| bytes);
                let choice = if fetches {
                    Choice::Fetched
                } else {
                    let folders = this.read(cx).folder.read(cx);
                    folders.proposal(&folder, bytes, cx)
                };
                if let Some((sync, _)) = this.read(cx).sync(cx) {
                    for id in before.places.difference(&chosen.places) {
                        sync.leave(id);
                    }
                    for id in chosen.places.difference(&before.places) {
                        sync.keep(id);
                        sync.choose(id, choice);
                    }
                    // What stays out is said first, so that nothing of it sets out in between.
                    for id in chosen.without.difference(&before.without) {
                        sync.leave_out(id);
                    }
                    for id in before.without.difference(&chosen.without) {
                        sync.take_in(id);
                    }
                }
                true
            },
            window,
            cx,
        );
    }

    pub(crate) fn stop(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let unsent = self.sync(cx).map_or(0, |(_, shown)| shown.unsent);
        let mut lead = cx.text("drive.sync.stop.lead").to_string();
        if unsent > 0 {
            let more = cx.text_with("drive.sync.stop.unsent", &[("count", unsent.into())]);
            lead = format!("{lead} {more}");
        }
        let folder = self.folder.clone();
        confirm(
            cx.text("drive.sync.stop.title"),
            lead,
            cx.text("drive.sync.stop.action"),
            unsent > 0,
            move |_, cx| folder.update(cx, |folder, cx| folder.stop(cx)),
            window,
            cx,
        );
    }

    pub(crate) fn try_again(&self, cx: &App) {
        if let Some((sync, _)) = self.sync(cx) {
            sync.try_again();
        }
    }
}

impl Render for SyncFolder {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let folder = self.folder.clone();
        let shown = self.sync(cx).map(|(_, shown)| shown.clone());
        if self.at == At::Settings {
            return match shown {
                Some(shown) => column()
                    .gap(px(8.))
                    .child(heading(cx.text("drive.sync.name")))
                    .child(self.settings(&shown, cx)),
                None => self.set_up(cx),
            };
        }
        let failed = match &folder.read(cx).stands {
            Stands::Failed(why) => Some(unfit(why, cx)),
            _ => None,
        };
        let begins = matches!(folder.read(cx).stands, Stands::Off);
        let foot = self.begin.as_ref().filter(|_| begins);
        let foot = foot.map(|begin| self.draw_foot(begin, cx));
        let body = match (&self.begin, shown, failed) {
            (_, Some(shown), _) => self.on(&shown, cx),
            (_, _, Some(why)) => {
                let again = small_button("retry")
                    .icon(glyph("refresh"))
                    .worded(cx.text("drive.sync.tryAgain"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.folder.update(cx, |folder, cx| folder.open(cx));
                    }))
                    .named("retry");
                let title = cx.text("drive.sync.state.failed");
                block(title, None, vec![again.into_any_element()], cx).child(note(
                    "error",
                    why,
                    Tone::Bad,
                    cx,
                ))
            }
            (Some(begin), ..) => self.begin_part(begin, cx),
            _ => card(cx).child(waiting_rows(3)),
        };
        let page = column()
            .id("sync")
            .size_full()
            .overflow_y_scrollbar()
            .child(pieces::page(WIDTH).child(body));
        let page = div().flex_1().min_h_0().child(page);
        let whole = column().size_full().min_w_0();
        if self.at == At::Drive {
            let head = main_head(cx).child(heading(cx.text("drive.page.sync")));
            let ground = pieces::ground(cx).child(page).children(foot);
            whole.child(head).child(ground)
        } else {
            whole.child(page).children(foot)
        }
    }
}
