//! Beginning: where the folder is, and what is kept in it.

use crate::{
    choose::{Choose, Chosen, whole},
    folder::Folder,
    on::folder_tile,
    trouble::unfit,
    view::{SyncFolder, pick},
};
use gpui::{App, Context, Entity, FontWeight, SharedString, Styled, Window, div, prelude::*, px};
use gpui_component::{
    Disableable,
    button::{Button, ButtonVariants},
};
use ows_sync::{
    first::{First, Much},
    folder::Unfit,
    remote::MINE,
};
use ows_ui::{
    Loaded, Named, Paints, Words,
    cards::{Tone, block, facts, line, note},
    parts::{Worded, column, failed, glyph, quiet, row, small_button, waiting_rows},
    pieces::app_tile,
    when::size,
};
use std::path::{Path, PathBuf};

/// What is chosen before there is a synced folder.
pub struct Begin {
    pub folder: PathBuf,
    pub choose: Entity<Choose>,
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
        let choose = cx.new(|cx| Choose::new(means.remote, mine, cx));
        cx.observe(&choose, |this: &mut SyncFolder, _, cx| {
            this.look_ahead(false, cx);
            cx.notify();
        })
        .detach();
        Self {
            folder: Folder::at(&means.place),
            choose,
            room: means.files.room(&means.place),
            unfit: None,
            first: None,
            beginning: false,
        }
    }
    fn chosen<'a>(&self, cx: &'a App) -> &'a Chosen {
        &self.choose.read(cx).chosen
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
        });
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
        let folder = begin.folder.clone();
        let this = cx.weak_entity();
        self.folder.update(cx, |synced, cx| {
            synced.found(folder, chosen, merge, cx, move |unfit, cx| {
                let _ = this.update(cx, |this, cx| this.began(unfit, cx));
            });
        });
        cx.notify();
    }
    fn began(&mut self, unfit: Option<Unfit>, cx: &mut Context<Self>) {
        match unfit {
            None => {
                self.begin = None;
                cx.emit(crate::Begun);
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
                    cx.notify();
                }
            });
        })
        .detach();
        cx.notify();
    }

    /// What starting will do with the files that are there already.
    fn draw_first(&self, first: &Loaded<First>, cx: &mut Context<Self>) -> gpui::Div {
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
            let much = (much.files > 0).then(|| cx.text_with("sync.choose.brings", &given));
            (cx.text(id), much.unwrap_or_default())
        };
        let lines = vec![
            line("sync.first.alike", first.alike),
            line("sync.first.differ", first.differ),
            line("sync.first.up", first.up),
            line("sync.first.down", first.down),
            line("sync.first.outside", first.outside),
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
                            .child(
                                div()
                                    .text_size(px(20.))
                                    .line_height(px(28.))
                                    .font_weight(FontWeight::BOLD)
                                    .child(cx.text("sync.begin.title")),
                            )
                            .child(
                                div()
                                    .text_color(cx.paint().on_surface_variant)
                                    .child(cx.text("sync.begin.lead")),
                            ),
                    ),
            )
            .child(self.draw_where(begin, cx))
            .child(self.draw_what(begin, cx))
    }

    /// The folder on this computer, and why it cannot be the one.
    fn draw_where(&self, begin: &Begin, cx: &mut Context<Self>) -> gpui::Div {
        let name = begin.folder.file_name().map(|name| name.to_string_lossy());
        let change = small_button("place")
            .worded(cx.text("sync.begin.change"))
            .on_click(cx.listener(|this, _, window, cx| this.place(window, cx)))
            .named("place")
            .into_any_element();
        let unfit = begin.unfit.as_ref().map(|why| {
            let tone = match why {
                Unfit::NotEmpty | Unfit::InCloud(_) => Tone::Look,
                _ => Tone::Bad,
            };
            note("warning", unfit(why, cx), tone, cx).named("unfit")
        });
        let first = begin.first.as_ref().filter(|_| begin.unfit.is_some());
        let first = first.map(|(_, first)| self.draw_first(first, cx));
        let asks = matches!(begin.unfit, Some(Unfit::NotEmpty));
        let anyway = asks.then(|| {
            let whole = whole(begin.choose.read(cx), begin.room, cx);
            let fits = whole.is_none_or(|(_, fits)| fits);
            let off = begin.chosen(cx).places.is_empty() || !fits;
            row().child(self.draw_start(begin, true, off, cx))
        });
        block(cx.text("sync.begin.where"), None, vec![], cx)
            .child(line(
                Some(folder_tile("folder-fill", cx).into_any_element()),
                name.unwrap_or_default().into_owned(),
                [short(&begin.folder)],
                vec![change],
                cx,
            ))
            .children(unfit)
            .children(first)
            .children(anyway)
    }

    /// What of Drive is kept in it, how much that is, and the beginning.
    fn draw_what(&self, begin: &Begin, cx: &mut Context<Self>) -> gpui::Div {
        let paint = cx.paint();
        let none = begin.chosen(cx).places.is_empty();
        let foot = if none {
            Some((cx.text("sync.begin.none"), false))
        } else {
            whole(begin.choose.read(cx), begin.room, cx)
        };
        let fits = none || foot.as_ref().is_none_or(|(_, fits)| *fits);
        // A folder with files in it is agreed to where it says what will happen to them.
        let asks = matches!(begin.unfit, Some(Unfit::NotEmpty));
        let button = (!asks).then(|| self.draw_start(begin, false, none || !fits, cx));
        block(cx.text("sync.begin.what"), None, vec![], cx)
            .child(begin.choose.clone())
            .child(
                row()
                    .gap(px(16.))
                    .pt(px(12.))
                    .border_t_1()
                    .border_color(paint.divider_soft)
                    .child(div().flex_1().min_w_0().children(foot.map(|(text, fits)| {
                        quiet(text, cx).when(!fits, |text| text.text_color(paint.error))
                    })))
                    .children(button),
            )
    }

    fn draw_start(&self, begin: &Begin, merge: bool, off: bool, cx: &mut Context<Self>) -> Button {
        let words = if merge {
            "sync.begin.anyway"
        } else {
            "sync.begin"
        };
        small_button("begin")
            .primary()
            .icon(glyph("cloud_sync"))
            .worded(cx.text(words))
            .loading(begin.beginning)
            .disabled(off || begin.beginning)
            .named("begin")
            .on_click(cx.listener(move |this, _, _, cx| this.start(merge, cx)))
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
