//! The files of a line in the list, in a line of their own under it: the first two, and the others when they are asked
//! for.

use crate::{
    Mail,
    known::{Attachment, Card, Listed},
    pages::Key,
    reading::files::{Wanted, look, mark},
};
use gpui::{
    AnyElement, App, Context, Div, FontWeight, IntoElement, Role, SharedString, Stateful, div,
    prelude::*, px,
};
use ows_ui::{
    Named, Paints, Sides, Words, kind, open_link,
    parts::{row, wide},
    tip::Tip,
};

/// How many show before the others are asked for.
const FIRST: usize = 2;
const HIGH: f32 = 30.;
const MOST: f32 = 180.;
/// Between two files, and between two lines of them.
const APART: (f32, f32) = (8., 4.);
/// Under the last line.
const UNDER: f32 = 9.;

enum One<'a> {
    File(&'a Attachment),
    Card(&'a Card),
}
impl One<'_> {
    fn name(&self) -> &str {
        match self {
            Self::File(file) => &file.name,
            Self::Card(card) => card.name.as_deref().unwrap_or_default(),
        }
    }
}

/// What came with a message and can be opened. A workspace's file that the reader may not see is left out.
fn all(message: &Listed) -> Vec<One<'_>> {
    let files = message.attachments.iter().flatten().map(One::File);
    let cards = message.cards.iter().flatten();
    let cards = cards.filter(|card| card.access == "open").map(One::Card);
    files.chain(cards).collect()
}
/// Whether a message has any that the list shows.
pub(super) fn has(message: &Listed) -> bool {
    !all(message).is_empty()
}
fn shown<'a, 'b>(all: &'a [One<'b>], open: bool) -> &'a [One<'b>] {
    let many = if open { all.len() } else { FIRST };
    &all[..all.len().min(many)]
}
/// The words on the button that shows the others, or puts them away again.
fn others(many: usize, open: bool, cx: &App) -> Option<SharedString> {
    (many > FIRST).then(|| {
        if open {
            cx.text("mail.files.less")
        } else {
            format!("+{}", many - FIRST).into()
        }
    })
}

/// How high the files of a message stand under its line, where they have so much room.
pub(super) fn high(message: &Listed, open: bool, room: f32, cx: &App) -> f32 {
    let all = all(message);
    if all.is_empty() {
        return 0.;
    }
    let words = |text: &str| wide(text, 14., FontWeight::NORMAL, cx).ceil();
    let files = shown(&all, open).iter();
    // A picture, the gap to its name, and the room and the line at both ends.
    let files = files.map(|file| (words(file.name()) + 52.).min(MOST));
    let more = others(all.len(), open, cx).map(|more| (words(&more) + 20.).max(32.));
    let lines = lines(files.chain(more), room) as f32;
    lines * HIGH + (lines - 1.) * APART.1 + UNDER
}
/// How many lines things of these widths take beside each other.
fn lines(widths: impl IntoIterator<Item = f32>, room: f32) -> usize {
    let (mut lines, mut used) = (1, 0.);
    for wide in widths {
        if used > 0. && used + wide > room {
            (lines, used) = (lines + 1, 0.);
        }
        used += wide + APART.0;
    }
    lines
}

impl Mail {
    /// `chosen` rows have a color of their own, whose ink the files take.
    pub(super) fn draw_files(
        &self,
        key: &Key,
        message: &Listed,
        chosen: bool,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let all = all(message);
        if all.is_empty() {
            return None;
        }
        let open = self.unrolled.contains(key);
        let files = shown(&all, open)
            .iter()
            .enumerate()
            .map(|(at, file)| draw_file(at, file, key, chosen, cx))
            .collect::<Vec<_>>();
        let more = others(all.len(), open, cx).map(|said| {
            let label = if open {
                "mail.files.fewer"
            } else {
                "mail.files.more"
            };
            let given = [("count", (all.len() - FIRST).into())];
            let key = key.clone();
            pill("more-files".into(), chosen, cx)
                .min_w(px(32.))
                .px(px(9.))
                .justify_center()
                .aria_label(cx.text_with(label, &given))
                .aria_expanded(open)
                .on_click(cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    if !this.unrolled.remove(&key) {
                        this.unrolled.insert(key.clone());
                    }
                    cx.notify();
                }))
                .says(said)
                .named(format!("more files {}", message.subject))
        });
        Some(
            row()
                .flex_wrap()
                .gap_x(px(APART.0))
                .gap_y(px(APART.1))
                .pb(px(UNDER))
                .children(files)
                .children(more),
        )
    }
}

fn pill(id: SharedString, chosen: bool, cx: &App) -> Stateful<Div> {
    let paint = cx.paint();
    let ink = if chosen {
        paint.on_primary_container
    } else {
        paint.on_surface_variant
    };
    let (ground, over) = if chosen {
        (paint.surface, paint.on_surface)
    } else {
        (paint.state_hover, ink)
    };
    row()
        .id(id)
        .relative()
        .flex_none()
        .max_w(px(MOST))
        .h(px(HIGH))
        .px(px(11.))
        .gap(px(8.))
        .rounded_full()
        .border_1()
        .border_color(paint.outline_variant)
        .text_color(ink)
        .cursor_pointer()
        // Its name: who calls this gives it.
        .role(Role::Button)
        .hover(|pill| pill.bg(ground).border_color(paint.outline).text_color(over))
        .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
}

fn draw_file(at: usize, file: &One<'_>, key: &Key, chosen: bool, cx: &App) -> AnyElement {
    let name: SharedString = file.name().to_owned().into();
    let id = SharedString::from(format!("file {at}"));
    let whole = name.clone();
    let pill = pill(id, chosen, cx).aria_label(name.clone()).tip(whole);
    let (pill, icon) = match file {
        One::File(file) => {
            let wanted = Wanted::of(key, file);
            let icon = mark(wanted.sign(cx), 20., cx);
            let pill = pill.on_click(move |_, window, cx| {
                cx.stop_propagation();
                look(wanted.clone(), window, cx);
            });
            (pill, icon)
        }
        One::Card(card) => {
            let link = card.link.clone();
            let kind = kind::of(card.kind.as_deref().unwrap_or_default(), &name);
            // Its name: every pill has it.
            let pill = pill.role(Role::Link).on_click(move |_, window, cx| {
                cx.stop_propagation();
                open_link(&link, window, cx);
            });
            (pill, kind::mark(kind, 20., cx))
        }
    };
    pill.child(icon)
        .child(
            div()
                .min_w_0()
                .truncate()
                .child(ows_ui::cut::cut(name.clone())),
        )
        .named(format!("row file {name}"))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_take_another_line_where_the_room_ends() {
        assert_eq!(lines([180., 180., 32.], 408.), 1);
        assert_eq!(lines([180., 180., 32.], 407.), 2);
        assert_eq!(lines([180., 180.], 100.), 2);
        assert_eq!(lines([60.], 20.), 1);
    }

    #[test]
    fn two_files_show_until_the_others_are_asked_for() {
        let file = |name: &str| Attachment {
            name: name.into(),
            ..Default::default()
        };
        let message = Listed {
            attachments: Some(vec![file("a"), file("b"), file("c")]),
            cards: Some(vec![Card {
                access: "restricted".into(),
                ..Default::default()
            }]),
            ..Default::default()
        };
        let all = all(&message);
        assert_eq!(all.len(), 3);
        assert_eq!(shown(&all, false).len(), 2);
        assert_eq!(shown(&all, true).len(), 3);
        assert_eq!(shown(&all[..1], false).len(), 1);
    }
}
