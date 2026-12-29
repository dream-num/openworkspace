//! The first page of an app whose files begin with a template: a blank one and the templates stand over the person's own
//! files. The page draws all of these with `ProductHome.tsx` and `TemplateRow.tsx`. Here Sites and the apps of Office
//! have it whole, as [`Start`] over the lines and cards of [`recent`], and Forms, which reads its templates from
//! elsewhere, takes the parts.

pub mod cover;
mod covers;
mod gallery;
mod published;
pub mod recent;

pub use covers::cover;
pub use gallery::{About, Groups, Start, Starter, Starts, Tiles, is_hidden, kind_of, kinds, pills};

use crate::{
    Named, Paints, Words,
    cut::cut,
    parts::{Waits, bare, button, column, framed, icon_button, lifted, quiet, row},
    sides::Sides,
};
use gpui::{
    AnyElement, App, Div, Image, ObjectFit, PathBuilder, Role, SharedString, Stateful, Window,
    canvas, div, img, point, prelude::*, px, rgb,
};
use gpui_component::{
    WindowExt,
    button::{Button, ButtonVariants},
};
use std::{rc::Rc, sync::Arc};

/// The space between what stands beside each other, and beside what the page holds.
pub const GAP: f32 = 16.;
pub const EDGE: f32 = 16.;
/// How high the words under the picture of a template are.
pub const NAMES: f32 = 46.;

/// The least room a template needs, and a card of a file, and the most that is good for a card.
const TILE: f32 = 140.;
const CARD: f32 = 226.;
const WIDEST: f32 = 360.;

/// How a page is divided whose pictures are all four to three. Each card takes the room of two templates, so that both
/// stand on the same lines. Where that would be too much for one, as many cards as fit share the width.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grid {
    pub tiles: usize,
    pub tile: f32,
    pub cards: usize,
    pub card: f32,
}
impl Grid {
    pub fn of(width: f32) -> Self {
        let tiles = fit(width, TILE).clamp(2, 8);
        let tile = share(width, tiles);
        let pair = tile * 2. + GAP;
        let (cards, card) = if tiles.is_multiple_of(2) && pair <= WIDEST {
            (tiles / 2, pair)
        } else {
            let cards = fit(width, CARD);
            (cards, share(width, cards))
        };
        Self {
            tiles,
            tile,
            cards,
            card,
        }
    }
}
/// How many that need `least` have room beside each other.
pub fn fit(width: f32, least: f32) -> usize {
    (((width + GAP) / (least + GAP)) as usize).max(1)
}
/// How wide each of so many is that share the whole width. Half pixels are what a screen can draw: the last one ends
/// where the last one of the other line does.
pub fn share(width: f32, many: usize) -> f32 {
    ((width - GAP * (many - 1) as f32) * 2. / many as f32).floor() / 2.
}
/// How high a frame of this width is that is four to three inside a line of one pixel: its picture is shown whole.
pub fn high(width: f32) -> f32 {
    (width - 2.) * 0.75 + 2.
}
/// Templates one beside the other, and the next ones under them.
pub fn lines(tiles: usize, mut cards: Vec<AnyElement>) -> Div {
    let mut lines = column().gap(px(GAP));
    while !cards.is_empty() {
        let rest = cards.split_off(tiles.min(cards.len()));
        lines = lines.child(row().items_start().gap(px(GAP)).children(cards));
        cards = rest;
    }
    lines
}

/// The sign of what is new, in the colors of the workspace: `NewMark` of the page.
pub fn new_mark(size: f32) -> gpui::Canvas<()> {
    let parts: [(u32, &[(f32, f32)]); 4] = [
        (
            0xfd8b3f,
            &[(0., 23.5), (24., 23.5), (24., 32.5), (0., 32.5)],
        ),
        (
            0x02b6ca,
            &[(23.5, 32.), (32.5, 32.), (32.5, 56.), (23.5, 56.)],
        ),
        (
            0x5c99ff,
            &[(23.5, 23.5), (56., 23.5), (56., 32.5), (23.5, 32.5)],
        ),
        (
            0xb37af6,
            &[(23.5, 0.), (32.5, 0.), (32.5, 23.5), (23.5, 32.5)],
        ),
    ];
    canvas(
        |_, _, _| (),
        move |place, (), window, _| {
            for (color, corners) in parts {
                let at = |(x, y): (f32, f32)| {
                    let one = size / 56.;
                    place.origin + point(px(x * one), px(y * one))
                };
                let mut path = PathBuilder::fill();
                path.move_to(at(corners[0]));
                for corner in &corners[1..] {
                    path.line_to(at(*corner));
                }
                path.close();
                if let Ok(path) = path.build() {
                    window.paint_path(path, rgb(color));
                }
            }
        },
    )
    .size(px(size))
}

/// The picture of a template in a frame of this size. What overflows is cut off straight: the picture has the round
/// corners itself, and just the size of its frame.
pub fn sheet(picture: Arc<Image>, (width, high): (f32, f32)) -> Div {
    let picture = img(picture)
        .w(px(width - 2.))
        .h(px(high - 2.))
        .rounded(px(7.))
        .object_fit(ObjectFit::Fill);
    div().size_full().child(picture)
}

/// A picture with its name under it, on the ground of the page.
pub fn card(
    id: impl Into<SharedString>,
    sheet: Div,
    (name, about): (SharedString, SharedString),
    (width, high): (f32, f32),
    cx: &App,
) -> Stateful<Div> {
    let paint = cx.paint();
    column()
        .id(id.into())
        .role(Role::Button)
        .aria_label(name.clone())
        .tab_index(0)
        .group("template")
        .relative()
        .flex_none()
        .w(px(width))
        .cursor_pointer()
        .child(
            div()
                .h(px(high))
                .overflow_hidden()
                .rounded(px(8.))
                .border_1()
                .border_color(paint.card_outline)
                .bg(paint.card)
                .group_hover("template", |sheet| {
                    sheet.border_color(paint.primary).shadow(lifted())
                })
                .child(sheet),
        )
        .child(
            column()
                .h(px(NAMES))
                .pt(px(6.))
                .child(
                    div()
                        .truncate()
                        .text_size(px(13.))
                        .line_height(px(20.))
                        .font_weight(crate::MEDIUM)
                        .child(cut(name)),
                )
                .child(quiet(about, cx).truncate()),
        )
        .focus_visible(|card| card.rounded(px(8.)).bg(paint.state_hover))
}
/// The eye that shows a template larger, and its place on the [`card`], where it is seen under the pointer.
pub fn eye(id: &str, name: &str, cx: &App) -> Button {
    let label = cx.text_with("ui.start.preview", &[("name", name.into())]);
    let paint = cx.paint();
    icon_button(
        SharedString::from(format!("look {id}")),
        "visibility",
        label,
    )
    .size(px(32.))
    .border_1()
    .border_color(paint.outline_variant)
    .bg(paint.surface)
}
pub fn over_card(id: &str, eye: Button) -> Div {
    div()
        .absolute()
        .top(px(6.))
        .ends_at(px(6.))
        .occlude()
        .opacity(0.)
        .group_hover("template", |look| look.opacity(1.))
        .child(eye)
        .named(format!("look {id}"))
}

/// A template that is looked at before something is made of it.
pub struct Shown {
    pub name: SharedString,
    pub about: SharedString,
    /// What its publisher says of it.
    pub more: Vec<SharedString>,
    /// The frame of its picture.
    pub frame: (f32, f32),
    /// Nothing may be made here.
    pub refused: bool,
}
impl Shown {
    /// Shows it with `sheet` as its picture. `make` begins something with it.
    pub fn show(
        self,
        sheet: impl Fn(&mut Window, &mut App) -> Div + 'static,
        make: impl Fn(&mut Window, &mut App) + 'static,
        window: &mut Window,
        cx: &mut App,
    ) {
        let (this, make) = (Rc::new(self), Rc::new(make));
        window.open_dialog(cx, move |dialog, window, cx| {
            let sheet = div()
                .mx_auto()
                .w(px(this.frame.0))
                .h(px(this.frame.1))
                .overflow_hidden()
                .rounded(px(8.))
                .border_1()
                .border_color(cx.paint().outline_variant)
                .child(sheet(window, cx));
            let more = this.more.iter();
            let more = more.map(|text| quiet(text.clone(), cx).whitespace_normal());
            let more: Vec<_> = more.collect();
            let close = bare(button("cancel"), cx)
                .label(cx.text("ui.close"))
                .on_click(|_, window, cx| window.close_dialog(cx));
            let make = make.clone();
            let make = button("confirm")
                .primary()
                .label(cx.text("ui.start.use"))
                .waits(this.refused, cx)
                .on_click(move |_, window, cx| {
                    window.close_dialog(cx);
                    make(window, cx);
                });
            let place = |name: &str, button| div().relative().child(button).named(name);
            framed(dialog, this.name.clone(), 620.)
                .child(
                    column()
                        .gap(px(16.))
                        .child(quiet(this.about.clone(), cx))
                        .child(sheet)
                        .children(more)
                        .named("template-look"),
                )
                .footer(
                    row()
                        .w_full()
                        .gap(px(8.))
                        .justify_to_end()
                        .child(place("cancel", close))
                        .child(place("confirm", make)),
                )
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cards_stand_on_the_lines_of_the_templates() {
        let grid = Grid::of(1074.);
        assert_eq!((grid.tiles, grid.cards), (6, 3));
        assert_eq!(grid.card, grid.tile * 2. + GAP);
        // Two templates of a narrow window would be too much for one card.
        let narrow = Grid::of(785.);
        assert_eq!((narrow.tiles, narrow.cards), (5, 3));
        assert_eq!((Grid::of(700.).tiles, Grid::of(700.).cards), (4, 2));
        assert_eq!((Grid::of(400.).tiles, Grid::of(60.).cards), (2, 1));
    }
}
