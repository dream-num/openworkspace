//! Files as cards: a picture of what is in each, its name, and when one had to do with it. A folder is a low card with
//! its name alone, and a shared drive one that says who has it.

use crate::{Drive, file::File, files::WHO_HAS_IT, place::Place};
use gpui::{
    App, Context, Div, IntoElement, Role, SharedString, Stateful, Window, div, prelude::*, px,
};
use ows_ui::{
    Named, Paints, Sides, Workspace,
    parts::{column, lifted, quiet, row, symbol},
    people::person,
    picture::picture,
    start::cover,
};

impl Drive {
    /// The frame of a card: white on the ground, lifted under the pointer, tinted while it is chosen.
    fn card(&self, file: &File, cx: &Context<Self>) -> Stateful<Div> {
        let paint = cx.paint();
        let chosen = self.choice.has(&file.id);
        let at = self.choice.at.as_deref() == Some(&file.id);
        div()
            .id(SharedString::from(file.id.clone()))
            // Its name: `active` gives it.
            .role(Role::ListItem)
            .group("file")
            .w_full()
            .overflow_hidden()
            .rounded(px(8.))
            .border_1()
            .border_color(if at || chosen {
                paint.primary
            } else {
                paint.card_outline
            })
            .map(|card| {
                if chosen {
                    card.bg(paint.primary_container)
                        .text_color(paint.on_primary_container)
                } else {
                    card.bg(paint.card)
                        .hover(|card| card.bg(paint.card_hover).shadow(lifted()))
                }
            })
    }

    pub(crate) fn draw_folder(
        &self,
        file: &File,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let card = self.card(file, cx).child(
            row()
                .h(px(46.))
                .ps(px(12.))
                .pe(px(4.))
                .gap(px(8.))
                .child(self.mark_or_box(file, cx))
                .child(
                    row()
                        .flex_1()
                        .min_w_0()
                        .gap(px(6.))
                        .child(
                            div()
                                .min_w_0()
                                .truncate()
                                .font_weight(ows_ui::MEDIUM)
                                .child(ows_ui::cut::cut(file.name.clone())),
                        )
                        .children(self.signs(file, cx).into_iter().take(2)),
                )
                .child(self.more_button(file, cx)),
        );
        let card = card.children((self.place == Place::Drives).then(|| {
            let foot = row().h(px(WHO_HAS_IT)).px(px(12.)).pb(px(8.)).gap(px(8.));
            let words = self.members_of(file, cx);
            foot.children(words.map(|words| self.draw_members(words, file, cx)))
        }));
        self.active(card, file, cx)
            .named(format!("file {}", file.name))
    }
    fn draw_members(&self, words: SharedString, file: &File, cx: &App) -> Div {
        let told = format!("members of {}: {words}", file.name);
        row()
            .relative()
            .min_w_0()
            .gap(px(8.))
            .text_size(px(12.))
            .line_height(px(16.))
            .text_color(cx.paint().on_surface_variant)
            .child(symbol("group").size(px(16.)))
            .child(div().min_w_0().truncate().child(ows_ui::cut::cut(words)))
            .named(told)
    }

    pub(crate) fn draw_card(
        &self,
        file: &File,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let paint = cx.paint();
        let picture = file.cover().and_then(|path| picture(&path, window, cx));
        let inside = match picture {
            Some(picture) => cover::kept(file.type_of(), picture, false),
            None => cover::drawn(
                if ows_ui::kind::is_markdown(
                    file.media_type.as_deref().unwrap_or_default(),
                    &file.name,
                ) {
                    "doc"
                } else {
                    file.type_of()
                },
                &file.name,
                file.preview.as_deref(),
                file.icon(cx),
                cx,
            )
            .rounded_t(px(7.)),
        };
        let when = if self.place == Place::Home {
            "reason"
        } else {
            "modified"
        };
        let name = div()
            .truncate()
            .font_weight(ows_ui::MEDIUM)
            .child(ows_ui::cut::cut(file.name.clone()));
        let when = quiet(self.cell(when, file, cx), cx).min_w_0().truncate();
        let signs = self.signs(file, cx).into_iter().take(2);
        let caption = if self.place == Place::Home {
            // What stands on Home is there because of what the person did with it: the page has their face before it.
            let me = &Workspace::of(cx).me.user;
            let face = person(&me.id, me.name.clone(), me.picture.clone(), 24., cx);
            column()
                .h(px(62.))
                .justify_center()
                .gap(px(2.))
                .ps(px(12.))
                .pe(px(4.))
                .child(
                    row()
                        .h(px(28.))
                        .gap(px(8.))
                        .child(self.mark_or_box(file, cx))
                        .child(name.flex_1().min_w_0())
                        .child(self.more_button(file, cx)),
                )
                .child(
                    row()
                        .pe(px(8.))
                        .gap(px(8.))
                        .child(face)
                        .child(when.flex_1())
                        .children(signs),
                )
        } else {
            row()
                .h(px(62.))
                .ps(px(12.))
                .pe(px(4.))
                .gap(px(8.))
                .child(self.mark_or_box(file, cx))
                .child(
                    column()
                        .flex_1()
                        .min_w_0()
                        .child(name)
                        .child(row().gap(px(6.)).child(when).children(signs)),
                )
                .child(self.more_button(file, cx))
        };
        let card = self.card(file, cx).child(
            column()
                .child(
                    div()
                        .w_full()
                        .h(px(self.rows.cover))
                        .overflow_hidden()
                        .border_b_1()
                        .border_color(paint.divider_soft)
                        .child(inside),
                )
                .child(caption),
        );
        self.active(card, file, cx)
            .named(format!("file {}", file.name))
    }
}
