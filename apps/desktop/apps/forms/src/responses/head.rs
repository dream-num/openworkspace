//! How many answers there are, where they are kept, whether more are taken, and what a model makes of them.

use super::{
    Responses, View,
    look::{accented, apart, badge, beside, card, note},
    value::{self, plain},
};
use gpui::{
    AnyElement, App, Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    SharedString, StatefulInteractiveElement, Styled, Window, div, prelude::FluentBuilder, px,
};
use gpui_component::{
    Disableable,
    button::{Button, ButtonVariants},
    tooltip::Tooltip,
};
use ows_ui::{
    Named, Paints, Route, Words,
    marks::star,
    parts::{Worded, column, glyph, row, small_button, switch},
    prose::Prose,
};

/// A button that says why it cannot be pressed. One that is off hears no pointer itself.
pub(super) fn hinted(name: &'static str, button: Button, hint: Option<SharedString>) -> AnyElement {
    div()
        .id(SharedString::from(format!("{name}-hint")))
        .relative()
        .flex_none()
        .when_some(hint, |held, hint| {
            held.tooltip(move |window, cx| Tooltip::new(hint.clone()).build(window, cx))
        })
        .child(button.named(name))
        .into_any_element()
}

impl Responses {
    pub(super) fn draw_head(&self, cx: &mut Context<Self>) -> AnyElement {
        let small = self.small();
        card(small, cx)
            .child(self.draw_count(cx))
            .child(self.draw_views(cx))
            .child(note(
                "info",
                cx.text("forms.responses.smartTableOneWayHint"),
                cx,
            ))
            .into_any_element()
    }

    fn draw_count(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let form = self.form(cx);
        let summary = self.summary.ready();
        let count = summary.map_or(self.held.read(cx).count.unwrap_or(0), |all| {
            all.total_responses as usize
        });
        let scores = summary.and_then(|all| all.quiz_summary.as_ref());
        let scores = scores.filter(|_| form.quiz_config.enabled).map(|scores| {
            let score = plain(scores.average_score);
            let said = cx.text_with("forms.responses.avgScore", &[("score", score.into())]);
            badge(None, said, cx)
        });
        let heading = div()
            .relative()
            .text_size(px(22.))
            .line_height(px(30.))
            .font_weight(ows_ui::MEDIUM)
            .child(cx.text_with("forms.responses.countHeading", &[("count", count.into())]))
            .named("answers-count");
        let to = |name: &'static str, icon: &str, words: &str, file: &str| {
            let to = Route::of(["file", file]);
            small_button(name)
                .icon(glyph(icon))
                .worded(cx.text(words))
                .on_click(move |_, window, cx| ows_ui::open(to.clone(), window, cx))
                .named(name)
                .into_any_element()
        };
        let mut actions = vec![to(
            "open-table",
            "table",
            "forms.responses.openSmartTable",
            &form.base_file_id,
        )];
        let sheet = form.linked_sheet_file_id.as_deref();
        match sheet.filter(|id| !id.is_empty()) {
            Some(sheet) => actions.push(to(
                "open-sheet",
                "open_in_new",
                "forms.responses.openSheet",
                sheet,
            )),
            None if self.held.read(cx).can_edit => {
                let link = small_button("link-sheet")
                    .icon(glyph("table"))
                    .worded(cx.text("forms.responses.linkSheet"))
                    .disabled(self.busy)
                    .on_click(cx.listener(|this, _, window, cx| this.link_sheet(window, cx)));
                actions.push(link.named("link-sheet").into_any_element());
            }
            None => {}
        }
        if self.sums_up {
            let has = value::has_words(form, self.answers());
            let words = match self.summing {
                true => "forms.builder.generating",
                false => "forms.responses.aiSummarize",
            };
            let button = small_button("sum-up")
                .child(star(16.))
                .worded(cx.text(words))
                .loading(self.summing)
                .disabled(self.busy || !has)
                .on_click(cx.listener(|this, _, window, cx| this.sum_up(window, cx)));
            let hint = (!has).then(|| cx.text("forms.responses.aiNeedsText"));
            actions.push(hinted("sum-up", button, hint));
        }
        apart()
            .w_full()
            .child(beside().child(heading).children(scores))
            .child(beside().relative().children(actions))
    }

    fn draw_views(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let accent = self.accent(cx);
        let views = View::ALL.map(|(view, name, words)| {
            let button = small_button(name)
                .when(view == View::Summary, |button| {
                    button.icon(glyph("insert_chart"))
                })
                .worded(cx.text(words));
            let button = match self.view == view {
                true => accented(button, accent, cx),
                false => button.ghost(),
            };
            let look = cx.listener(move |this, _, _: &mut Window, cx| this.look(view, cx));
            button.on_click(look).named(format!("view {name}"))
        });
        let held = self.held.read(cx);
        let (can_edit, form) = (held.can_edit, &held.form);
        let release = (self.grades(cx) && !self.answers().is_empty()).then(|| {
            small_button("release-all")
                .icon(glyph("check"))
                .worded(cx.text("forms.quiz.releaseAll"))
                .disabled(self.busy)
                .on_click(cx.listener(|this, _, window, cx| this.release_all(window, cx)))
                .named("release-all")
        });
        let accepting = can_edit.then(|| {
            let label = cx.text("forms.responses.acceptingLabel");
            let switch = switch("accepting", cx)
                .accessibility_label(label.clone())
                .checked(form.publishing.accepting_responses)
                .disabled(self.busy)
                .on_click(cx.listener(|this, on, window, cx| this.accept(*on, window, cx)));
            let switch = div().relative().child(switch).named("accepting");
            row()
                .gap(px(8.))
                .text_size(px(13.))
                .child(label)
                .child(switch)
        });
        apart()
            .w_full()
            .pt(px(10.))
            .border_t_1()
            .border_color(cx.paint().divider_soft)
            .child(beside().relative().gap(px(6.)).children(views))
            .child(beside().relative().children(release).children(accepting))
    }

    /// What a model says of what was written, and the themes it found.
    pub(super) fn draw_themes(&self, cx: &App) -> AnyElement {
        let Some((said, _)) = &self.themes else {
            return div().into_any_element();
        };
        let paint = cx.paint();
        let themes = said.themes.iter().enumerate().map(|(at, theme)| {
            let head = row()
                .w_full()
                .gap(px(10.))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_size(px(13.))
                        .line_height(px(18.))
                        .font_weight(ows_ui::MEDIUM)
                        .child(theme.theme.clone()),
                )
                .child(badge(None, plain(theme.count), cx));
            let quoted = theme.examples.iter().take(2).map(|text| {
                div()
                    .min_w_0()
                    .text_size(px(12.))
                    .line_height(px(17.))
                    .text_color(paint.on_surface_variant)
                    .child(format!("\u{201c}{text}\u{201d}"))
            });
            column()
                .id(("theme", at))
                .w_full()
                .gap(px(4.))
                .px(px(12.))
                .py(px(8.))
                .rounded(px(8.))
                .bg(paint.surface_container_low)
                .child(head)
                .child(
                    row()
                        .flex_wrap()
                        .gap(px(6.))
                        .children(quoted.collect::<Vec<_>>()),
                )
        });
        let heading = row()
            .gap(px(6.))
            .text_size(px(16.))
            .line_height(px(24.))
            .font_weight(FontWeight::BOLD)
            .child(star(16.))
            .child(cx.text("forms.responses.aiSummaryHeading"));
        card(self.small(), cx)
            .child(heading)
            .child(Prose::new("overview", said.overview.clone()))
            .child(
                column()
                    .w_full()
                    .gap(px(8.))
                    .children(themes.collect::<Vec<_>>()),
            )
            .named("themes")
            .into_any_element()
    }
}
