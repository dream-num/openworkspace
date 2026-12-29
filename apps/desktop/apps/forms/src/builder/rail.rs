//! The tools beside the active card: what can be added to a form. In little room they lie along the lower edge.

use super::{Builder, assistant::Assistant, edit::Card};
use crate::model::{Block, BlockKind};
use gpui::{
    AnyElement, Context, Div, IntoElement, Pixels, SharedString, Window, div, point, prelude::*,
    px, size,
};
use ows_ui::{
    Named, Paints, Sides, Words,
    parts::{column, icon_button, large, lifted, row, symbol},
};

pub(super) const WIDE: Pixels = px(50.);
/// How high the tools are with the button of the agent.
const HIGH: f32 = 312.;
/// No nearer to the edges of the place than this.
const ROOM: Pixels = px(16.);

impl Builder {
    pub(super) fn draw_rail(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let narrow = self.is_narrow();
        let tools = self.draw_tiles(narrow, cx);
        if narrow {
            return div()
                .absolute()
                .bottom(px(12.))
                .at_start()
                .at_end()
                .flex()
                .justify_center()
                .child(tools.occlude())
                .into_any_element();
        }
        // It stands beside the active card, at its top, as far as that is seen. Where the card is known only once the
        // list is laid out, which is just before this is.
        let (list, room) = (self.list.clone(), self.room);
        let active = self.active.as_deref();
        let at = self
            .lines
            .iter()
            .position(|line| active.is_some_and(|id| line.is(id)));
        let mut tools = Some(tools.occlude().into_any_element());
        let shows_ai = self.can_suggest;
        let high = px(if shows_ai { HIGH } else { HIGH - 58. });
        gpui::canvas(
            move |place, window: &mut Window, cx| {
                let mut tools = tools.take()?;
                let seen = list.viewport_bounds();
                let at = at.unwrap_or(0);
                let first = px(if at == 0 { 20. } else { 0. });
                let top = match list.bounds_for_item(at) {
                    Some(card) => card.top() + first,
                    None if list.item_is_above_viewport(at) == Some(false) => seen.bottom(),
                    None => seen.top(),
                };
                let least = place.top() + ROOM;
                let top = top.min(place.bottom() - high - ROOM).max(least);
                let beside = room.width - px(32.);
                let card = (beside.min(px(896.)) - WIDE * 2. - px(28.)).min(px(768.));
                let left = place.left() + (room.width + card) / 2. + px(14.);
                tools.prepaint_as_root(point(left, top), size(WIDE, high).into(), window, cx);
                Some(tools)
            },
            |_, tools, window, cx| {
                if let Some(mut tools) = tools {
                    tools.paint(window, cx);
                }
            },
        )
        .absolute()
        .top_0()
        .at_start()
        .size_full()
        .into_any_element()
    }

    fn draw_tiles(&self, narrow: bool, cx: &mut Context<Self>) -> Div {
        let paint = cx.paint();
        let tile = |ground| {
            div()
                .bg(ground)
                .border_1()
                .border_color(paint.outline_variant)
                .rounded(px(8.))
                // Where they lie over the cards they stand off from them.
                .when(narrow, |tile| tile.shadow(lifted()))
        };
        let write = self.can_suggest.then(|| {
            let label = cx.text("forms.builder.aiWrite");
            let write = icon_button("write", "drive_file_rename_outline", label)
                .size(px(48.))
                .text_color(paint.on_primary_container)
                .icon(large("drive_file_rename_outline").min_size(px(24.)))
                .on_click(cx.listener(|this, _, window, cx| this.turn_assistant(window, cx)))
                .named("write-questions");
            tile(paint.primary_container)
                .relative()
                .size(WIDE)
                .child(write)
                .child(
                    div()
                        .absolute()
                        .starts_at(px(11.))
                        .top(px(11.))
                        .text_color(paint.on_primary_container)
                        .child(symbol("auto_awesome").size(px(14.))),
                )
        });
        type Adds = fn(&mut Builder, &mut Window, &mut Context<Builder>);
        let tools: [(&'static str, &str, &str, Adds); 6] = [
            ("tool-question", "add", "addQuestion", |this, window, cx| {
                this.add_question(this.active_section(), window, cx);
            }),
            ("tool-import", "place_item", "import", |this, window, cx| {
                this.ask_import(window, cx);
            }),
            (
                "tool-text",
                "text_fields",
                "addBlock",
                |this, window, cx| {
                    let block = Block {
                        id: super::edit::new_id("blk"),
                        kind: BlockKind::Description,
                        ..Block::default()
                    };
                    this.insert(
                        this.active_section(),
                        vec![Card::Block(Box::new(block))],
                        window,
                        cx,
                    );
                },
            ),
            ("tool-image", "image", "addImage", |this, window, cx| {
                this.ask_new_block(BlockKind::Image, window, cx);
            }),
            ("tool-video", "slideshow", "addVideo", |this, window, cx| {
                this.ask_new_block(BlockKind::Video, window, cx);
            }),
            (
                "tool-section",
                "view_day",
                "addSection",
                |this, window, cx| {
                    this.add_section(window, cx);
                },
            ),
        ];
        let tools = tools.map(|(name, icon, label, add)| {
            let label = cx.text(&format!("forms.builder.{label}"));
            let is_first = name == "tool-question";
            let button = icon_button(name, icon, label)
                .size(px(36.))
                .rounded_full()
                .text_color(paint.on_surface_variant)
                .icon(large(icon).min_size(px(24.)))
                .on_click(cx.listener(move |this, _, window, cx| add(this, window, cx)));
            // The first has a ring around its sign.
            let ring = is_first.then(|| {
                div()
                    .absolute()
                    .top(px(8.))
                    .starts_at(px(8.))
                    .size(px(20.))
                    .rounded_full()
                    .border_2()
                    .border_color(paint.on_surface_variant)
            });
            div().relative().children(ring).child(button).named(name)
        });
        let label: SharedString = cx.text("forms.builder.tools");
        let tiles = if narrow { row() } else { column() };
        let holder = tile(paint.surface)
            .id("form-tools")
            .role(gpui::Role::Toolbar)
            .aria_label(label)
            .flex()
            .items_center()
            .justify_center()
            .gap(px(4.))
            .children(tools);
        let holder = match narrow {
            true => holder.h(WIDE).px(px(6.)),
            false => holder.flex_col().w(WIDE).h(px(254.)),
        };
        tiles.flex_none().gap(px(8.)).children(write).child(holder)
    }

    /// The agent's button opens its panel, and closes it.
    fn turn_assistant(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if matches!(&self.assistant, Some(one) if one.for_questions()) {
            return self.close_assistant(window, cx);
        }
        self.assistant = Some(Assistant::questions(false, window, cx));
        self.bring_assistant(window, cx);
    }
}
