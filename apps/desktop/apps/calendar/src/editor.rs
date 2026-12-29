//! The form of an event as a card beside its place among the days, and what of it is the same everywhere.

use crate::{
    calm,
    form::{Form, Kind, Said, Stand},
    times::WORDS,
};
use gpui::{
    AnyElement, Context, KeyDownEvent, MouseButton, MouseDownEvent, Render, Role, SharedString,
    Window, div, prelude::*, px,
};
use gpui_component::scroll::ScrollableElement;
use ows_ui::{
    Named, Paints, Sides, Words,
    parts::{column, icon_button, icon_mark, row},
};

/// Where the words of the card begin: behind the icons, and within their fields.
const AT: f32 = 24. + WORDS + 8.;

impl Form {
    /// What is done here.
    pub(crate) fn says(&self, cx: &gpui::App) -> SharedString {
        cx.text(match (&self.event, self.kind) {
            (Some(_), _) => "calendar.editEvent",
            (None, Kind::Task) => "calendar.tasks.newTask",
            _ => "calendar.newEvent",
        })
    }

    /// The command key with Enter saves from every field.
    pub(crate) fn key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let key = &event.keystroke;
        if key.key == "enter" && key.modifiers.secondary(cx) {
            cx.stop_propagation();
            self.save(window, cx);
        }
    }
    pub(crate) fn draw_close(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        icon_button("close-form", "close", cx.text("calendar.close"))
            .on_click(cx.listener(|_, _, _, cx| cx.emit(Said::Closed)))
            .named("close-form")
    }
    /// What a to-do has besides its title and its time.
    pub(crate) fn draw_todo(&self, cx: &mut Context<Self>) -> gpui::Div {
        let list = (!self.lists.is_empty()).then(|| self.draw_list(cx));
        column()
            .gap(px(10.))
            .child(self.draw_words(cx))
            .children(list)
    }

    fn draw_card(&mut self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        // The head and the foot stay, and what is between them scrolls where the window is low.
        let most = ows_ui::frame::inner(window).size.height - px(140.);
        let task = self.kind == Kind::Task;
        let decline = self.draw_decline(window, cx);
        let over = column()
            .ps(px(WORDS + 8.))
            .pb(px(3.))
            .child(self.draw_title(window, cx))
            .child(self.draw_kinds(cx).mt(px(10.)))
            .children(decline.map(|decline| decline.mt(px(8.))));
        let body = column()
            .gap(px(10.))
            .pt(px(16.))
            .ps(px(AT - WORDS - 8.))
            .pe(px(16.))
            .pb(px(12.))
            .child(over)
            .child(self.draw_times(cx));
        let body = if task {
            body.child(self.draw_todo(cx))
        } else {
            let files = (!self.files.is_empty()).then(|| self.draw_files(cx));
            let settings = self.settings_open.then(|| self.draw_settings(window, cx));
            body.child(self.draw_guests(window, cx))
                .children(self.draw_meet(cx))
                .child(self.draw_location(window, cx))
                .child(self.draw_words(cx))
                .children(files.flatten())
                .child(self.draw_settings_line(cx))
                .children(settings)
        };
        let body = body.children(self.draw_problem(cx));
        let foot = row()
            .flex_none()
            .justify_to_end()
            .gap(px(8.))
            .px(px(16.))
            .pt(px(15.))
            .pb(px(16.))
            .children((!task).then(|| {
                calm::act("more-options", cx.text("calendar.moreOptions"), cx)
                    .on_click(cx.listener(|this, _, window, cx| this.go_full(window, cx)))
                    .named("more-options")
            }))
            .child(self.draw_save(cx));
        let dock = cx.text(if self.finding {
            "calendar.undock"
        } else {
            "calendar.dock"
        });
        let ink = cx.paint().on_surface_variant;
        // The page draws two short lines, which are none of the icons.
        let sign = || div().w(px(14.)).h(px(1.5)).bg(ink.opacity(0.75));
        let sign = column().gap(px(2.)).child(sign()).child(sign());
        let dock = icon_mark("dock", sign, dock)
            .on_click(cx.listener(|this, _, window, cx| {
                this.find_time(!this.finding, window, cx);
            }))
            .named("dock");
        // The card is moved by its head, and not by the buttons in it.
        let press = |button: AnyElement| {
            div()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(button)
        };
        let hover = cx.paint().surface_container_highest;
        let head = row()
            .id("head")
            .relative()
            .flex_none()
            .h(px(42.))
            .pt(px(6.))
            .ps(px(15.))
            .pe(px(16.))
            .rounded_ts(px(28.))
            .when(!self.finding || task, |head| head.rounded_te(px(28.)))
            .cursor_move()
            .hover(|head| head.bg(hover))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|_, event: &MouseDownEvent, _, cx| cx.emit(Said::Held(event.position))),
            )
            .children((!task).then(|| press(dock.into_any_element())))
            .child(div().flex_1())
            .child(press(self.draw_close(cx).into_any_element()))
            .named("card-head");
        let form = column()
            .flex_1()
            .min_w_0()
            .child(head)
            .child(
                div()
                    .relative()
                    .child(
                        div()
                            .id("form-body")
                            .max_h(most)
                            .overflow_y_scroll()
                            .track_scroll(&self.scroll)
                            .child(body),
                    )
                    .vertical_scrollbar(&self.scroll),
            )
            .child(foot);
        let lanes = (self.finding && !task).then(|| {
            column()
                .w(px(420.))
                .h((most + px(60.)).min(px(620.)))
                .flex_none()
                .p(px(12.))
                .border_s_1()
                .border_color(cx.paint().outline_variant)
                .child(self.draw_finding(cx))
        });
        row()
            .w_full()
            .items_start()
            .child(form)
            .children(lanes)
            .into_any_element()
    }
}

impl Render for Form {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let body = match self.stand {
            Stand::Beside => self.draw_card(window, cx),
            Stand::Middle => self.draw_middle(window, cx).into_any_element(),
            Stand::Page => self.draw_page(window, cx).into_any_element(),
        };
        let label = self.says(cx);
        // The card and the dialog have their own ground, with round corners.
        let page = self.stand == Stand::Page;
        div()
            .id("form")
            .role(Role::Form)
            .aria_label(label)
            .key_context("Form")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key))
            .relative()
            .w_full()
            .when(page, |form| form.h_full().bg(cx.paint().page))
            .text_size(px(14.))
            .line_height(px(20.))
            .child(body)
            .named("form")
    }
}
