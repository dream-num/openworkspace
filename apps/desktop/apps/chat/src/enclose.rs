//! Files of Drive for a message: as many as one likes, found by their names and kinds. They join what is being written,
//! or go by themselves while that stays as it is.

use gpui::{
    AppContext, Context, Entity, EventEmitter, IntoElement, ParentElement, Render, SharedString,
    Styled, Subscription, Window, div, prelude::*, px,
};
use gpui_component::{Disableable, Selectable, WindowExt, button::ButtonVariants};
use ows_api::drive::file_search::File;
use ows_ui::{
    Named, Paints, Sides, Words,
    drive::Shelf,
    kind,
    parts::{Waits, Worded, bare, button, column, framed, icon_button, quiet, row, small_button},
};
use std::rc::Rc;

/// The types of the page's picker that are asked for most (`platform/core/src/file-query.ts`).
const TYPES: [&str; 7] = ["doc", "sheet", "slide", "smartdoc", "pdf", "image", "video"];

/// The files that were taken.
pub struct Taken {
    pub files: Vec<File>,
    /// Whether they are sent now, and not put to what is being written.
    pub now: bool,
}

struct Enclose {
    shelf: Entity<Shelf>,
    /// How many more the message can carry.
    room: usize,
    _seen: Subscription,
}
impl EventEmitter<Taken> for Enclose {}

/// Asks for files. `without` are those the message has already, and `room` says how many more it can carry.
pub fn ask<V: 'static>(
    without: Vec<String>,
    room: usize,
    window: &mut Window,
    cx: &mut Context<V>,
    then: impl Fn(&mut V, Taken, &mut Window, &mut Context<V>) + 'static,
) {
    let enclose = cx.new(|cx| {
        let shelf = cx.new(|cx| Shelf::new(true, &[], without, window, cx));
        let seen = cx.observe(&shelf, |_, _, cx| cx.notify());
        Enclose {
            shelf,
            room,
            _seen: seen,
        }
    });
    let taken = cx.subscribe_in(
        &enclose,
        window,
        move |view, _, taken: &Taken, window, cx| {
            window.close_dialog(cx);
            let taken = Taken {
                files: taken.files.clone(),
                now: taken.now,
            };
            then(view, taken, window, cx);
        },
    );
    let kept = Rc::new(taken);
    window.open_dialog(cx, move |dialog, _, cx| {
        let _ = &kept;
        framed(dialog, cx.text("chat.addFromDrive"), 704.).child(enclose.clone())
    });
}

impl Enclose {
    fn take(&self, now: bool, cx: &mut Context<Self>) {
        let files = self.shelf.read(cx).chosen().to_vec();
        cx.emit(Taken { files, now });
    }

    fn types(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let only = self.shelf.read(cx).only();
        let types = std::iter::once(None).chain(TYPES.map(Some));
        let chips = types.map(|one| {
            let id = one.unwrap_or("any");
            let chip = small_button(SharedString::from(format!("type {id}")))
                .rounded(px(8.))
                .selected(only == one)
                .worded(cx.text(&format!("chat.files.{id}")))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.shelf.update(cx, |shelf, cx| shelf.narrow(one, cx));
                }));
            div()
                .relative()
                .child(chip.named(SharedString::from(format!("type {id}"))))
        });
        let chips: Vec<_> = chips.collect();
        row().flex_wrap().gap(px(6.)).children(chips)
    }

    /// What is taken, also where the list no longer shows it.
    fn chosen(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let paint = cx.paint();
        let files = self.shelf.read(cx).chosen().to_vec();
        if files.is_empty() {
            return None;
        }
        let chips = files.into_iter().map(|file| {
            let mark = kind::mark(kind::of(&file.kind, &file.name), 16., cx);
            let away = cx.text_with("chat.files.away", &[("name", (&file.name).into())]);
            let name = file.name.clone();
            let away = icon_button(
                SharedString::from(format!("away {}", file.id)),
                "close",
                away,
            )
            .size(px(20.))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.shelf.update(cx, |shelf, cx| shelf.take(&file, cx));
            }))
            .named(format!("leave {name}"));
            row()
                .relative()
                .max_w(px(220.))
                .h(px(28.))
                .ps(px(8.))
                .pe(px(4.))
                .gap(px(6.))
                .rounded(px(6.))
                .bg(paint.surface_container)
                .child(mark)
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .child(ows_ui::cut::cut(name.clone())),
                )
                .child(away)
                .named(format!("taken {name}"))
        });
        let chips: Vec<_> = chips.collect();
        Some(
            row()
                .id("taken")
                .flex_wrap()
                .max_h(px(64.))
                .overflow_y_scroll()
                .gap(px(6.))
                .children(chips),
        )
    }
}

impl Render for Enclose {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let count = self.shelf.read(cx).chosen().len();
        let over = count > self.room;
        let limit = over.then(|| {
            let most = [("limit", (self.room as i64).into())];
            quiet(cx.text_with("chat.files.limit", &most), cx).named("too-many")
        });
        let sends = cx.text_with("chat.sendFiles", &[("count", (count as i64).into())]);
        let shut = count == 0 || over;
        let feet = row()
            .gap(px(8.))
            .child(div().flex_1().min_w_0().children(limit))
            .child(
                bare(button("cancel"), cx)
                    .label(cx.text("ui.cancel"))
                    .on_click(|_, window, cx| window.close_dialog(cx))
                    .named("cancel"),
            )
            .child(
                button("enclose")
                    .label(cx.text("chat.capture.addToMessage"))
                    .disabled(shut)
                    .on_click(cx.listener(|this, _, _, cx| this.take(false, cx)))
                    .named("enclose"),
            )
            .child(
                button("send-files")
                    .primary()
                    .label(sends)
                    .waits(shut, cx)
                    .on_click(cx.listener(|this, _, _, cx| this.take(true, cx)))
                    .named("send-files"),
            );
        column()
            .gap(px(12.))
            .child(self.types(cx))
            .child(self.shelf.clone())
            .children(self.chosen(cx))
            .child(feet)
    }
}
