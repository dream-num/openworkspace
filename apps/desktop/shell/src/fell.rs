//! What the client shows first when it came back from an unexpected end: that it ended, what to do, and what it wrote
//! down. Nothing else is open behind it. What ended the client may do so again, and then this is where one is led.

use gpui::{
    ClipboardItem, Context, EventEmitter, FontWeight, Render, Role, Window, div, prelude::*, px,
};
use gpui_component::{button::ButtonVariants, scroll::ScrollableElement};
use ows_computer::reports::Report;
use ows_ui::{
    Named, Paints, Sides, Words,
    frame::window_bar,
    parts::{self, Worded, button, card, column, glyph, icon_button, row, small_button, toast},
};

use crate::report::written;

/// The person goes on. The report comes along where they want to send it.
pub struct Onward(pub Option<Report>);

pub struct Fell {
    /// None where a library ended the client, of which the system alone keeps a record.
    report: Option<Report>,
    /// They look at what was written down.
    reads: bool,
}

impl EventEmitter<Onward> for Fell {}

impl Fell {
    pub fn new(report: Option<Report>) -> Self {
        Self {
            report,
            reads: false,
        }
    }

    fn go_on(&mut self, sends: bool, cx: &mut Context<Self>) {
        let report = self.report.take();
        if !sends && let Some(report) = &report {
            report.forget();
        }
        cx.emit(Onward(report.filter(|_| sends)));
    }
}

impl Render for Fell {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let paint = cx.paint();
        let title = cx.text("shell.ended.title");
        let icon = if self.reads {
            "keyboard_arrow_up"
        } else {
            "keyboard_arrow_down"
        };
        let reads = small_button("read")
            .ghost()
            .icon(glyph(icon))
            .worded(cx.text("shell.ended.read"))
            .on_click(cx.listener(|this, _, _, cx| {
                this.reads = !this.reads;
                cx.notify();
            }));
        let shown = self.report.as_ref().filter(|_| self.reads);
        let text = shown.map(|report| {
            let words = report.text.clone();
            let copy = icon_button("copy", "content_copy", cx.text("shell.ended.copy")).on_click(
                move |_, window, cx| {
                    cx.write_to_clipboard(ClipboardItem::new_string(words.clone()));
                    toast(cx.text("shell.ended.copied"), window, cx);
                },
            );
            let copy = div().absolute().top(px(6.)).ends_at(px(10.)).child(copy);
            let written = written(report, 200., cx);
            div()
                .relative()
                .child(written)
                .child(copy.named("ended copy"))
        });
        let has_report = self.report.is_some();
        let body = card(cx)
            .w(px(520.))
            .max_w_full()
            .p(px(32.))
            .rounded(px(12.))
            .shadow(parts::lifted())
            .child(
                column()
                    .items_center()
                    .text_center()
                    .child(parts::brand(48.))
                    .child(
                        div()
                            .id("ended")
                            .role(Role::Heading)
                            .aria_level(1)
                            .aria_label(title.clone())
                            .mt(px(20.))
                            .text_size(px(24.))
                            .line_height(px(32.))
                            .font_weight(FontWeight::BOLD)
                            .says(title),
                    )
                    .child(
                        div()
                            .mt(px(8.))
                            .text_color(paint.on_surface_variant)
                            .says(cx.text("shell.ended.lead")),
                    ),
            )
            .child(
                row()
                    .relative()
                    .mt(px(24.))
                    .justify_center()
                    .gap(px(8.))
                    .children(has_report.then(|| {
                        button("send")
                            .label(cx.text("shell.ended.send"))
                            .on_click(cx.listener(|this, _, _, cx| this.go_on(true, cx)))
                            .named("ended send")
                    }))
                    .child(
                        button("go-on")
                            .primary()
                            .label(cx.text("shell.ended.goOn"))
                            .on_click(cx.listener(|this, _, _, cx| this.go_on(false, cx)))
                            .named("ended go-on"),
                    ),
            )
            .children(has_report.then(|| {
                row()
                    .relative()
                    .mt(px(16.))
                    .justify_center()
                    .child(reads.named("ended read"))
            }))
            .children(text.map(|text| text.mt(px(8.))));
        column()
            .size_full()
            .bg(paint.page)
            .text_color(paint.on_surface)
            .text_size(px(14.))
            .line_height(px(20.))
            .child(window_bar(34., paint.page, paint.on_surface))
            .child(
                row()
                    .flex_1()
                    .min_h_0()
                    .justify_center()
                    .p(px(24.))
                    .bg(paint.content)
                    .overflow_y_scrollbar()
                    .child(body),
            )
    }
}
