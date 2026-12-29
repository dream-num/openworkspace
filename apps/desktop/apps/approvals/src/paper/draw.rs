//! How a request is drawn while it is written: the form on the left and its way on the right.

use super::{Of, Paper, Said};
use crate::{
    model::Preview,
    preview,
    tone::{box_title, boxed, unfolds},
};
use gpui::{
    App, Context, Div, IntoElement, Pixels, Render, SharedString, Window, div, prelude::*, px,
    relative,
};
use gpui_component::{
    Disableable,
    button::{Button, ButtonVariants},
    scroll::ScrollableElement,
};
use ows_ui::{
    Loaded, Named, Off, Paints, Sides, Words,
    parts::{
        Waits, Worded, bare, button, chip, column, field, icon_button, input, quiet, row,
        small_button, symbol, waiting,
    },
};

/// Up to how wide a window the way stands below the form.
const NARROW: f32 = 860.;

/// Words that explain what one is about to fill in.
fn lead(words: impl Into<SharedString>, cx: &App) -> Div {
    quiet(words, cx).text_size(px(13.)).line_height(px(20.))
}

impl Paper {
    fn draw_kept(&self, cx: &mut Context<Self>) -> Option<Div> {
        let word = if self.restored {
            "approvals.chooser.restored"
        } else {
            "approvals.chooser.kept"
        };
        let kept = self.project.is_none() && matches!(self.of, Of::New(_));
        (self.dirty && kept).then(|| {
            row()
                .justify_between()
                .gap(px(8.))
                .child(lead(cx.text(word), cx))
                .child(
                    small_button("discard")
                        .ghost()
                        .text_color(cx.paint().primary)
                        .worded(cx.text("approvals.chooser.discard"))
                        .disabled(self.busy)
                        .on_click(cx.listener(|this, _, window, cx| this.discard(window, cx)))
                        .named("discard"),
                )
        })
    }
    /// What the template is for.
    fn draw_about(&self, cx: &App) -> Vec<Div> {
        let Of::New(template) = &self.of else {
            return vec![];
        };
        let category = template
            .published_category
            .as_ref()
            .unwrap_or(&template.category);
        let category = self.about.read(cx).category(category);
        let name = ("name", category.as_str().into());
        let category = cx.text_with("approvals.categoryLabel", &[name]);
        let about = template.about(cx);
        let about = (!about.is_empty()).then(|| lead(about, cx));
        std::iter::once(lead(category, cx)).chain(about).collect()
    }
    fn draw_preview(&self, cx: &mut Context<Self>) -> Div {
        let paint = cx.paint();
        let version = self.preview.ready().map(|preview| {
            let version = ("version", preview.template_version.into());
            chip(
                cx.text_with("approvals.versionBadge", &[version]),
                paint.secondary_container,
                paint.on_secondary_container,
            )
        });
        let body = match &self.preview {
            Loaded::Waiting => None,
            Loaded::Failed(error) => Some(
                column()
                    .items_to_start()
                    .gap(px(8.))
                    .child(div().text_color(paint.error).child(cx.problem(error)))
                    .child(
                        small_button("preview-again")
                            .worded(cx.text("ui.retry"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.preview = Loaded::Waiting;
                                this.look_ahead(cx);
                                cx.notify();
                            }))
                            .named("retry"),
                    ),
            ),
            Loaded::Ready(preview) => Some(preview::draw(preview, cx)),
        };
        // The line runs in the room over the title, so that nothing moves while one writes.
        let waits = !self.current && !matches!(self.preview, Loaded::Failed(_));
        let waits = waits.then(|| {
            let line = div().absolute().top_0().starts_at(px(12.)).ends_at(px(12.));
            line.h(px(3.)).child(waiting(cx))
        });
        column()
            .relative()
            .gap(px(12.))
            .px(px(18.))
            .py(px(16.))
            .rounded(px(8.))
            .bg(paint.surface_tonal)
            .children(waits)
            .child(
                row()
                    .justify_between()
                    .gap(px(10.))
                    .child(
                        row()
                            .gap(px(6.))
                            .child(symbol("admin_panel_settings").size(px(16.)).flex_none())
                            .child(box_title(cx.text("approvals.preview.title"))),
                    )
                    .children(version),
            )
            .children(body)
            .named("preview")
    }
}

impl Paper {
    /// Whether the request can be sent. A form with gaps can be: that shows where they are. A way that cannot be found
    /// stops it.
    fn is_ready(&self, cx: &App) -> bool {
        let covered = self.cover.as_ref();
        let whole = covered.is_none_or(|cover| cover.read(cx).is_whole(cx));
        let stopped = self
            .preview
            .ready()
            .is_none_or(|preview| stops(preview).next().is_some());
        !self.busy && whole && self.current && !stopped
    }
    /// What is written, from the title to the note.
    fn draw_form(&self, cx: &mut Context<Self>) -> Div {
        let again = matches!(self.of, Of::Again(_));
        let title = div()
            .relative()
            .child(input(&self.title, cx).off(self.busy, cx))
            .named("request-title");
        let copy = (!again).then(|| {
            let people = self.copying.then(|| {
                div()
                    .relative()
                    .child(self.copy_to.clone())
                    .named("copy-to")
            });
            let words = cx.text("approvals.new.copyTo");
            let ink = cx.paint().primary;
            let fold = unfolds("fold-copy-to", None, words, self.copying, ink, cx)
                .on_click(cx.listener(|this, _, _, cx| {
                    this.copying = !this.copying;
                    cx.notify();
                }))
                .named("fold copy-to");
            column()
                .gap(px(5.))
                .child(row().child(fold))
                .children(people)
        });
        let note = again.then(|| {
            let note = div()
                .relative()
                .child(input(&self.note, cx).off(self.busy, cx))
                .named("resubmit-note");
            field(cx.text("approvals.detail.resubmitNote"), note, cx)
        });
        // A request of a project rests on what the project links.
        let materials = self.project.is_none().then(|| {
            let heading = cx.text("approvals.materials.heading");
            let heading = div().font_weight(ows_ui::MEDIUM).says(heading);
            column()
                .gap(px(8.))
                .child(heading)
                .child(self.materials.clone())
        });
        column()
            .gap(px(12.))
            .child(field(cx.text("approvals.new.customTitle"), title, cx))
            .child(self.form.clone())
            .children(self.cover.clone())
            .children(self.project.clone())
            .children(materials)
            .children(copy)
            .children(note)
    }
    fn draw_send(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let ready = self.is_ready(cx);
        let word = match &self.of {
            Of::New(_) => "approvals.action.submit",
            Of::Again(_) => "approvals.action.resubmit",
        };
        button("send")
            .primary()
            .label(cx.text(word))
            .loading(self.busy)
            .waits(!ready, cx)
            .on_click(cx.listener(|this, _, window, cx| this.send(window, cx)))
            // A walk presses it when it can be pressed: the route is worked out on the server first.
            .named(if ready { "send" } else { "send-waits" })
    }
    fn draw_leave(&self, cx: &mut Context<Self>) -> Button {
        bare(button("cancel-paper"), cx)
            .label(cx.text("approvals.action.cancel"))
            .disabled(self.busy)
            .on_click(cx.listener(|_, _, _, cx| cx.emit(Said::Left)))
    }

    /// A request that goes out again is written in a box over what it said before. Its way is the one below it, so only
    /// what stops it is said here.
    fn draw_again(&self, cx: &mut Context<Self>) -> Div {
        let trouble: Vec<_> = match &self.preview {
            Loaded::Ready(preview) => stops(preview).cloned().collect(),
            _ => vec![],
        };
        let error = cx.paint().error;
        let trouble = trouble
            .into_iter()
            .map(|words| div().text_color(error).says(words));
        let unread = match &self.preview {
            Loaded::Failed(error) => Some(cx.problem(error)),
            _ => None,
        };
        let unread = unread.map(|words| {
            row()
                .gap(px(8.))
                .child(div().min_w_0().text_color(error).says(words))
                .child(
                    small_button("preview-again")
                        .worded(cx.text("ui.retry"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.preview = Loaded::Waiting;
                            this.look_ahead(cx);
                            cx.notify();
                        }))
                        .named("retry"),
                )
        });
        boxed(cx)
            .relative()
            .child(box_title(cx.text("approvals.detail.resubmitHeading")))
            .child(self.draw_form(cx))
            .children(trouble)
            .children(unread)
            .child(
                row()
                    .gap(px(8.))
                    .child(self.draw_send(cx))
                    .child(self.draw_leave(cx).named("cancel-paper")),
            )
            .named("paper")
    }

    /// What sends a new request, and what leaves it.
    pub fn draw_ends(&self, ends: Div, cx: &mut Context<Self>) -> Div {
        // Where the way stands below the form, a button leads to it.
        let jump = icon_button(
            "to-preview",
            "admin_panel_settings",
            cx.text("approvals.preview.title"),
        )
        .on_click(cx.listener(|this, _, window, cx| this.way.scroll_to(window, cx)));
        ends.children(self.narrow.then(|| {
            let room = div().flex_1();
            room.child(row().child(jump.named("to-preview")))
        }))
        .child(self.draw_leave(cx).named("cancel-paper"))
        .child(self.draw_send(cx))
    }
    /// A new request: what is written at the left, and at the right its way, which stays in sight. `top` stands over
    /// what is written and scrolls with it.
    pub fn draw_new(
        &mut self,
        top: Div,
        most: Pixels,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let width = ows_ui::frame::inner(window).size.width;
        self.narrow = width <= px(NARROW);
        let written = column()
            .gap(px(12.))
            .child(top)
            .children(self.draw_kept(cx))
            .children(self.draw_about(cx))
            .child(self.draw_form(cx));
        let way = self.draw_preview(cx);
        let (written, way) = if self.narrow {
            let anchor = Some(self.way.clone());
            let way = div().id("way").anchor_scroll(anchor).child(way);
            (written.gap(px(24.)).child(way), None)
        } else {
            let way = div()
                .id("way")
                .w(relative(0.4))
                .min_w(px(280.))
                .flex_none()
                .max_h(most)
                .overflow_y_scroll()
                .child(way);
            (written, Some(way))
        };
        let form = div()
            .relative()
            .flex_1()
            .min_w_0()
            .child(
                div()
                    .id("written")
                    .max_h(most)
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    // What has the focus has a ring, which goes out over the edge, and the scrollbar a place beside it.
                    .ps(px(3.))
                    .pe(px(12.))
                    .child(written),
            )
            .vertical_scrollbar(&self.scroll)
            .named("paper");
        row()
            .items_start()
            .ms(px(-3.))
            .gap(px(12.))
            .child(form)
            .children(way)
    }
}

/// What stops a request and stands at none of its fields.
fn stops(preview: &Preview) -> impl Iterator<Item = &String> {
    preview.blocking_errors.iter().filter(|message| {
        let fields = &preview.field_errors;
        !fields.iter().any(|error| error.message == **message)
    })
}

impl Render for Paper {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        match &self.of {
            // The dialog draws it, with what is chosen before it.
            Of::New(_) => div(),
            Of::Again(_) => self.draw_again(cx),
        }
    }
}
