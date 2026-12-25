//! What an editor has in the bar of its window: the menus, whether the file is saved, who else is there, and what is
//! done with it.

use super::{
    At, Editor, muted,
    pieces::{
        Face, own, popup, quiet_button, small_caret, square_button, tile, upright, wide, words,
    },
    tools::tipped,
};
use crate::outline::{breathing, pill};
use gpui::{
    AnyElement, App, Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    SharedString, StatefulInteractiveElement, Styled, div, prelude::FluentBuilder, px,
};
use gpui_component::{
    Disableable,
    button::{ButtonCustomVariant, ButtonVariants},
    tooltip::Tooltip,
};
use ows_ui::{
    MEDIUM, Named, Paints, Words, kind,
    look::over,
    parts::{base_button, row},
    people::person,
};
use ows_web::frame::{Command, Head, Named as Person, Saving, Tool};

/// The id of the one menu that holds all others.
pub(super) const ALL: &str = "all";
/// How high the line of the menus is.
const MENUS: f32 = 22.;
/// The room between the parts at the end of the head.
const GAP: f32 = 6.;
/// The button with the face of whoever else is in the file. The face is 32 wide.
const FACES: f32 = 40.;
/// Less than this for the menus and what stands beside them is little room.
const NARROW: f32 = 560.;

/// How the page arranges what stands over an editor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Shape {
    /// The menus in a line of their own, under the name.
    Lines,
    /// One line, with one button for all menus at its end. The editor has its tools in the page.
    Row,
    /// One line, whose first button is the file's mark and opens all menus.
    Board,
}
impl Shape {
    pub fn of(kind: &str) -> Self {
        match kind {
            "base" => Self::Row,
            "board" => Self::Board,
            _ => Self::Lines,
        }
    }
}

/// What an editor has in the bar over it.
#[derive(Default)]
pub(crate) struct Bar {
    /// In the place of the file's mark, where all menus open from it.
    pub lead: Option<AnyElement>,
    /// Beside the name: the star, whether it is saved, and what is said of it.
    pub beside: Option<AnyElement>,
    pub menus: Option<AnyElement>,
    /// At the other end: who is there, and what is done with the file.
    pub acts: Option<AnyElement>,
}

/// What has room in the width there is.
#[derive(Default)]
pub(super) struct Room {
    /// How many of the menus.
    pub menus: usize,
    /// How many controls of the toolbar.
    pub tools: usize,
    /// The other controls, in their groups.
    pub rest: Vec<Vec<Tool>>,
}
impl Room {
    pub fn has_tools(&self) -> bool {
        self.tools > 0 || !self.rest.is_empty()
    }
}

/// How many of these widths have room, where the last place is needed for the button to the others.
pub(super) fn fit(widths: impl Iterator<Item = f32>, room: f32, more: f32) -> usize {
    let widths: Vec<_> = widths.collect();
    if widths.iter().sum::<f32>() <= room {
        return widths.len();
    }
    let mut taken = more;
    widths
        .iter()
        .take_while(|&&width| {
            taken += width;
            taken <= room
        })
        .count()
}

/// How much of the head is at its end, beside the menus.
fn acts_width(head: &Head, wide_enough: bool, cx: &App) -> f32 {
    let room = |has: bool, wide: f32| if has { wide + GAP } else { 0. };
    let actions = head.actions.iter();
    let actions = actions.map(|tool| Editor::action_width(tool, cx) + GAP);
    let label = cx.text("files.editor.share");
    let share = match wide_enough {
        true => wide(&label, 13., MEDIUM, cx).ceil() + 72.,
        false => 64.,
    };
    let faces = room(!head.people.is_empty(), FACES);
    let rounds = room(head.has.history, 32.) + room(head.has.comments, 32.);
    faces + rounds + actions.sum::<f32>() + share + 12.
}
/// Whether the menus stand in a line of their own under the name. One button for all of them stands beside it.
fn lines(head: &Head) -> bool {
    head.menus.first().is_some_and(|menu| menu.id != ALL)
}
/// A menu's button is as wide as its word, with the room in it.
fn menu_width(label: &str, cx: &App) -> f32 {
    wide(label, 13., FontWeight::NORMAL, cx) + 12.
}
pub(super) fn menus_with_room(head: &Head, width: f32, cx: &App) -> usize {
    let menus = head.menus.iter();
    let widths = menus.map(|menu| menu_width(&menu.label, cx) + 2.);
    fit(widths, width - acts_width(head, width >= NARROW, cx), 24.)
}

impl Editor {
    /// How what stands over the file is arranged. None where the page draws it, or there is no more than its name.
    pub(crate) fn shape(&self, cx: &App) -> Option<Shape> {
        let frame = self.frame(cx);
        let head = frame.head.as_ref();
        let head = head.filter(|head| frame.is_whole() || !head.menus.is_empty());
        let has_lines = match head {
            Some(head) => lines(head),
            None if self.is_expected(cx) => true,
            None => return None,
        };
        Some(match self.shape {
            Shape::Lines if self.hidden || !has_lines => Shape::Row,
            shape => shape,
        })
    }

    /// What stands in the bar, where there are `wide` for the menus and the acts. Nothing until the page says what its
    /// frame holds.
    pub(crate) fn bar(&mut self, wide: f32, cx: &mut Context<Self>) -> Bar {
        // The bar is drawn before anything else of the frame.
        self.lists.borrow_mut().clear();
        self.wide = wide;
        let shape = self.shape(cx);
        let head = self.frame(cx).head.clone();
        let Some(head) = head.filter(|head| !head.menus.is_empty()) else {
            let bars = row().flex_none().h(px(MENUS)).gap(px(18.)).px(px(6.));
            let menus = (shape == Some(Shape::Lines)).then(|| {
                let menus = [26., 30., 34., 40., 46., 34.].map(|width| pill(width, 10., cx));
                breathing("menus-come", bars.children(menus))
            });
            return Bar {
                menus,
                ..Bar::default()
            };
        };
        let (head, room, ready) = (&head, self.room(cx), self.is_ready(cx));
        let all = head.menus.iter().find(|menu| menu.id == ALL).cloned();
        // An editor with tools of its own in the page has one button for all menus.
        let all = all.map(|menu| {
            let at = At::Menu(menu.id.clone());
            let face = Face {
                open: self.is_open(&at),
                ..Face::default()
            };
            let button = if shape == Some(Shape::Board) {
                let (icon, color) = kind::look(&head.file.kind, cx);
                let mark = row()
                    .gap(px(2.))
                    .child(tile(icon, color, 24., cx))
                    .child(small_caret(16.));
                quiet_button("all", face, cx)
                    .w(px(52.))
                    .h(px(36.))
                    .rounded(px(6.))
                    .pl(px(6.))
                    .pr(px(4.))
                    .child(mark)
            } else {
                let icon = own("Ellipsis", 20., self.frame(cx), cx);
                square_button("all", 32., icon, face, cx).rounded(px(6.))
            };
            let button = tipped(button, menu.label.clone(), None, face.open);
            let button = button.named(format!("menu {ALL}"));
            muted(row(), !ready)
                .occlude()
                .child(self.opener(at, button, false, cx))
        });
        let has_menus = shape == Some(Shape::Lines);
        let menus: Vec<_> = head
            .menus
            .iter()
            .take(if has_menus { room.menus } else { 0 })
            .map(|menu| self.menu_button(&menu.id, menu.label.clone(), cx))
            .collect();
        let others = (has_menus && room.menus < head.menus.len()).then(|| {
            let icon = own("Ellipsis", 18., self.frame(cx), cx);
            let open = self.is_open(&At::Menus);
            let face = Face {
                open,
                ..Face::default()
            };
            let button = square_button("menus", MENUS, icon, face, cx);
            let button = tipped(button, cx.text("files.editor.menus"), None, open);
            self.opener(At::Menus, button.named("menus"), false, cx)
        });
        let menus = has_menus.then(|| {
            muted(row(), !ready)
                .flex_none()
                .occlude()
                .gap(px(2.))
                .children(menus)
                .children(others)
                .into_any_element()
        });
        let (lead, more) = match shape {
            Some(Shape::Board) => (all, None),
            _ => (None, all),
        };
        let beside = muted(row(), !ready)
            .flex_none()
            .occlude()
            .gap(px(4.))
            .children(self.beside(head, shape, cx));
        let is_board = shape == Some(Shape::Board);
        let has_room = wide >= NARROW;
        let actions: Vec<_> = head
            .actions
            .iter()
            .filter_map(|tool| self.action(tool, cx))
            .collect();
        let end = muted(row(), !ready)
            .flex_none()
            .gap(px(GAP))
            .children(self.faces(head, cx))
            .when(!is_board, |end| end.children(self.rounds(head, cx)))
            .children(actions)
            .child(self.share(is_board, has_room, cx))
            .children(more)
            .relative()
            .named(if ready { "acts" } else { "acts-waiting" });
        Bar {
            lead: lead.map(IntoElement::into_any_element),
            beside: Some(beside.into_any_element()),
            menus,
            acts: Some(end.into_any_element()),
        }
    }
    /// Whether a row of tools stands under the bar.
    pub(crate) fn has_tools(&self, cx: &App) -> bool {
        self.room(cx).has_tools()
    }

    fn menu_button(&self, id: &str, label: SharedString, cx: &mut Context<Self>) -> gpui::Div {
        let at = At::Menu(id.to_owned());
        let face = Face {
            open: self.is_open(&at),
            ..Face::default()
        };
        // As wide as the letters are: a text by itself takes whole pixels, and the menus drift apart.
        let width = menu_width(&label, cx);
        let text = words(label.clone()).font_weight(FontWeight::NORMAL);
        let button = quiet_button(SharedString::from(id.to_owned()), face, cx)
            .h(px(MENUS))
            .w(px(width))
            .accessibility_label(label)
            .child(text)
            .named(format!("menu {id}"));
        self.opener(at, button, false, cx)
    }

    /// What stands beside the name. A board has less there: its star is an entry of its menus.
    fn beside(&self, head: &Head, shape: Option<Shape>, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let paint = cx.paint();
        let is_board = shape == Some(Shape::Board);
        let mut parts = vec![];
        if !is_board {
            parts.push(self.star(head, cx).into_any_element());
            let off = head.off.moves.as_ref();
            let label = cx.text("files.editor.move");
            let moves = self.act(
                "move",
                "FolderInput",
                label,
                (26., 18.),
                off,
                Command::Move,
                cx,
            );
            parts.push(moves);
        }
        let badges = head.badges.iter().enumerate().map(|(at, badge)| {
            let hint = badge.hint.clone();
            let icon = match badge.id.as_str() {
                "viewOnly" => own("Eye", 18., self.frame(cx), cx),
                "commentOnly" => own("MessageSquareText", 18., self.frame(cx), cx),
                _ => None,
            };
            row()
                .id(("badge", at))
                .h(px(26.))
                .ml(px(if is_board { 0. } else { 2. }))
                .pl(px(8.))
                .pr(px(10.))
                .gap(px(6.))
                .rounded(px(6.))
                .bg(paint.surface_container)
                .text_color(paint.on_surface_variant)
                .children(icon)
                .child(words(badge.text.clone()).font_weight(MEDIUM))
                .when(!hint.is_empty(), |badge| {
                    badge.tooltip(move |window, cx| Tooltip::new(hint.clone()).build(window, cx))
                })
                .into_any_element()
        });
        let badges: Vec<_> = badges.collect();
        let saved = self.saved(head, is_board, cx);
        if is_board {
            parts.extend(badges);
            parts.extend(saved);
        } else {
            parts.extend(saved);
            parts.extend(badges);
        }
        parts
    }

    /// One of the page's own buttons: an icon of its size in a place of its size.
    #[allow(clippy::too_many_arguments)]
    fn act(
        &self,
        id: &'static str,
        icon: &str,
        label: SharedString,
        (place, size): (f32, f32),
        off: Option<&SharedString>,
        command: Command,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let icon = own(icon, size, self.frame(cx), cx);
        let face = Face {
            off: off.is_some(),
            ..Face::default()
        };
        let hint = match off {
            Some(why) => format!("{label}: {why}").into(),
            None => label.clone(),
        };
        let button = square_button(id, place, icon, face, cx)
            .when(place > 26., |button| button.rounded(px(6.)))
            .disabled(off.is_some());
        tipped(button, hint, None, false)
            .accessibility_label(label)
            .on_click(cx.listener(move |this, _, window, cx| {
                this.tell(command.clone(), window, cx);
            }))
            .named(id)
            .into_any_element()
    }
    /// The history and the comments, where the editor has them.
    fn rounds(&self, head: &Head, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut rounds = vec![];
        let size = (32., 20.);
        if head.has.history {
            let (label, off) = (cx.text("files.editor.history"), head.off.history.as_ref());
            rounds.push(self.act("history", "History", label, size, off, Command::History, cx));
        }
        if head.has.comments {
            let label = cx.text("files.editor.comments");
            let icon = "MessageSquareText";
            rounds.push(self.act("comments", icon, label, size, None, Command::Comments, cx));
        }
        rounds
    }

    fn star(&self, head: &Head, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let (icon, text) = star_of(head);
        let icon = own(icon, 18., self.frame(cx), cx);
        let button = square_button("star", 26., icon, Face::default(), cx);
        let button = button.when(head.file.starred, |button| {
            button.text_color(cx.paint().primary)
        });
        tipped(button, cx.text(text), None, false)
            .on_click(cx.listener(|this, _, window, cx| this.tell(Command::Star, window, cx)))
            .named("star")
    }

    /// Whether what was written is safe. Words only while it is not, and none on a board.
    fn saved(&self, head: &Head, is_board: bool, cx: &mut Context<Self>) -> Option<AnyElement> {
        let paint = cx.paint();
        let save = head.save.as_ref()?;
        let text = save.text.clone();
        let says = (!is_board && save.state != Saving::Saved)
            .then(|| words(text.clone()).font_weight(FontWeight::NORMAL));
        if save.state == Saving::Error {
            let icon = own("CircleAlert", 16., self.frame(cx), cx);
            let button = quiet_button("save", Face::default(), cx)
                .h(px(26.))
                .px(px(5.))
                .text_color(paint.error)
                .child(row().gap(px(4.)).children(icon).children(says));
            let button = tipped(button, cx.text("files.editor.saveAgain"), None, false)
                .accessibility_label(text)
                .on_click(cx.listener(|this, _, window, cx| this.tell(Command::Save, window, cx)));
            return Some(button.named("save").into_any_element());
        }
        let icon = match save.state {
            Saving::Saved => "CloudCheck",
            _ => "CloudUpload",
        };
        let state = row()
            .id("saved")
            .aria_label(text.clone())
            .h(px(26.))
            .min_w(px(26.))
            .px(px(4.))
            .gap(px(6.))
            .text_color(paint.on_surface_variant)
            .children(own(icon, 18., self.frame(cx), cx))
            .children(says)
            .tooltip(move |window, cx| Tooltip::new(text.clone()).build(window, cx));
        Some(state.into_any_element())
    }

    /// Who may see the file, and the way to its link.
    fn share(&self, is_board: bool, has_room: bool, cx: &mut Context<Self>) -> gpui::Div {
        let paint = cx.paint();
        let ground = paint.success;
        let darker = |share| over(gpui::black(), share, ground);
        let look = ButtonCustomVariant::new(cx)
            .foreground(paint.on_success)
            .hover(darker(0.06))
            .hover_foreground(paint.on_success)
            .active(darker(0.12));
        let label = cx.text("files.editor.share");
        let icon = own("Lock", if is_board { 16. } else { 18. }, self.frame(cx), cx);
        let text = has_room.then(|| words(label.clone()).font_weight(MEDIUM));
        let open = self.is_open(&At::Share);
        let button = base_button("share")
            .custom(look)
            .bg(if open { darker(0.06) } else { ground })
            .text_color(paint.on_success)
            .h(px(if is_board { 30. } else { 32. }))
            .pl(px(if is_board { 10. } else { 12. }))
            .pr(px(if is_board { 8. } else { 10. }))
            .rounded(px(6.))
            .accessibility_label(label)
            .child(
                row()
                    .gap(px(6.))
                    .children(icon)
                    .children(text)
                    .child(small_caret(18.).ml(px(2.))),
            )
            .named("share");
        self.opener(At::Share, button, false, cx)
    }

    /// Who else is in the file. Their names stand under their pictures.
    fn faces(&self, head: &Head, cx: &mut Context<Self>) -> Option<AnyElement> {
        let first = head.people.first()?;
        let count = head.people.len();
        let label = cx.text_with("files.editor.people", &[("count", count.into())]);
        let open = self.is_open(&At::People);
        let face = person(&first.id, first.name.clone(), None, 32., cx).square();
        let shows = Face {
            open,
            ..Face::default()
        };
        let button = quiet_button("people", shows, cx)
            .size(px(FACES))
            .rounded(px(6.))
            .child(face);
        let button = tipped(button, label, None, open).named("people");
        Some(
            self.opener(At::People, button, false, cx)
                .into_any_element(),
        )
    }

    pub(super) fn people(&self, cx: &mut Context<Self>) -> AnyElement {
        let head = self.page.read(cx).frame().head.as_ref();
        let one = |one: &Person| {
            row()
                .h(px(36.))
                .pl(px(2.))
                .pr(px(8.))
                .gap(px(6.))
                .text_size(px(13.))
                .line_height(px(18.))
                .font_weight(MEDIUM)
                .child(person(&one.id, one.name.clone(), None, 24., cx).square())
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .child(ows_ui::cut::cut(one.name.clone())),
                )
        };
        let people = head.iter().flat_map(|head| &head.people).map(one);
        popup(cx)
            .id("people-here")
            .px(px(8.))
            .py(px(10.))
            .min_w(px(184.))
            .max_w(px(300.))
            .max_h(px(360.))
            .overflow_y_scroll()
            .children(people)
            .into_any_element()
    }
}

/// The star as it stands, and what a press on it does.
pub(super) fn star_of(head: &Head) -> (&'static str, &'static str) {
    if head.file.starred {
        ("StarFilled", "files.editor.unstar")
    } else {
        ("Star", "files.editor.star")
    }
}
/// The line between the parts of a board's head.
pub(crate) fn between(cx: &App) -> gpui::Div {
    upright(2., cx)
}

#[cfg(test)]
mod tests {
    use super::fit;

    #[test]
    fn what_has_no_room_leaves_a_place_for_the_way_to_it() {
        let widths = [40., 40., 40.];
        assert_eq!(fit(widths.into_iter(), 120., 30.), 3);
        assert_eq!(fit(widths.into_iter(), 119., 30.), 2);
        assert_eq!(fit(widths.into_iter(), 60., 30.), 0);
        assert_eq!(fit([].into_iter(), 0., 30.), 0);
    }

    #[test]
    fn keys_are_written_as_the_mac_writes_them() {
        assert_eq!(super::super::keys("⌘+Shift+X"), "⇧⌘X");
        assert_eq!(super::super::keys("⌘+Option+M"), "⌥⌘M");
        assert_eq!(super::super::keys("Ctrl+M"), "⌃M");
        for kept in ["⌘B", "⌘\\", "F11", "⌘++", "Fn+F"] {
            assert_eq!(super::super::keys(kept), kept);
        }
    }
}
