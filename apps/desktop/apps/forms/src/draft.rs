//! A form out of a description: a model drafts it, the person looks at it and takes it, or asks again. The page's is
//! `DraftDialog` in `FormAssistant.tsx`.

use crate::{
    builder::{preview, prompt},
    model::Question,
    soft::{pill, problem, soft},
};
use gpui::{
    AnyElement, App, AppContext, Context, Div, Entity, FontWeight, IntoElement, Render,
    SharedString, Subscription, Window, div, prelude::*, px,
};
use gpui_component::{
    Disableable, WindowExt,
    button::ButtonVariants,
    input::{InputEvent, TextareaState},
};
use ows_api::forms::{AiDraft, AiDraftInput, FormCreate, FormCreateInput};
use ows_ui::{
    Calls, MEDIUM, Named, Paints, Route, Sides, Words,
    checkbox::Checkbox,
    parts::{Waits, button, column, framed, row, small_button},
};
use serde_json::{Value, json};
use std::rc::Rc;

/// The longest description, as on the page.
const LIMIT: usize = 4000;

/// Hears what is written, and whether it is to be a quiz, for the place that asked.
type Told = Rc<dyn Fn(&str, bool, &mut Window, &mut App)>;

struct Draft {
    prompt: Entity<TextareaState>,
    quiz: bool,
    loading: bool,
    creating: bool,
    problem: Option<SharedString>,
    /// What came last, and what for.
    drafted: Option<(Value, String, bool)>,
    told: Told,
    _heard: Subscription,
}

/// Asks what the form is for. Where that is said already the model begins at once.
pub(crate) fn ask(
    words: &str,
    quiz: bool,
    told: impl Fn(&str, bool, &mut Window, &mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) {
    let draft = cx.new(|cx| Draft::new(words, quiz, Rc::new(told), window, cx));
    let field = draft.read(cx).prompt.clone();
    // The menu or the field that asked gives the focus back after this.
    window.defer(cx, move |window, cx| {
        field.update(cx, |field, cx| field.focus(window, cx));
    });
    window.open_dialog(cx, move |dialog, _, cx| {
        let of = draft.read(cx);
        let title = cx.text(match of.loading || of.drafted.is_some() {
            true => "forms.home.aiReview",
            false => "forms.ai.newForm",
        });
        let dialog = framed(dialog, title, 768.).child(draft.clone());
        if of.drafted.is_none() {
            return dialog;
        }
        let (creating, ready) = (of.creating, of.is_current(cx) && !of.loading);
        let taken = draft.clone();
        let discard = button("discard")
            .ghost()
            .label(cx.text("forms.ai.discard"))
            .disabled(creating)
            .on_click(|_, window, cx| window.close_dialog(cx));
        let take = pill(button("confirm").primary())
            .label(cx.text(match creating {
                true => "forms.home.creating",
                false => "forms.create",
            }))
            .waits(creating || !ready, cx)
            .on_click(move |_, window, cx| taken.update(cx, |this, cx| this.take(window, cx)));
        dialog.footer(
            row()
                .w_full()
                .gap(px(8.))
                .justify_to_end()
                .child(div().relative().child(discard).named("discard"))
                .child(div().relative().child(take).named("confirm")),
        )
    });
}

impl Draft {
    fn new(
        words: &str,
        quiz: bool,
        told: Told,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let hint = cx.text("forms.home.aiPromptPlaceholder");
        let prompt = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(1, 4)
                .submit_on_enter(true)
                .placeholder(hint)
                .default_value(words.to_owned())
        });
        let heard = cx.subscribe_in(
            &prompt,
            window,
            |this, field, event, window, cx| match event {
                InputEvent::Change => {
                    let typed = field.read(cx).value();
                    if let Some((end, _)) = typed.char_indices().nth(LIMIT) {
                        let short = typed[..end].to_owned();
                        field.update(cx, |field, cx| field.set_value(short, window, cx));
                    }
                    this.tell(window, cx);
                }
                InputEvent::PressEnter { shift: false, .. } => this.generate(window, cx),
                _ => {}
            },
        );
        let mut this = Self {
            prompt,
            quiz,
            loading: false,
            creating: false,
            problem: None,
            drafted: None,
            told,
            _heard: heard,
        };
        this.generate(window, cx);
        this
    }
    fn tell(&self, window: &mut Window, cx: &mut Context<Self>) {
        let (told, words) = (self.told.clone(), self.prompt.read(cx).value().to_string());
        let quiz = self.quiz;
        window.defer(cx, move |window, cx| told(&words, quiz, window, cx));
        cx.notify();
    }
    fn asked(&self, cx: &App) -> String {
        self.prompt.read(cx).value().trim().to_owned()
    }
    /// What is there is for what is written.
    fn is_current(&self, cx: &App) -> bool {
        let same = |(_, words, quiz): &(Value, String, bool)| {
            *words == self.asked(cx) && *quiz == self.quiz
        };
        self.drafted.as_ref().is_some_and(same)
    }

    fn generate(&mut self, window: &Window, cx: &mut Context<Self>) {
        let (prompt, quiz) = (self.asked(cx), self.quiz);
        if prompt.is_empty() || self.loading || self.creating {
            return;
        }
        (self.loading, self.problem) = (true, None);
        let input = AiDraftInput {
            prompt: prompt.clone(),
            quiz: Some(quiz),
            ..Default::default()
        };
        cx.call_in::<AiDraft>(window, input, move |this, answer, _, cx| {
            this.loading = false;
            match answer {
                Ok(answer) => this.drafted = Some((answer.draft, prompt, quiz)),
                Err(error) => this.problem = Some(cx.problem(&error)),
            }
            cx.notify();
        });
        cx.notify();
    }
    fn take(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let made = self.drafted.as_ref().and_then(|(draft, ..)| made_of(draft));
        let Some(input) = made.filter(|_| !self.creating && !self.loading) else {
            return;
        };
        (self.creating, self.problem) = (true, None);
        cx.call_in::<FormCreate>(window, input, |this, answer, window, cx| {
            this.creating = false;
            match answer {
                Ok(form) => {
                    (this.told)("", false, window, cx);
                    window.close_dialog(cx);
                    ows_ui::open(Route::of(["forms", &form.id]), window, cx);
                }
                Err(error) => this.problem = Some(cx.problem(&error)),
            }
            cx.notify();
        });
        cx.notify();
    }

    /// Two requests to begin with.
    fn draw_examples(&self, cx: &mut Context<Self>) -> Div {
        let paint = cx.paint();
        let all = ["forms.ai.event", "forms.ai.feedback"].map(|text| cx.text(text));
        let all = all.into_iter().enumerate().map(|(at, words)| {
            let own = words.clone();
            let example = soft(
                small_button(SharedString::from(format!("example {at}"))),
                cx,
            )
            .h(px(34.))
            .px(px(14.))
            .text_size(px(13.))
            .text_color(paint.primary)
            .label(words)
            .on_click(cx.listener(move |this, _, window, cx| {
                let own = own.clone();
                this.prompt.update(cx, |field, cx| {
                    field.set_value(own, window, cx);
                    field.focus(window, cx);
                });
                this.tell(window, cx);
            }));
            div()
                .relative()
                .max_w_full()
                .child(example)
                .named(format!("example {}", at + 1))
        });
        row().flex_wrap().gap(px(8.)).children(all)
    }
    fn draw_draft(&self, draft: &Value, window: &Window, cx: &App) -> AnyElement {
        let paint = cx.paint();
        let text = |of: &Value, key: &str| {
            let text = of[key].as_str().unwrap_or_default().trim().to_owned();
            (!text.is_empty()).then_some(text)
        };
        let questions = draft["questions"].as_array().into_iter().flatten();
        let questions = questions.filter_map(|one| serde_json::from_value(one.clone()).ok());
        let questions: Vec<Question> = questions.collect();
        let sheet = || {
            div()
                .px(px(20.))
                .py(px(16.))
                .bg(paint.surface)
                .border_color(paint.outline_variant)
        };
        let head = sheet()
            .rounded_b(px(12.))
            .rounded_t(px(8.))
            .border_x_1()
            .border_b_1()
            .child(
                div()
                    .text_size(px(22.))
                    .line_height(px(29.))
                    .font_weight(MEDIUM)
                    .children(text(draft, "title")),
            )
            .children(text(draft, "description").map(|text| div().mt(px(10.)).says(text)));
        let head = div()
            .flex_none()
            .pt(px(6.))
            .rounded(px(12.))
            .bg(paint.tertiary)
            .child(head);
        let sections = draft["sections"].as_array().into_iter().flatten();
        let sections = sections.map(|section| {
            let id = section["id"].as_str().unwrap_or_default();
            let own = questions.iter().filter(|one| one.section_id == id);
            let title = text(section, "title").map(|text| {
                div()
                    .text_size(px(16.))
                    .line_height(px(22.))
                    .font_weight(FontWeight::BOLD)
                    .text_color(paint.primary)
                    .says(text)
            });
            column()
                .flex_none()
                .gap(px(10.))
                .children(title)
                .children(text(section, "description").map(|text| div().says(text)))
                .children(
                    own.map(|one| sheet().border_1().rounded(px(12.)).child(preview(one, cx))),
                )
        });
        let sections: Vec<_> = sections.collect();
        div()
            .relative()
            .child(
                column()
                    .id("draft")
                    .max_h((window.viewport_size().height * 0.6).max(px(200.)))
                    .overflow_y_scroll()
                    .gap(px(10.))
                    .p(px(12.))
                    .rounded(px(12.))
                    .bg(paint.surface_container_low)
                    .child(head)
                    .children(sections),
            )
            .named("drafted")
            .into_any_element()
    }
}

/// What makes the drafted form, with a draft's quiz graded only after someone looked at it.
fn made_of(draft: &Value) -> Option<FormCreateInput> {
    let part = |key: &str| draft[key].clone();
    Some(FormCreateInput {
        title: draft["title"].as_str()?.to_owned(),
        description: draft["description"].as_str().map(str::to_owned),
        questions: Some(serde_json::from_value(part("questions")).ok()?),
        sections: serde_json::from_value(part("sections")).ok()?,
        from_ai_draft: Some(true),
        quiz_config: (draft["isQuiz"] == true)
            .then(|| json!({ "enabled": true, "releaseMode": "after_review" })),
        ..Default::default()
    })
}

impl Render for Draft {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let paint = cx.paint();
        let busy = self.loading || self.creating;
        let retry = self.is_current(cx);
        let can = !busy && (retry || !self.asked(cx).is_empty());
        let quiz = Checkbox::new("quiz")
            .label(cx.text("forms.quiz"))
            .checked(self.quiz)
            .disabled(busy)
            .on_click(cx.listener(|this, on: &bool, window, cx| {
                this.quiz = *on;
                this.tell(window, cx);
            }));
        let quiz = div().relative().flex_none().child(quiz).named("quiz");
        let send = cx.listener(|this, _: &gpui::ClickEvent, window, cx| this.generate(window, cx));
        let writes = gpui::Focusable::focus_handle(self.prompt.read(cx), cx).is_focused(window);
        let line = prompt(
            &self.prompt,
            (busy, can, retry),
            Some(quiz.into_any_element()),
            send,
            cx,
        );
        let line = line
            .rounded(px(28.))
            .border_1()
            .border_color(if writes {
                paint.primary
            } else {
                paint.outline_variant
            })
            .py(px(10.))
            .ps(px(16.))
            .pe(px(12.));
        let waits = self.loading.then(|| {
            div()
                .p(px(12.))
                .text_color(paint.primary)
                .says(cx.text("forms.builder.generating"))
        });
        let fresh = self.drafted.is_none() && !self.loading && self.problem.is_none();
        let drafted = self.drafted.as_ref();
        column()
            .gap(px(16.))
            .child(line)
            .children(waits)
            .children(self.problem.clone().map(|words| problem(words, cx)))
            .children(fresh.then(|| self.draw_examples(cx)))
            .children(drafted.map(|(draft, ..)| self.draw_draft(draft, window, cx)))
            .named("draft-dialog")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_draft_becomes_a_form() {
        let draft = json!({
            "title": "Workshop", "description": "How was it?", "isQuiz": true,
            "sections": [{ "id": "s1", "title": "One", "order": 0, "nextAction": {} }],
            "questions": [{
                "id": "q1", "sectionId": "s1", "order": 0, "type": "rating", "title": "Overall",
                "required": true,
            }],
        });
        let made = made_of(&draft).expect("a whole draft");
        assert_eq!(made.title, "Workshop");
        assert_eq!(made.questions.map(|all| all.len()), Some(1));
        assert_eq!(
            made.quiz_config.map(|quiz| quiz["enabled"] == true),
            Some(true)
        );
        assert!(made_of(&json!({ "title": "Half" })).is_none());
    }
}
