//! The files as papers: one to go on with, up to five on a shelf, or a wall of them with the last one large.

use super::{
    Busy, Recent, Shown, drawing, drawn,
    page::{heading, prose, says_when, slide, table, tool, turning},
    paper::{Colors, Paper, lines_of},
    say, when,
};
use crate::{file::File, file::stem};
use gpui::{
    AnyElement, App, ClickEvent, Context, Div, IntoElement, ObjectFit, Render, Role, SharedString,
    Stateful, Window, div, linear_color_stop, linear_gradient, prelude::*,
};
use ows_ui::{
    Loaded, Look, Named, Paints, Words, Workspace,
    desk::{
        Act, Frame, Size, Tints, act, body, does, note, problem, text, title as titled, u, waits,
    },
    kind,
    parts::{column, row},
    people::person,
    picture::picture,
    who::{self, Card},
};

/// How a page stands: whether its text is large enough to be read, and what can be done with it there.
#[derive(Clone, Copy, Default)]
pub struct How {
    /// Its text can be read, and so many columns of a table fit.
    pub read: Option<usize>,
    /// On the wall: it can be renamed, and says all the time when it was touched.
    pub wall: bool,
    /// The large one of the wall.
    pub first: bool,
    /// Its name and what can be done stand beside it.
    pub bare: bool,
}

/// The line for a new name lies on the paper, whatever the theme is.
pub fn field(frame: &Frame, cx: &App) -> Tints {
    let mut tints = frame.tints(cx);
    let colors = Colors::of(Paper::Doc, &tints, cx.global::<Look>().dark);
    (tints.tile, tints.on, tints.soft) = (colors.paper, colors.ink, colors.soft);
    (tints.fill, tints.press) = (colors.paper, colors.paper);
    tints.line = colors.ink.opacity(0.1);
    tints
}

/// An upload is called without what its name ends in: its icon says that.
fn label(file: &File) -> SharedString {
    let name = match file.kind.as_str() {
        "upload" => stem(&file.name),
        _ => &file.name,
    };
    name.to_owned().into()
}

impl Render for Recent {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (frame, tints) = (self.frame, self.frame.tints(cx));
        let widget = body(&frame, &tints, false);
        let shown = match std::mem::replace(&mut self.shown, Loaded::Waiting) {
            Loaded::Ready(shown) => shown,
            Loaded::Waiting => return widget.child(waits(cx)),
            Loaded::Failed(error) => {
                self.shown = Loaded::Failed(error);
                let again = cx.listener(|this, _, _, cx| {
                    this.shown = Loaded::Waiting;
                    this.read(cx);
                    cx.notify();
                });
                return widget.child(problem(&frame, again, cx));
            }
        };
        let content = match frame.size {
            Size::Small => self.one(&shown, &tints, window, cx),
            Size::Large => self.wall(&shown, &tints, window, cx),
            _ => self.shelf(&shown, &tints, window, cx),
        };
        self.shown = Loaded::Ready(shown);
        widget.child(content)
    }
}

impl Recent {
    /// One file to go on with, its page standing at the end of the card.
    fn one(
        &self,
        shown: &Shown,
        tints: &Tints,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let whole = column().relative().size_full();
        let Some(file) = shown.files.first() else {
            return whole;
        };
        let frame = &self.frame;
        let compact = frame.compact;
        let me = &Workspace::of(cx).me.user.id;
        let by = shown.changed.as_ref();
        let mine = by.map_or(file.owner.me, |by| by.id == *me);
        let at = say(by.map_or(file.modified(), |by| by.at), cx);
        let other = by.filter(|_| !mine);
        let said = match other {
            Some(by) => {
                let given = [("name", (&by.name).into()), ("when", at.into())];
                cx.text_with("drive.desk.changedBy", &given)
            }
            None if mine => cx.text_with("drive.desk.changedByMe", &[("when", at.into())]),
            None => cx.text_with("drive.desk.changed", &[("when", at.into())]),
        };
        let face = other.filter(|_| !compact).map(|by| {
            let face = person(&by.id, by.name.clone(), None, drawn(20., window), cx);
            let face = face.on_card(drawn(1., window)).plain();
            if frame.sample {
                return face.into_any_element();
            }
            let card = Card::person(&by.id, &by.name);
            who::known("changed-by", card, face).into_any_element()
        });
        let name = label(file);
        let view = cx.entity();
        let opens = || {
            let (view, file) = (view.clone(), file.clone());
            move |_: &ClickEvent, window: &mut Window, cx: &mut App| {
                view.update(cx, |this, cx| this.open(&file, window, cx));
            }
        };
        let words = column()
            .min_w_0()
            .when(!compact, |words| words.w_1_2().flex_1().min_h_0())
            .when(compact, |words| words.flex_none())
            .child(
                titled(name.clone(), 2, frame)
                    .id("continue-name")
                    .role(Role::Link)
                    .aria_label(name)
                    .flex_none()
                    .cursor_pointer()
                    .hover(|name| name.underline())
                    .when(!frame.sample, |name| name.tab_index(0))
                    .focus_visible(|name| name.underline())
                    .on_click(opens())
                    .named("continue-name"),
            )
            .child(
                row()
                    .flex_none()
                    .min_w_0()
                    .mt(u(5.))
                    .gap(u(6.))
                    .children(face)
                    .child(text(said, 1, tints)),
            )
            .when(!compact, |words| {
                let go = cx.text("drive.desk.continue");
                let go = act("continue", go, Act::Tonal, frame, tints);
                words.child(does(frame).child(go.on_click(opens())))
            });
        let how = How {
            read: (!compact).then_some(2),
            bare: true,
            ..How::default()
        };
        let page = self.page(file, how, tints, window, cx);
        let side = div()
            .absolute()
            .right_0()
            .bottom(u(if compact { -13. } else { -18. }));
        let side = if compact {
            side.w(gpui::relative(0.66)).h(u(76.))
        } else {
            side.w(gpui::relative(0.44)).top_0()
        };
        let whole = whole.child(words).child(side.child(page));
        // On a small screen the whole card opens the file.
        whole.when(compact, |whole| {
            let card = div()
                .id("continue-card")
                .absolute()
                .left(u(-14.))
                .right(u(-14.))
                .top(u(-13.))
                .bottom(u(-13.))
                .cursor_pointer()
                .on_click(opens());
            whole.child(card.named("continue-card"))
        })
    }

    /// Up to five side by side, on the lower edge of the card.
    fn shelf(
        &self,
        shown: &Shown,
        tints: &Tints,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let compact = self.frame.compact;
        let files: Vec<&File> = (shown.files.iter())
            .take(if compact { 3 } else { 5 })
            .collect();
        let columns = match files.len() {
            _ if compact => 3,
            4 => 4,
            5 => 5,
            _ => 3,
        };
        let pages: Vec<_> = (files.into_iter())
            .map(|file| self.page(file, How::default(), tints, window, cx))
            .collect();
        div()
            .flex_1()
            .min_h_0()
            .grid()
            .grid_cols(columns)
            .grid_rows(1)
            .gap(u(if compact { 10. } else { 16. }))
            .mb(u(if compact { -13. } else { -18. }))
            .children(pages)
    }

    /// A wall, the last one large, and what can be made anew at its end.
    fn wall(
        &self,
        shown: &Shown,
        tints: &Tints,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let compact = self.frame.compact;
        let most = match (shown.kinds.is_empty(), compact) {
            (false, true) => 3,
            (false, false) => 6,
            (true, true) => 4,
            (true, false) => 7,
        };
        let mut cells: Vec<AnyElement> = vec![];
        for (at, file) in shown.files.iter().take(most).enumerate() {
            let first = at == 0 && !compact;
            let how = How {
                read: first.then_some(3),
                wall: true,
                first,
                bare: false,
            };
            cells.push(self.page(file, how, tints, window, cx));
        }
        if !shown.kinds.is_empty() {
            cells.push(
                self.kinds(&shown.kinds, tints, window, cx)
                    .into_any_element(),
            );
        }
        let gap = if compact { 10. } else { 14. };
        if compact {
            return div()
                .flex_1()
                .min_h_0()
                .grid()
                .grid_cols(2)
                .grid_rows(2)
                .gap(u(gap))
                .children(cells);
        }
        // The large one is as wide as one and a half of the others, which stand in three columns beside it.
        let side = (self.frame.room().0 - 3. * gap) / 4.55;
        let mut cells = cells.into_iter();
        let first = cells.next();
        let part = || div().flex_1().min_w_0().min_h_0();
        row()
            .items_stretch()
            .flex_1()
            .min_h_0()
            .gap(u(gap))
            .children(first.map(|first| {
                let first = div().flex_none().w(u(side * 1.55)).child(first);
                first.h_full()
            }))
            .child(
                part()
                    .grid()
                    .grid_cols(3)
                    .grid_rows(2)
                    .gap(u(gap))
                    .children(cells),
            )
    }

    /// The kinds of files that can be made.
    fn kinds(
        &self,
        kinds: &[&'static str],
        tints: &Tints,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let (fill, sample, busy) = (tints.fill, self.frame.sample, self.busy.is_some());
        let made = kinds.iter().map(|kind| {
            let kind = *kind;
            let name = cx.text(&format!("drive.kind.{kind}"));
            let read = cx.text_with("drive.desk.makeOne", &[("kind", name.as_ref().into())]);
            let sign = if self.busy == Some(Busy::Make(kind)) {
                turning().into_any_element()
            } else {
                kind::mark(kind, drawn(20., window), cx)
            };
            row()
                .id(kind)
                .role(Role::Button)
                .aria_label(read)
                .flex_shrink(1.)
                .h(u(48.))
                .min_h(u(44.))
                .gap(u(10.))
                .px(u(14.))
                .rounded(u(8.))
                .when(!busy, |place| {
                    place
                        .cursor_pointer()
                        .hover(move |place| place.bg(fill))
                        .focus_visible(move |place| place.bg(fill))
                })
                .when(!sample, |place| place.tab_index(0))
                .child(sign)
                // On a narrow desk it goes on over the edge of its place, as on the page, and is not cut off.
                .child(div().flex_none().whitespace_nowrap().child(name))
                .on_click(cx.listener(move |this, _, window, cx| this.make(kind, window, cx)))
                .named(format!("make {kind}"))
        });
        let made: Vec<_> = made.collect();
        column()
            .id("make")
            .role(Role::Group)
            .aria_label(cx.text("drive.desk.make"))
            .min_w_0()
            .min_h_0()
            .justify_center()
            .p(u(6.))
            .child(note(cx.text("drive.new"), 1, tints).flex_none().px(u(14.)))
            .children(made)
    }

    /// A file as a sheet of paper.
    fn page(
        &self,
        file: &File,
        how: How,
        tints: &Tints,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let compact = self.frame.compact;
        let colors = Colors::of(Paper::of(file), tints, cx.global::<Look>().dark);
        let name = label(file);
        let naming = self.naming.as_ref().filter(|naming| naming.id == file.id);
        let naming = naming
            .filter(|_| how.wall)
            .map(|naming| naming.write.clone());
        let group = SharedString::from(format!("page {}", file.id));
        let ring = cx.paint().focus_ring;
        let read = cx.text_with("drive.desk.open", &[("name", name.as_ref().into())]);
        let live = naming.is_none() && !how.bare;
        let opens = file.clone();
        let heading = (!how.bare).then(|| heading(name, naming, how, compact));
        let art = self.art(file, colors, how, tints, window, cx);
        column()
            .id(group.clone())
            .group(group.clone())
            .relative()
            .size_full()
            .min_w_0()
            .min_h_0()
            .overflow_hidden()
            .rounded_t(u(8.))
            .when(how.wall, |page| page.rounded_b(u(8.)))
            .border_1()
            // Elsewhere it goes on under the edge of the card.
            .when(!how.wall, |page| page.border_b_0())
            .border_color(colors.grid)
            .bg(colors.ground)
            .text_color(colors.ink)
            .when(live, |page| {
                page.role(Role::Link)
                    .aria_label(read)
                    .cursor_pointer()
                    .when(!self.frame.sample, |page| page.tab_index(0))
                    .focus_visible(move |page| page.border_color(ring))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.open(&opens, window, cx);
                    }))
            })
            .children(heading)
            .child(art)
            .when(how.wall, |page| {
                // What reaches the round corners is cut off straight, and covered by the card around them.
                let around = div().absolute().left(u(-5.)).right(u(-5.)).top(u(-5.));
                let around = around.bottom(u(-5.)).rounded(u(12.));
                page.child(around.border(u(4.)).border_color(tints.tile))
            })
            .when(!how.bare, |page| {
                page.child(self.foot(file, colors, how, &group, cx))
            })
            .named(group.to_string())
            .into_any_element()
    }

    /// When, and what can be done: on a strip of the page itself, over the drawing.
    fn foot(
        &self,
        file: &File,
        colors: Colors,
        how: How,
        group: &SharedString,
        cx: &mut Context<Self>,
    ) -> Div {
        let name = label(file);
        let given = [("name", name.as_ref().into())];
        let strip = linear_gradient(
            180.,
            linear_color_stop(colors.paper.opacity(0.), 0.),
            linear_color_stop(colors.paper.opacity(0.94), 0.42),
        );
        let at = say(when(file), cx);
        let id = &file.id;
        let may = how.wall && file.capabilities.can_edit && file.source.is_none();
        let pencil = may.then(|| {
            let read = cx.text_with("drive.desk.renameFile", &given);
            let says = cx.text("drive.rename");
            let file = file.clone();
            tool(
                format!("rename {id}"),
                "edit",
                says,
                read,
                colors,
                group,
                cx,
            )
            .on_click(cx.listener(move |this, _, window, cx| {
                cx.stop_propagation();
                this.rename(&file, window, cx);
            }))
            .opacity(0.)
        });
        let keys = !self.frame.sample;
        let pencil = pencil.map(|tool| tool.when(keys, |tool| tool.tab_index(0)));
        let on = file.is_starred();
        let (icon, read, says) = if on {
            let says = "drive.removeFromStarred";
            ("star-fill", "drive.desk.unstar", says)
        } else {
            ("star", "drive.desk.star", "drive.addToStarred")
        };
        let read = cx.text_with(read, &given);
        let says = cx.text(says);
        let starred = file.clone();
        let star = tool(format!("star {id}"), icon, says, read, colors, group, cx)
            .on_click(cx.listener(move |this, _, window, cx| {
                cx.stop_propagation();
                this.star(&starred, window, cx);
            }))
            .when(keys, |star| star.tab_index(0))
            .aria_toggled(on.into())
            .when(on, |star| star.text_color(colors.star))
            .when(!on, |star| star.opacity(0.));
        let side = match (self.frame.compact, how.first) {
            (true, _) => 12.,
            (false, true) => 18.,
            (false, false) => 14.,
        };
        row()
            .absolute()
            .left_0()
            .right_0()
            .bottom_0()
            .h(u(44.))
            .pl(u(side))
            .pr(u(4.))
            .when(how.wall, |foot| foot.rounded_b(u(7.)).bg(strip))
            .when(!how.wall, |foot| {
                foot.group_hover(group.clone(), |foot| foot.bg(strip))
            })
            .child(says_when(at, colors).flex_1().when(!how.wall, |said| {
                said.opacity(0.)
                    .group_hover(group.clone(), |said| said.opacity(1.))
            }))
            .children(pencil)
            .child(star)
    }

    /// What is on the page: the picture the workspace keeps of it, its own words where they are large enough to read,
    /// or a drawing of them. The name beside it says to a reader what it is.
    fn art(
        &self,
        file: &File,
        colors: Colors,
        how: How,
        tints: &Tints,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let paper = Paper::of(file);
        // Words and a picture keep off the edge where no name stands over them. A table and a drawing begin at it.
        let above = if how.bare && paper != Paper::Sheet {
            15.
        } else {
            0.
        };
        let whole = column().flex_1().min_h_0().relative().overflow_hidden();
        let own = (file.preview.as_deref())
            .filter(|words| words.starts_with("data:image/") && !file.is_protected());
        let kept = file.cover().or_else(|| own.map(str::to_owned));
        if let Some(cover) = kept.and_then(|path| picture(&path, window, cx)) {
            let cover = cover
                .absolute()
                .top(u(above))
                .left_0()
                .w_full()
                .min_h_full();
            return whole.child(cover.object_fit(ObjectFit::Cover));
        }
        let read = how.read.filter(|_| paper.reads(file));
        match (paper, read) {
            (Paper::Other, _) => whole
                .items_center()
                .justify_center()
                .pb(u(24.))
                .child(file.mark(drawn(52., window), cx)),
            (Paper::Slide, Some(_)) => {
                let lines = lines_of(file);
                whole.pt(u(above)).child(slide(&lines, colors, how)).child(
                    div()
                        .flex_1()
                        .min_h_0()
                        .mt(u(6.))
                        .child(drawing::drawing(file, paper, colors, tints)),
                )
            }
            (Paper::Sheet, Some(most)) => whole.child(table(file, most, colors, how)),
            (_, Some(_)) => whole.pt(u(above)).child(prose(file, colors, how)),
            (_, None) => whole.child(drawing::drawing(file, paper, colors, tints)),
        }
    }
}
