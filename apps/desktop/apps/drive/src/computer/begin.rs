//! Beginning: where the folder is, what is synced, and whether its files are here at once or come when they are opened.

use super::{
    choose::{Choose, Chosen, whole},
    folder::Folder,
    on::folder_tile,
    trouble::unfit,
    view::{At, SyncFolder, WIDTH, pick},
};
use gpui::{App, Context, Entity, FontWeight, SharedString, Styled, Window, div, prelude::*, px};
use gpui_component::button::ButtonVariants;
use ows_sync::{
    first::{First, Much},
    folder::Unfit,
    known::Choice,
    remote::MINE,
};
use ows_ui::{
    Loaded, Named, Paints, Sides, Words,
    cards::{Tone, block, facts, note},
    parts::{
        Waits, Worded, card, column, failed, glyph, quiet, quiet_cut, row, small_button,
        waiting_rows,
    },
    pieces::app_tile,
    radio::{Radio, RadioGroup},
    when::size,
};
use std::path::{Path, PathBuf};

/// How high the folders to choose from are, so that all of the page is seen at once.
const HEIGHT: f32 = 236.;

/// What is chosen before there is a synced folder.
pub struct Begin {
    pub folder: PathBuf,
    pub choose: Entity<Choose>,
    /// Whether files come at once or when they are opened: what suits this computer, until the person says something.
    proposal: Choice,
    said: Option<Choice>,
    room: Option<u64>,
    unfit: Option<Unfit>,
    /// What would happen to a folder that has files in it already, for this choice of folders.
    first: Option<(Chosen, Loaded<First>)>,
    beginning: bool,
}

impl Begin {
    pub fn new(folder: &Entity<Folder>, cx: &mut Context<SyncFolder>) -> Self {
        let means = folder.read(cx).means.clone();
        let mine = Chosen::of([MINE.to_owned()], []);
        let choose = cx.new(|cx| Choose::new(means.remote, mine, HEIGHT, cx));
        cx.observe(&choose, |this: &mut SyncFolder, _, cx| {
            this.look_ahead(false, cx);
            this.propose(cx);
            cx.notify();
        })
        .detach();
        Self {
            folder: Folder::at(&means.place),
            choose,
            proposal: Choice::default(),
            said: None,
            room: means.files.room(&means.place),
            unfit: None,
            first: None,
            beginning: false,
        }
    }
    fn chosen<'a>(&self, cx: &'a App) -> &'a Chosen {
        &self.choose.read(cx).chosen
    }
    fn choice(&self) -> Choice {
        self.said.unwrap_or(self.proposal)
    }
    /// The room that what is chosen needs. What comes when it is opened needs none now.
    fn needs(&self) -> Option<u64> {
        self.room.filter(|_| self.choice() == Choice::Kept)
    }
}

impl SyncFolder {
    fn place(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        pick(&self.folder, window, cx, |this, place, _, cx| {
            let room = this.folder.read(cx).means.files.room(&place);
            if let Some(begin) = &mut this.begin {
                (begin.folder, begin.room, begin.unfit) = (Folder::at(&place), room, None);
                begin.first = None;
            }
            this.propose(cx);
        });
    }

    /// What is chosen beforehand follows from how much would come, and from what the disk has room for.
    fn propose(&mut self, cx: &mut Context<Self>) {
        let Some(begin) = &mut self.begin else {
            return;
        };
        let comes = match &begin.first {
            Some((_, Loaded::Ready(first))) => Some(first.down.bytes),
            _ => begin.choose.read(cx).whole().map(|(_, bytes)| bytes),
        };
        if let Some(bytes) = comes {
            begin.proposal = self.folder.read(cx).proposal(&begin.folder, bytes, cx);
        }
    }

    /// `merge` takes a folder that has files in it already.
    fn start(&mut self, merge: bool, cx: &mut Context<Self>) {
        let Some(begin) = &mut self.begin else {
            return;
        };
        let chosen = begin.chosen(cx).clone();
        if begin.beginning || chosen.places.is_empty() {
            return;
        }
        begin.beginning = true;
        if !merge {
            begin.unfit = None;
        }
        let (folder, choice) = (begin.folder.clone(), begin.choice());
        let this = cx.weak_entity();
        self.folder.update(cx, |synced, cx| {
            synced.found(folder, chosen, choice, merge, cx, move |unfit, cx| {
                let _ = this.update(cx, |this, cx| this.began(unfit, cx));
            });
        });
        cx.notify();
    }
    fn began(&mut self, unfit: Option<Unfit>, cx: &mut Context<Self>) {
        match unfit {
            None => {
                self.begin = None;
                cx.emit(super::Begun);
            }
            Some(unfit) => {
                if let Some(begin) = &mut self.begin {
                    (begin.beginning, begin.unfit) = (false, Some(unfit));
                }
                // The folder tells it, and can be asked again once it has done so.
                let this = cx.weak_entity();
                cx.defer(move |cx| {
                    let _ = this.update(cx, |this, cx| this.look_ahead(true, cx));
                });
            }
        }
        cx.notify();
    }

    /// Finds out what a first sync would do, where the folder has files in it and the choice is another than before.
    fn look_ahead(&mut self, again: bool, cx: &mut Context<Self>) {
        let Some(begin) = &mut self.begin else {
            return;
        };
        let chosen = begin.chosen(cx).clone();
        let is_said = begin.first.as_ref().is_some_and(|(of, _)| *of == chosen);
        if !matches!(begin.unfit, Some(Unfit::NotEmpty)) || (is_said && !again) {
            return;
        }
        begin.first = Some((chosen.clone(), Loaded::Waiting));
        let folder = begin.folder.clone();
        let first = self.folder.read(cx).first(folder.clone(), &chosen, cx);
        cx.spawn(async move |this, cx| {
            let Some(said) = first.await else { return };
            let _ = this.update(cx, |this, cx| {
                // Another folder or another choice asks for itself.
                if let Some(begin) = &mut this.begin
                    && begin.folder == folder
                    && let Some((of, first)) = &mut begin.first
                    && *of == chosen
                {
                    *first = said;
                    this.propose(cx);
                    cx.notify();
                }
            });
        })
        .detach();
        cx.notify();
    }

    /// What starting will do with the files that are there already.
    fn draw_first(
        &self,
        first: &Loaded<First>,
        choice: Choice,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let first = match first {
            Loaded::Waiting => return waiting_rows(2),
            Loaded::Failed(error) => {
                let again = cx.listener(|this, _, _, cx| this.look_ahead(true, cx));
                return div().child(failed(error, again, cx));
            }
            Loaded::Ready(first) => first,
        };
        let line = |id: &str, much: Much| {
            let given = [
                ("count", much.files.into()),
                ("size", size(much.bytes as i64).into()),
            ];
            let much = (much.files > 0).then(|| cx.text_with("drive.sync.choose.brings", &given));
            (cx.text(id), much.unwrap_or_default())
        };
        let down = match choice {
            Choice::Kept => "drive.sync.first.down",
            Choice::Fetched => "drive.sync.stand.never",
        };
        let lines = vec![
            line("drive.sync.first.alike", first.alike),
            line("drive.sync.first.differ", first.differ),
            line("drive.sync.first.up", first.up),
            line(down, first.down),
            line("drive.sync.first.outside", first.outside),
        ];
        div()
            .relative()
            .pt(px(4.))
            .child(facts(lines, cx))
            .named("first")
    }

    pub(crate) fn begin_part(&self, begin: &Begin, cx: &mut Context<Self>) -> gpui::Div {
        column()
            .gap(px(16.))
            // Drive's own head says the title there.
            .child(
                row()
                    .gap(px(12.))
                    .pb(px(4.))
                    .child(app_tile("sync", 44., cx))
                    .child(
                        column()
                            .flex_1()
                            .min_w_0()
                            .gap(px(2.))
                            .when(self.at != At::Drive, |words| {
                                words.child(
                                    div()
                                        .text_size(px(20.))
                                        .line_height(px(28.))
                                        .font_weight(FontWeight::BOLD)
                                        .says(cx.text("drive.sync.begin.title")),
                                )
                            })
                            .child(
                                div()
                                    .text_color(cx.paint().on_surface_variant)
                                    .says(cx.text("drive.sync.begin.lead")),
                            ),
                    ),
            )
            .child(self.draw_where(begin, cx))
            .child(
                block(cx.text("drive.sync.begin.what"), None, vec![], cx)
                    .child(begin.choose.clone()),
            )
            .child(self.draw_how(begin, cx))
    }

    /// The folder on this computer, and why it cannot be the one.
    fn draw_where(&self, begin: &Begin, cx: &mut Context<Self>) -> gpui::Div {
        let change = small_button("place")
            .worded(cx.text("drive.sync.begin.change"))
            .on_click(cx.listener(|this, _, window, cx| this.place(window, cx)))
            .named("place");
        let unfit = begin.unfit.as_ref().map(|why| {
            let tone = match why {
                Unfit::NotEmpty | Unfit::InCloud(_) => Tone::Look,
                _ => Tone::Bad,
            };
            note("warning", unfit(why, cx), tone, cx).named("unfit")
        });
        let first = begin.first.as_ref().filter(|_| begin.unfit.is_some());
        let first = first.map(|(_, first)| self.draw_first(first, begin.choice(), cx));
        card(cx)
            .w_full()
            .px(px(16.))
            .py(px(8.))
            .child(
                row()
                    .py(px(8.))
                    .gap(px(12.))
                    .child(folder_tile("folder-fill", cx))
                    .child(
                        column()
                            .flex_1()
                            .min_w_0()
                            .child(
                                div()
                                    .font_weight(ows_ui::MEDIUM)
                                    .says(cx.text("drive.sync.begin.where")),
                            )
                            .child(quiet_cut(short(&begin.folder), cx)),
                    )
                    .child(change),
            )
            .children(unfit)
            .children(first)
    }

    /// Whether the files are here at once or come when they are opened.
    fn draw_how(&self, begin: &Begin, cx: &mut Context<Self>) -> gpui::Div {
        let stands = self.folder.read(cx).means.files.may_stand(&begin.folder);
        // Where the system has nothing of its own that stands for a file, a small one does, whose name says so.
        let fetched = if stands {
            "drive.sync.choice.fetched.lead"
        } else {
            "drive.sync.choice.fetched.small"
        };
        let choices = [
            (
                Choice::Fetched,
                "fetched",
                "drive.sync.choice.fetched",
                fetched,
            ),
            (
                Choice::Kept,
                "kept",
                "drive.sync.choice.kept",
                "drive.sync.choice.kept.lead",
            ),
        ];
        let at = choices
            .iter()
            .position(|(choice, ..)| *choice == begin.choice());
        let radios = choices.map(|(_, name, label, lead)| {
            Radio::new(name).label(cx.text(label)).child(
                quiet(cx.text(lead), cx)
                    .relative()
                    .named(format!("choice {name}")),
            )
        });
        let radios = RadioGroup::vertical("choice")
            .selected_index(at)
            .children(radios)
            .on_click(cx.listener(move |this, at: &usize, _, cx| {
                if let Some(begin) = &mut this.begin {
                    begin.said = Some(choices[*at].0);
                }
                cx.notify();
            }));
        block(
            cx.text("drive.sync.choice"),
            Some(cx.text("drive.sync.choice.lead")),
            vec![],
            cx,
        )
        .child(radios)
    }

    /// How much comes, and the beginning. It stays at the foot while the page is scrolled.
    pub(crate) fn draw_foot(&self, begin: &Begin, cx: &mut Context<Self>) -> gpui::Div {
        let paint = cx.paint();
        let none = begin.chosen(cx).places.is_empty();
        let said = if none {
            Some((cx.text("drive.sync.begin.none"), false))
        } else {
            whole(begin.choose.read(cx), begin.needs(), cx)
        };
        let fits = !none && said.as_ref().is_none_or(|(_, fits)| *fits);
        let said = said.map(|(text, is_fine)| {
            quiet(text, cx).when(!is_fine, |text| text.text_color(paint.error))
        });
        // Where another cloud keeps the folder, only another place helps.
        let is_taken = matches!(begin.unfit, Some(Unfit::InCloud(_)));
        // A folder with files in it is taken only once the person read what will happen to them.
        let merge = matches!(begin.unfit, Some(Unfit::NotEmpty));
        let words = if merge {
            "drive.sync.begin.anyway"
        } else {
            "drive.sync.begin"
        };
        let start = small_button("begin")
            .primary()
            .icon(glyph("cloud_sync"))
            .worded(cx.text(words))
            .loading(begin.beginning)
            .waits(!fits || is_taken || begin.beginning, cx)
            .named("begin")
            .on_click(cx.listener(move |this, _, _, cx| this.start(merge, cx)));
        row()
            .flex_none()
            .w_full()
            .px(px(16.))
            .py(px(12.))
            .border_t_1()
            .border_color(paint.outline_variant)
            .bg(paint.surface)
            .child(
                row()
                    .w_full()
                    .max_w(px(WIDTH - 32.))
                    .gap(px(16.))
                    .child(div().flex_1().min_w_0().children(said))
                    .child(start),
            )
    }
}

/// A path as people read it: their own folder is `~`.
pub fn short(path: &Path) -> SharedString {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let inside = home.and_then(|home| path.strip_prefix(home).ok().map(Path::to_owned));
    match inside {
        Some(inside) => format!("~/{}", inside.display()).into(),
        None => path.display().to_string().into(),
    }
}
