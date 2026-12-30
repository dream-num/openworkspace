//! "All tasks": what waits for the person's word, and under it their lists beside each other, each a card with its own
//! menu, the line that adds to it, and what is done. In little room the cards stand under each other.

use crate::{
    Place, Todos,
    filter::{is_shown, list_name},
    rows::{Shape, Stands},
};
use gpui::{
    AnyElement, Context, Div, FontWeight, IntoElement, SharedString, Stateful, div, prelude::*, px,
};
use gpui_component::scroll::ScrollableElement;
use ows_api::todos::list_list::List;
use ows_ui::{
    Named, Paints, Sides, Words,
    parts::{Pressed, column, empty, quiet, row, symbol, waiting_rows},
};

/// How wide a list is beside others, and how wide one alone is at most.
const LIST: f32 = 340.;
const ALONE: f32 = 680.;
/// The room in which lists stand beside each other: one, and enough of the next to see that there is more.
const BESIDE: f32 = 560.;

impl Todos {
    pub(super) fn draw_board(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(lists) = self.lists.ready() else {
            return waiting_rows(6).into_any_element();
        };
        let shown = lists.iter().filter(|list| !self.kept.is_hidden(&list.id));
        let shown: Vec<_> = shown.cloned().collect();
        let beside = shown.len() > 1 && self.room >= BESIDE;
        let pending = self.draw_pending(cx);
        if shown.is_empty() && pending.is_none() {
            let lead = Some(cx.text("todos.noListsLead"));
            return empty("checklist", cx.text("todos.noLists"), lead, cx)
                .named("no-lists")
                .into_any_element();
        }
        let cards = shown.iter().map(|list| {
            let card = self.draw_card(list, cx);
            match beside {
                true => card.w(px(LIST)).flex_none(),
                false => card.w_full().max_w(px(ALONE)).flex_none(),
            }
        });
        let cards: Vec<_> = cards.collect();
        let cards = match beside {
            // It scrolls across, and a line that does begins at the left.
            true => row().in_order().items_start().children(cards),
            false => column().items_center().w_full().children(cards),
        };
        let pending = pending.map(|card| card.w_full().max_w(px(ALONE)).flex_none());
        let board = column()
            .flex_none()
            .gap(px(16.))
            .px(px(20.))
            .pt(px(16.))
            .pb(px(28.))
            .children(pending)
            .child(cards.flex_none().gap(px(16.)));
        let around = column().id("board").size_full();
        if beside {
            around.overflow_scrollbar().child(board).into_any_element()
        } else {
            let board = board.w_full().items_center();
            around
                .overflow_y_scrollbar()
                .child(board)
                .into_any_element()
        }
    }

    fn card(id: impl Into<SharedString>, cx: &Context<Self>) -> Stateful<Div> {
        let paint = cx.paint();
        column()
            .id(id.into())
            .relative()
            .pt(px(10.))
            .pb(px(10.))
            .rounded(px(12.))
            .border_1()
            .border_color(paint.card_outline)
            .bg(paint.card)
    }
    fn card_title(title: SharedString) -> Div {
        div()
            .flex_1()
            .min_w_0()
            .truncate()
            .text_size(px(16.))
            .line_height(px(24.))
            .font_weight(FontWeight::BOLD)
            .child(ows_ui::cut::cut(title))
    }

    /// What somebody gave the person to do, or a meeting found for them, over everything else until it is answered.
    fn draw_pending(&self, cx: &mut Context<Self>) -> Option<Stateful<Div>> {
        let waits = |item: &&_| is_shown(item, "pending", cx);
        let items: Vec<_> = self.all().iter().filter(waits).cloned().collect();
        if items.is_empty() {
            return None;
        }
        let title = cx.text_with("todos.pendingCount", &[("count", items.len().into())]);
        let stands = Stands::new(Shape::Card);
        let rows = items.iter().map(|item| self.draw_row(item, &stands, cx));
        let rows: Vec<_> = rows.collect();
        Some(
            Self::card("pending", cx)
                .border_color(cx.paint().primary.opacity(0.5))
                .child(row().h(px(32.)).px(px(16.)).child(Self::card_title(title)))
                .children(rows)
                .named("card pending"),
        )
    }

    fn draw_card(&self, list: &List, cx: &mut Context<Self>) -> Stateful<Div> {
        let place = Place::List(list.id.clone());
        let name = list_name(list, cx);
        let (open, done) = self.in_place(&place, cx);
        let none = open.is_empty() && done.is_empty();
        let writable = list.access != "read";
        let adding = self.adding.as_ref() == Some(&list.id);
        let add = writable.then(|| {
            if adding {
                return div()
                    .px(px(6.))
                    .child(self.composer.clone())
                    .into_any_element();
            }
            let to = list.id.clone();
            row()
                .id("add")
                .relative()
                .mx(px(6.))
                .h(px(36.))
                .ps(px(18.))
                .gap(px(12.))
                .rounded(px(6.))
                .aria_label(cx.text("todos.add"))
                .pressed(cx.paint().focus_ring)
                .text_color(cx.paint().primary)
                .hover(|line| line.bg(cx.paint().state_hover))
                .child(symbol("add").size(px(20.)).flex_none())
                .says(cx.text("todos.add"))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.adding = Some(to.clone());
                    this.composer
                        .update(cx, |composer, cx| composer.focus(window, cx));
                    cx.notify();
                }))
                .named(format!("add {name}"))
                .into_any_element()
        });
        let head = row()
            .h(px(32.))
            .ps(px(16.))
            .pe(px(8.))
            .gap(px(8.))
            .child(Self::card_title(name.clone()))
            .child(self.draw_list_menu(&place, format!("menu {name}"), cx));
        let rows = self.draw_rows(&place, Shape::Card, (open, done), cx);
        let empty = none && !adding;
        let empty = empty.then(|| {
            let text = quiet(cx.text("todos.none"), cx);
            text.px(px(24.)).py(px(8.))
        });
        Self::card(list.id.clone(), cx)
            .child(head)
            .children(add)
            .children(rows)
            .children(empty)
            .named(format!("card {name}"))
    }
}
