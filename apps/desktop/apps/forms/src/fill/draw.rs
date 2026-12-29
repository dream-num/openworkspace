//! What a respondent sees: the cards of a section one under the other, and what is said once the answers are sent. The
//! measures are the page's, `forms.css`.

use super::{CHALLENGE, Control, Fill};
use crate::{
    engine::{self, Step},
    model::{Asked, Block, GradeStatus, Question, Section, Submitted, Theme},
    responses::look::paler,
    said::{self, Item, Role},
    soft::{lines, soft},
};
use gpui::{
    AnyElement, App, ClickEvent, Context, Div, FontWeight, Hsla, IntoElement, Pixels, Render,
    Role as Aria, SharedString, Stateful, Window, div, prelude::*, px, relative,
};
use gpui_component::{
    button::{Button, ButtonCustomVariant, ButtonVariants},
    scroll::ScrollableElement,
};
use ows_ui::{
    CallError, Loaded, Named, Paints, Route, Sides, Words,
    parts::{
        Worded, button, column, failed, glyph, input, measured, resting, row, small_button, symbol,
        waiting,
    },
};
use std::{collections::HashMap, mem};

/// The names under which the first card and the last line have the focus.
pub(super) const TOP: &str = " top";
const FOOT: &str = " foot";
/// The most room a card takes, as on the page: 770 with 16 on each side.
const WIDE: f32 = 738.;
/// Under this the cards have less room inside.
const NARROW: f32 = 720.;
/// How round a card is, and what is inside of its line.
const ROUND: f32 = 12.;
const INSIDE: f32 = 11.;
/// The space under what is said of a title.
const UNDER: f32 = 12.;

/// The cards of a section with the place of each that something leads to.
#[derive(Default)]
struct Cards {
    all: Vec<AnyElement>,
    places: HashMap<String, usize>,
}
impl Cards {
    fn put(&mut self, name: Option<&str>, card: impl IntoElement) {
        if let Some(name) = name {
            self.places.insert(name.to_owned(), self.all.len());
        }
        let card = div().w_full().max_w(px(WIDE)).flex_none().child(card);
        self.all.push(card.into_any_element());
    }
}

/// A line over or among the cards that says something about all of them.
fn band(icon: Option<&str>, text: impl Into<SharedString>, look: (Hsla, Hsla), line: Hsla) -> Div {
    let (ground, ink) = look;
    row()
        .items_start()
        .gap(px(8.))
        .px(px(16.))
        .py(px(12.))
        .rounded(px(8.))
        .border_1()
        .border_color(line)
        .bg(ground)
        .text_color(ink)
        .text_size(px(13.))
        .line_height(px(19.))
        .children(icon.map(|icon| symbol(icon).size(px(16.)).mt(px(1.5)).flex_none()))
        .child(div().flex_1().min_w_0().says(text.into()))
}
/// The same for what is wrong.
fn alert(text: impl Into<SharedString>, cx: &App) -> Div {
    let paint = cx.paint();
    let look = (paint.error_container, paint.on_error_container);
    band(Some("error"), text, look, paint.error.opacity(0.35))
}

/// A button in the form's own color.
fn main_button(button: Button, theme: &Theme, cx: &App) -> Button {
    let accent = said::accent(theme);
    let ink = said::ink_on(accent);
    let look = ButtonCustomVariant::new(cx)
        .color(accent)
        .foreground(ink)
        .hover(accent.opacity(0.9))
        .active(accent.opacity(0.8));
    button.custom(look).bg(accent).text_color(ink)
}

impl Fill {
    fn is_narrow(&self) -> bool {
        self.wide < px(NARROW)
    }
    fn inside(&self, part: Div) -> Div {
        if self.is_narrow() {
            part.p(px(16.))
        } else {
            part.px(px(24.)).py(px(22.))
        }
    }
    fn card(&self, cx: &App) -> Div {
        let paint = cx.paint();
        div()
            .relative()
            .w_full()
            .rounded(px(ROUND))
            .border_1()
            .border_color(paint.outline_variant)
            .bg(paint.surface)
            .shadow(resting())
    }
    /// A card with a stripe of the form's color along its top. Where a tab stands on its left corner that is none.
    fn striped(&self, high: f32, square: bool, theme: &Theme, content: Div, cx: &App) -> Div {
        let paint = cx.paint();
        // The stripe goes on under the content, so that it has the round corners of the card.
        let stripe = div()
            .absolute()
            .top(px(-1.))
            .starts_at(px(-1.))
            .ends_at(px(-1.))
            .h(px(2. * ROUND))
            .rounded_t(px(ROUND))
            .bg(said::accent(theme));
        let content = self
            .inside(content)
            .relative()
            .mt(px(high - 1.))
            .rounded_b(px(INSIDE))
            .rounded_t(px((ROUND - high).max(1.)))
            .bg(paint.surface);
        let square = |part: Div| match square {
            true => part.rounded_ts(px(0.)),
            false => part,
        };
        square(self.card(cx))
            .child(square(stripe))
            .child(square(content))
    }

    /// Where the form cannot be opened: it is closed to this person, or gone.
    fn draw_none(&self, text: &str, signs_in: bool, cx: &mut Context<Self>) -> AnyElement {
        let theme = Theme::default();
        let title = cx.text(if signs_in {
            "forms.public.signInRequiredTitle"
        } else {
            "forms.public.unavailableTitle"
        });
        let sign_in = signs_in.then(|| {
            let button = button("sign-in").worded(cx.text("forms.public.signInAction"));
            let button = main_button(button, &theme, cx).on_click(|_, window, cx| {
                ows_ui::open(Route::of(["forms"]), window, cx);
            });
            row().relative().child(button.named("sign-in"))
        });
        let content = column()
            .gap(px(10.))
            .child(said::lettered(div(), &theme, Role::Header, 28.).says(title))
            .child(alert(text.to_owned(), cx).relative().named("form-none"))
            .children(sign_in);
        let mut cards = Cards::default();
        cards.put(None, self.striped(10., false, &theme, content, cx));
        self.lay(cards, &theme, cx)
    }

    /// The cards on the form's ground, in the middle, with what scrolls them.
    fn lay(&self, cards: Cards, theme: &Theme, cx: &App) -> AnyElement {
        let list = column()
            .id("fill")
            .size_full()
            .items_center()
            .gap(px(14.))
            .px(px(16.))
            .pt(px(20.))
            .pb(px(64.))
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .children(cards.all);
        let whole = div()
            .relative()
            .size_full()
            .bg(said::ground(theme, cx))
            .text_color(cx.paint().on_surface)
            .child(list);
        said::dressed(whole, theme)
            .vertical_scrollbar(&self.scroll)
            .into_any_element()
    }

    // -------------------------------------------------------------------------------------------- the cards

    fn draw_title(
        &self,
        form: &Asked,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> (Option<AnyElement>, Div) {
        let paint = cx.paint();
        let theme = &form.theme;
        let copy = theme.header.clone().unwrap_or_default();
        let artwork = said::header(theme, window, cx);
        let title = said::lettered(div(), theme, Role::Header, 28.)
            .font_weight(ows_ui::MEDIUM)
            .child(said::text(
                "form-title",
                &form.title,
                copy.title_format.as_deref(),
                cx,
            ));
        let lead = (!form.description.is_empty()).then(|| {
            said::lettered(div(), theme, Role::Body, 14.)
                .pb(px(UNDER))
                .text_color(paint.on_surface_variant)
                .child(said::text(
                    "form-lead",
                    &form.description,
                    copy.description_format.as_deref(),
                    cx,
                ))
        });
        let needs = form.questions.iter().any(|one| one.required) || self.email(form, cx).is_some();
        let legend = needs.then(|| {
            div()
                .text_size(px(12.))
                .line_height(px(15.))
                .text_color(paint.error)
                .says(cx.text("forms.runner.requiredLegend"))
        });
        let made = form.ai_disclosure.as_ref();
        let made = made.is_some_and(|made| made["containsAiGenerated"] == true);
        let made = made.then(|| {
            let look = (paint.secondary_container, paint.on_secondary_container);
            band(
                None,
                cx.text("forms.aiDisclosure.banner"),
                look,
                paint.primary.opacity(0.25),
            )
            .font_weight(ows_ui::MEDIUM)
        });
        let unnamed = form.anonymous_internal.then(|| {
            let look = (paint.primary_container, paint.on_primary_container);
            let line = paint.primary.opacity(0.25);
            band(None, cx.text("forms.runner.anonymousBanner"), look, line)
        });
        let closed = (!form.accepting_responses).then(|| {
            alert(cx.text("forms.runner.closedBanner"), cx)
                .relative()
                .named("form-closed")
        });
        let content = column()
            .gap(px(10.))
            .child(title)
            .children(lead)
            .children(said::attachments(copy.attachments.as_deref(), None, cx))
            .children(legend)
            .children(made)
            .children(unnamed)
            .children(closed);
        let focus = self.focus_of(TOP, cx).tab_index(0).tab_stop(false);
        let card = self.striped(10., false, theme, content, cx);
        (artwork, card.track_focus(&focus).named("form-title"))
    }

    fn draw_section(
        &self,
        section: &Section,
        at: usize,
        count: usize,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> Div {
        let tab = (count > 1).then(|| {
            let given = [
                ("current", (at + 1).to_string().into()),
                ("total", count.to_string().into()),
            ];
            let words = cx.text_with("forms.builder.sectionIndex", &given);
            row().child(said::tab(words, false, theme))
        });
        let content = self.draw_words(
            &format!("section {}", section.id),
            (19., ows_ui::MEDIUM),
            Some(&section.title),
            section.title_format.as_deref(),
            section.description.as_deref(),
            section.description_format.as_deref(),
            theme,
            cx,
        );
        let files = said::attachments(section.attachments.as_deref(), None, cx);
        let card = self.striped(3., count > 1, theme, content.children(files), cx);
        column().children(tab).child(card)
    }
    /// A title and what is under it, as a section and a block have them.
    #[allow(clippy::too_many_arguments)]
    fn draw_words(
        &self,
        id: &str,
        (size, weight): (f32, FontWeight),
        title: Option<&str>,
        title_format: Option<&[crate::model::Line]>,
        lead: Option<&str>,
        lead_format: Option<&[crate::model::Line]>,
        theme: &Theme,
        cx: &App,
    ) -> Div {
        let title = title.filter(|title| !title.is_empty()).map(|title| {
            said::lettered(div(), theme, Role::Header, size)
                .pb(px(4.))
                .font_weight(weight)
                .child(said::text(format!("{id} title"), title, title_format, cx))
        });
        let lead = lead.filter(|lead| !lead.is_empty()).map(|lead| {
            said::lettered(div(), theme, Role::Body, 14.)
                .pb(px(UNDER))
                .text_color(cx.paint().on_surface_variant)
                .child(said::text(format!("{id} lead"), lead, lead_format, cx))
        });
        column().children(title).children(lead)
    }
    fn draw_block(
        &self,
        block: &Block,
        theme: &Theme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let id = format!("block {}", block.id);
        let words = self.draw_words(
            &id,
            (17., FontWeight::BOLD),
            block.title.as_deref(),
            block.title_format.as_deref(),
            block.description.as_deref(),
            block.description_format.as_deref(),
            theme,
            cx,
        );
        let files = said::attachments(block.attachments.as_deref(), None, cx);
        let media = said::media(id, block, window, cx);
        let content = self.inside(words.children(files).children(media));
        self.card(cx).child(content)
    }

    fn draw_question(
        &self,
        question: &Question,
        form: &Asked,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let paint = cx.paint();
        let theme = &form.theme;
        let id = &question.id;
        let points = question.quiz.as_ref().map_or(0., |quiz| quiz.points);
        let points = (form.show_point_values && points > 0.).then(|| {
            let given = [("points", engine::said(points).into())];
            super::kinds::badge(cx.text_with("forms.quiz.pointsBadge", &given), cx)
        });
        let title = said::lettered(div(), theme, Role::Question, 15.)
            .flex_1()
            .min_w_0()
            .font_weight(ows_ui::MEDIUM);
        let words = format!("{id} title");
        let format = question.title_format.as_deref();
        let title = title.child(if question.required {
            said::required(words, &question.title, format, cx)
        } else {
            said::text(words, &question.title, format, cx)
        });
        let lead = question.description.as_deref().unwrap_or_default();
        let lead = (!lead.is_empty()).then(|| {
            let format = question.description_format.as_deref();
            said::lettered(div(), theme, Role::Body, 14.)
                .text_color(paint.on_surface_variant)
                .child(said::text(format!("{id} lead"), lead, format, cx))
        });
        let picture = question.image.as_ref();
        let picture = picture.and_then(|picture| said::picture(picture, None, window, cx));
        let wrong = self.draw_issues(id, &question.title, cx);
        let is_wrong = wrong.is_some();
        let answer = self.draw_answer(question, form, window, cx);
        // Only a lead has the higher lines of a text.
        let answer = said::lettered(div(), theme, Role::Body, 14.)
            .line_height(lines(cx))
            .child(answer);
        let content = column()
            .gap(px(if lead.is_some() { 12. } else { 10. }))
            .child(
                column()
                    .gap(px(10.))
                    .child(
                        row()
                            .items_start()
                            .gap(px(10.))
                            .child(title)
                            .children(points),
                    )
                    .children(lead),
            )
            .children(said::attachments(question.attachments.as_deref(), None, cx))
            .children(picture)
            .child(answer)
            .children(wrong);
        let focus = self.focus_of(id, cx).tab_index(0).tab_stop(false);
        let here = focus.contains_focused(window, cx);
        let side = here.then(|| {
            div()
                .absolute()
                .top(px(-1.))
                .bottom(px(-1.))
                .starts_at(px(-1.))
                .w(px(2. * ROUND))
                .rounded_s(px(ROUND))
                .bg(said::accent(theme))
        });
        self.card(cx)
            .id(SharedString::from(format!("card {id}")))
            .role(Aria::Group)
            .aria_label(question.title.clone())
            .track_focus(&focus)
            .when(is_wrong, |card| card.border_color(paint.error))
            .children(side)
            .child(
                self.inside(content)
                    .relative()
                    .ms(px(4.))
                    .rounded_e(px(INSIDE))
                    .rounded_s(px(7.))
                    .bg(paint.surface),
            )
            .named(format!("question {}", question.title))
    }
    /// What is wrong with an answer, under it.
    fn draw_issues(&self, id: &str, title: &str, cx: &App) -> Option<Div> {
        let paint = cx.paint();
        let issues = self.issues.iter().filter(|issue| issue.question == id);
        let issues: Vec<_> = issues.map(|issue| div().child(issue.text(cx))).collect();
        (!issues.is_empty()).then(|| {
            row()
                .relative()
                .items_start()
                .gap(px(8.))
                .text_size(px(12.))
                .line_height(px(18.))
                .text_color(paint.error)
                .child(symbol("error").size(px(18.)).flex_none())
                .child(column().flex_1().min_w_0().children(issues))
                .named(format!("wrong {title}"))
        })
    }

    // -------------------------------------------------------------------------------------------- the last lines

    fn draw_riddle(&self, cx: &mut Context<Self>) -> Option<Div> {
        let asked = self.challenge.as_ref()?;
        let Some(Control::Line(state)) = self.controls.get(CHALLENGE) else {
            return None;
        };
        let paint = cx.paint();
        let name = cx.text("forms.runner.challengeAnswerLabel");
        Some(
            column()
                .relative()
                .gap(px(8.))
                .px(px(16.))
                .py(px(14.))
                .rounded(px(ROUND))
                .border_1()
                .border_color(paint.warning)
                .bg(paint.warning_container)
                .text_color(paint.on_warning_container)
                .text_size(px(14.))
                .child(
                    div()
                        .font_weight(FontWeight::BOLD)
                        .says(cx.text("forms.runner.challengeHeading")),
                )
                .child(asked.prompt.clone())
                .child(
                    div()
                        .relative()
                        .child(soft(input(state, cx), cx).aria_label(name.clone()))
                        .named("challenge"),
                )
                .children(self.draw_issues(CHALLENGE, &name, cx)),
        )
    }

    fn draw_foot(&self, form: &Asked, count: usize, cx: &mut Context<Self>) -> Div {
        let paint = cx.paint();
        let theme = &form.theme;
        let at = self.stack.last().copied().unwrap_or_default();
        let back = (self.stack.len() > 1).then(|| {
            soft(button("section-back"), cx)
                .icon(glyph("chevron_left"))
                .worded(cx.text("forms.runner.previousSection"))
                .on_click(cx.listener(|this, _, window, cx| this.go_back(window, cx)))
                .named("section-back")
        });
        let next = if let Step::To(_) = self.next_step(form) {
            let next = button("next")
                .worded(cx.text("forms.runner.nextSection"))
                .child(symbol("chevron_right").size(px(16.)))
                .on_click(cx.listener(|this, _, window, cx| this.go_on(window, cx)));
            main_button(next, theme, cx).named("next")
        } else {
            let words = if self.sending {
                "forms.runner.submitting"
            } else {
                "forms.runner.submit"
            };
            let send = button("submit")
                .child(symbol("send").size(px(16.)))
                .worded(cx.text(words))
                .on_click(cx.listener(|this, _, window, cx| this.submit(window, cx)));
            let waits = self.sending || !form.accepting_responses || !self.going.is_empty();
            paler(main_button(send, theme, cx), waits, said::accent(theme)).named("submit")
        };
        let passed = (count > 1).then(|| {
            let share = (at + 1) as f32 / count as f32;
            let given = [
                ("current", (at + 1).to_string().into()),
                ("total", count.to_string().into()),
            ];
            let words = cx.text_with("forms.runner.pageProgress", &given);
            let track = div()
                .id("progress")
                .role(Aria::ProgressIndicator)
                .aria_label(words.clone())
                .w(px(140.))
                .h(px(8.))
                .rounded_full()
                .bg(paint.outline_variant)
                .child(
                    div()
                        .h_full()
                        .w(relative(share.min(1.)))
                        .rounded_full()
                        .bg(said::accent(theme)),
                );
            row()
                .gap(px(10.))
                .text_size(px(12.))
                .text_color(paint.on_surface_variant)
                .child(track)
                .says(words)
        });
        let clear = small_button("clear")
            .ghost()
            .text_color(paint.on_surface_variant)
            .worded(cx.text("forms.runner.clearForm"))
            .on_click(cx.listener(|this, _, window, cx| this.clear(window, cx)))
            .named("clear");
        row()
            .flex_wrap()
            .justify_between()
            .gap(px(10.))
            .track_focus(&self.focus_of(FOOT, cx).tab_index(0).tab_stop(false))
            .child(row().relative().gap(px(10.)).children(back).child(next))
            .children(passed)
            .child(div().relative().child(clear))
    }

    // -------------------------------------------------------------------------------------------- when it is sent

    fn draw_sent(
        &self,
        form: &Asked,
        sent: &Submitted,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let paint = cx.paint();
        let theme = &form.theme;
        let copy = theme.header.clone().unwrap_or_default();
        let title = said::lettered(div(), theme, Role::Header, 24.)
            .font_weight(FontWeight::BOLD)
            .child(said::text(
                "form-title",
                &form.title,
                copy.title_format.as_deref(),
                cx,
            ));
        let look = (paint.success_container, paint.on_success_container);
        let done = band(
            Some("check"),
            sent.confirmation_message.clone(),
            look,
            paint.success.opacity(0.35),
        );
        let of = &sent.response;
        let released = form.quiz_enabled && of.grade_status == GradeStatus::Released;
        let score = of.score_earned.filter(|_| released).map(|earned| {
            let given = [
                ("earned", engine::said(earned).into()),
                (
                    "possible",
                    engine::said(of.score_possible.unwrap_or_default()).into(),
                ),
            ];
            let each = of.question_grades.iter().flatten().map(|grade| {
                let points = format!(
                    "{} / {}",
                    engine::said(grade.points_earned),
                    engine::said(grade.points_possible)
                );
                let feedback = grade.feedback.as_deref().filter(|text| !text.is_empty());
                let line =
                    feedback.map_or(points.clone(), |text| format!("{points} \u{2014} {text}"));
                div().text_size(px(13.)).says(line)
            });
            let each: Vec<_> = each.collect();
            column()
                .relative()
                .gap(px(8.))
                .px(px(24.))
                .py(px(22.))
                .rounded(px(ROUND))
                .border_1()
                .border_color(paint.outline_variant)
                .bg(paint.surface_tonal)
                .child(
                    div()
                        .font_weight(FontWeight::BOLD)
                        .says(cx.text_with("forms.runner.scoreSummary", &given)),
                )
                .children(each)
                .named("score")
        });
        let waits = (form.quiz_enabled && !released).then(|| {
            div()
                .relative()
                .pb(px(UNDER))
                .text_size(px(14.))
                .line_height(px(20.))
                .text_color(paint.on_surface_variant)
                .says(cx.text("forms.runner.gradePending"))
                .named("grade-pending")
        });
        let another = sent.show_submit_another.then(|| {
            let another = button("another")
                .worded(cx.text("forms.runner.submitAnother"))
                .on_click(cx.listener(|this, _, window, cx| this.begin_another(window, cx)));
            main_button(another, theme, cx).named("another")
        });
        let edit = (sent.allow_edit_after_submit && self.token.is_none()).then(|| {
            soft(button("edit-answers"), cx)
                .worded(cx.text("forms.runner.editResponse"))
                .on_click(cx.listener(|this, _, window, cx| this.edit_again(window, cx)))
                .named("edit-answers")
        });
        let content = column()
            .gap(px(10.))
            .child(title)
            .child(done.relative().named("sent"))
            .children(score)
            .children(waits)
            .child(
                row()
                    .relative()
                    .flex_wrap()
                    .gap(px(10.))
                    .children(another)
                    .children(edit),
            );
        let focus = self.focus_of(TOP, cx).tab_index(0).tab_stop(false);
        let mut cards = Cards::default();
        if let Some(artwork) = said::header(theme, window, cx) {
            cards.put(None, artwork);
        }
        let card = self.striped(10., false, theme, content, cx);
        cards.put(None, card.track_focus(&focus));
        self.lay(cards, theme, cx)
    }

    fn draw_form(
        &mut self,
        form: &Asked,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ordered = engine::in_order(&form.sections);
        let (at, section) = self.open(&ordered);
        let mut cards = Cards::default();
        let (artwork, title) = self.draw_title(form, window, cx);
        if let Some(artwork) = artwork {
            cards.put(None, artwork);
        }
        cards.put(Some(TOP), title);
        if let Some(email) = self.email(form, cx).filter(|_| at == 0) {
            cards.put(
                Some(&email.id),
                self.draw_question(&email, form, window, cx),
            );
        }
        if let Some(section) = section {
            if said::shows(section, ordered.len()) {
                let drawn = self.draw_section(section, at, ordered.len(), &form.theme, cx);
                cards.put(None, drawn);
            }
            let questions = engine::shown(form, section, self.seed);
            for item in said::items(&questions, section.layout_blocks.as_deref()) {
                match item {
                    Item::Question(question) => {
                        let drawn = self.draw_question(question, form, window, cx);
                        cards.put(Some(&question.id), drawn);
                    }
                    Item::Block(block) => {
                        cards.put(None, self.draw_block(block, &form.theme, window, cx));
                    }
                }
            }
        }
        if self.next_step(form) == Step::Submit
            && let Some(riddle) = self.draw_riddle(cx)
        {
            cards.put(Some(CHALLENGE), riddle);
        }
        if let Some(problem) = &self.problem {
            let problem = alert(problem.clone(), cx).relative().named("form-problem");
            cards.put(None, problem);
        }
        cards.put(Some(FOOT), self.draw_foot(form, ordered.len(), cx));
        self.follow_focus(&cards, window, cx);
        self.lay(cards, &form.theme, cx)
    }
    /// Whoever goes through the form with the keyboard sees where they are, and what an error leads to is seen.
    fn follow_focus(&mut self, cards: &Cards, window: &Window, cx: &App) {
        let here = |name: &String| self.focus_of(name, cx).contains_focused(window, cx);
        let stands = cards.places.iter().find(|(name, _)| here(name));
        let stands = stands.map(|(_, at)| *at);
        let wanted = self.wanted.take();
        let wanted = wanted.and_then(|name| cards.places.get(&name).copied());
        if let Some(at) = wanted {
            self.scroll.scroll_to_item(at);
        } else if stands != self.stood
            && window.last_input_was_keyboard()
            && let Some(at) = stands
        {
            self.scroll.scroll_to_item(at);
        }
        self.stood = wanted.or(stands);
    }
}

impl Render for Fill {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if mem::take(&mut self.stale) {
            self.read(window, cx);
        }
        let content = match &self.form {
            Loaded::Waiting => waiting(cx).into_any_element(),
            Loaded::Failed(CallError::Refused(refused)) if self.token.is_some() => {
                let signs_in = refused.detail["reason"] == "sign_in_required";
                let text = refused.message.clone();
                self.draw_none(&text, signs_in, cx)
            }
            Loaded::Failed(error) => {
                let again =
                    cx.listener(|this, _: &ClickEvent, window, cx| this.try_again(window, cx));
                failed(error, again, cx).into_any_element()
            }
            Loaded::Ready(form) => {
                let form = form.clone();
                match self.sent.clone() {
                    Some(sent) => self.draw_sent(&form, &sent, window, cx),
                    None => self.draw_form(&form, window, cx),
                }
            }
        };
        let wide = |this: &mut Self, place: gpui::Size<Pixels>, cx: &mut Context<Self>| {
            if mem::replace(&mut this.wide, place.width) != place.width {
                cx.notify();
            }
        };
        div()
            .relative()
            .size_full()
            .line_height(lines(cx))
            .child(measured(wide, cx))
            .child(content)
    }
}
