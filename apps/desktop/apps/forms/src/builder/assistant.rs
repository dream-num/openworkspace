//! What the agent proposes: questions behind the active card, and choices in a question. The person takes what they
//! want. `modules/forms/client/FormAssistant.tsx` of the page.

use super::{Builder, Line, cards::tool, dialogs::preview, edit};
use crate::model::{self, Question};
use crate::soft::{pill, problem, soft};
use gpui::{
    AnyElement, App, AppContext, Context, Div, Entity, IntoElement, SharedString, Subscription,
    Window, div, prelude::*, px,
};
use gpui_component::{
    Disableable, Sizable,
    button::ButtonVariants,
    input::{InputEvent, TextareaState},
};
use ows_ui::{
    Calls, Named, Paints, Sides, Words,
    checkbox::Checkbox,
    parts::{
        Waits, Worded, bare_area, button, column, icon_button, quiet, resting, row, small_button,
        symbol,
    },
    pieces::star,
};
use serde_json::json;

/// The longest request, as on the page.
const LIMIT: usize = 1000;

enum Found {
    Questions(Vec<Question>),
    Choices(Vec<String>),
}
pub(super) struct Assistant {
    /// The question whose choices are asked for. None asks for questions.
    question: Option<String>,
    /// It began without being asked for anything of its own.
    by_itself: bool,
    goal: Entity<TextareaState>,
    loading: bool,
    problem: Option<SharedString>,
    /// What came last, and what for.
    found: Option<(Found, String)>,
    /// Questions that are left out, and choices that were taken.
    done: Vec<String>,
    /// The request for choices is being written.
    writes: bool,
    turn: usize,
    _heard: Subscription,
}
impl Assistant {
    fn new(
        question: Option<String>,
        by_itself: bool,
        hint: &str,
        window: &mut Window,
        cx: &mut Context<Builder>,
    ) -> Self {
        let hint = cx.text(hint);
        let goal = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(1, 4)
                .submit_on_enter(true)
                .placeholder(hint)
        });
        let heard = cx.subscribe_in(&goal, window, |this, goal, event, window, cx| match event {
            InputEvent::Change => {
                let typed = goal.read(cx).value();
                if let Some((end, _)) = typed.char_indices().nth(LIMIT) {
                    let short = typed[..end].to_owned();
                    goal.update(cx, |goal, cx| goal.set_value(short, window, cx));
                }
                cx.notify();
            }
            InputEvent::PressEnter { shift: false, .. } => this.ask_agent(true, window, cx),
            _ => {}
        });
        Self {
            question,
            by_itself,
            goal,
            loading: false,
            problem: None,
            found: None,
            done: vec![],
            writes: false,
            turn: 0,
            _heard: heard,
        }
    }
    pub fn questions(by_itself: bool, window: &mut Window, cx: &mut Context<Builder>) -> Self {
        let hint = match by_itself {
            true => "forms.builder.aiSuggest",
            false => "forms.builder.aiPrompt",
        };
        Self::new(None, by_itself, hint, window, cx)
    }
    pub fn is_for(&self, question: &str) -> bool {
        self.question.as_deref() == Some(question)
    }
    pub fn for_questions(&self) -> bool {
        self.question.is_none()
    }
    fn asked(&self, cx: &App) -> String {
        self.goal.read(cx).value().trim().to_owned()
    }
    /// What is there is for what is written.
    fn is_current(&self, cx: &App) -> bool {
        self.found
            .as_ref()
            .is_some_and(|(_, goal)| *goal == self.asked(cx))
    }
}

/// The field for a request, with the button that sends it. It `waits`, it `can` be sent, or it is sent `again`.
pub(crate) fn prompt(
    goal: &Entity<TextareaState>,
    (waits, can, again): (bool, bool, bool),
    more: Option<AnyElement>,
    send: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
    cx: &App,
) -> Div {
    let paint = cx.paint();
    let (label, icon) = match again {
        true => ("forms.ai.regenerate", "refresh"),
        false => ("forms.builder.generate", "arrow_upward"),
    };
    let field = bare_area(goal, cx)
        .xsmall()
        .appearance(false)
        .bordered(false)
        .readonly(waits)
        .text_size(px(16.))
        .line_height(px(24.));
    let (ground, ink) = match can {
        true => (paint.primary, paint.on_primary),
        false => (paint.surface_container_high, paint.on_surface_variant),
    };
    let send = icon_button("generate", icon, cx.text(label))
        .size(px(32.))
        .rounded_full()
        .icon(symbol(icon).min_size(px(20.)))
        .disabled(!can)
        .bg(ground)
        .text_color(ink)
        .on_click(send);
    row()
        .flex_1()
        .min_w_0()
        .gap(px(10.))
        .child(star(20.))
        .child(
            div()
                .relative()
                .flex_1()
                .min_w_0()
                .child(field)
                .named("goal"),
        )
        .children(more)
        .child(div().relative().child(send).named("generate"))
}

impl Builder {
    pub(super) fn suggest_questions(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.active = self.draft.sections.last().map(|one| one.id.clone());
        self.assistant = Some(Assistant::questions(true, window, cx));
        self.bring_assistant(window, cx);
        self.ask_agent(false, window, cx);
    }
    pub(super) fn suggest_options(
        &mut self,
        id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.activate(Some(id.to_owned()));
        let hint = "forms.builder.optionPrompt";
        self.assistant = Some(Assistant::new(Some(id.to_owned()), true, hint, window, cx));
        self.focus.focus(window, cx);
        self.ask_agent(false, window, cx);
    }
    pub(super) fn close_assistant(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // The request that was begun is given up first, with what was found before.
        if let Some(one) = &mut self.assistant
            && one.writes
            && !one.loading
        {
            one.writes = false;
            let goal = one.found.as_ref().map(|(_, goal)| goal.clone());
            let field = one.goal.clone();
            field.update(cx, |field, cx| {
                field.set_value(goal.unwrap_or_default(), window, cx);
            });
        } else {
            self.assistant = None;
        }
        self.focus.focus(window, cx);
        cx.notify();
    }
    pub(super) fn bring_assistant(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.come_to_assistant(false, window, cx);
        self.comes = Some(true);
        cx.notify();
    }
    /// Its height is known once it is drawn, and so is the field that is written in.
    pub(super) fn come_to_assistant(
        &mut self,
        writes: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(one) = self.assistant.as_ref().filter(|_| writes) {
            let goal = one.goal.clone();
            goal.update(cx, |goal, cx| goal.focus(window, cx));
        }
        self.lay(window, cx);
        if let Some(at) = self.lines.iter().position(|line| *line == Line::Assistant) {
            self.reveal(at);
            cx.notify();
        }
    }

    /// Asks for what is written, or for what goes with the form. What is not saved yet is saved first, as the model
    /// is given what the server has.
    fn ask_agent(&mut self, typed: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(one) = &mut self.assistant else {
            return;
        };
        let goal = one.asked(cx);
        // Nothing new is written: Enter asks for others only where the button would.
        let again = one.is_current(cx) || one.by_itself && one.for_questions();
        if one.loading || typed && goal.is_empty() && !again {
            return;
        }
        (one.loading, one.problem) = (true, None);
        one.turn += 1;
        let (turn, question) = (one.turn, one.question.clone());
        let saved = self.save(window, cx);
        cx.notify();
        cx.spawn_in(window, async move |this, cx| {
            let saved = saved.await;
            let _ = this.update_in(cx, |this, window, cx| {
                if !saved {
                    let words = cx.text("forms.ai.saveFirst");
                    return this.answered(turn, goal, Err(words), cx);
                }
                let mut input = json!({ "formId": this.held.read(cx).form.id });
                if !goal.is_empty() {
                    input["goal"] = goal.clone().into();
                }
                if let Some(question) = &question {
                    input["questionId"] = question.clone().into();
                }
                let of_choices = question.is_some();
                cx.call_in::<model::Suggest>(window, input, move |this, answer, _, cx| {
                    let found = match answer {
                        Err(error) => Err(cx.problem(&error)),
                        Ok(found) if of_choices => match found.options.unwrap_or_default() {
                            none if none.is_empty() => Err(cx.text("forms.builder.noOptions")),
                            options => Ok(Found::Choices(options)),
                        },
                        Ok(found) if found.questions.is_empty() => {
                            Err(cx.text("forms.builder.noQuestions"))
                        }
                        Ok(found) => Ok(Found::Questions(found.questions)),
                    };
                    this.answered(turn, goal, found, cx);
                });
            });
        })
        .detach();
    }
    fn answered(
        &mut self,
        turn: usize,
        goal: String,
        found: Result<Found, SharedString>,
        cx: &mut Context<Self>,
    ) {
        let Some(one) = self.assistant.as_mut().filter(|one| one.turn == turn) else {
            return;
        };
        one.loading = false;
        match found {
            Ok(found) => {
                one.found = Some((found, goal));
                one.done.clear();
                one.writes = false;
            }
            Err(words) => one.problem = Some(words),
        }
        if one.for_questions() {
            self.comes = self.comes.or(Some(false));
        }
        cx.notify();
    }

    fn draw_prompt(&self, one: &Assistant, retry: bool, cx: &mut Context<Self>) -> Div {
        let can = !one.loading && (retry || !one.asked(cx).is_empty());
        let send = cx.listener(|this, _: &gpui::ClickEvent, window, cx| {
            this.ask_agent(false, window, cx);
        });
        prompt(&one.goal, (one.loading, can, retry), None, send, cx)
    }
    fn dismiss(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let close = tool("dismiss", "close", cx.text("forms.ai.discard"), cx)
            .on_click(cx.listener(|this, _, window, cx| this.close_assistant(window, cx)));
        div().relative().child(close).named("dismiss")
    }

    pub(super) fn draw_assistant(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(one) = self.assistant.as_ref().filter(|one| one.for_questions()) else {
            return div().into_any_element();
        };
        let paint = cx.paint();
        let current = one.is_current(cx);
        let retry = current || one.by_itself && one.asked(cx).is_empty();
        let found = one.found.as_ref().and_then(|(found, _)| match found {
            Found::Questions(all) => Some(all),
            Found::Choices(_) => None,
        });
        let dismiss = found.is_none() && (one.loading || one.problem.is_some());
        let prompt = row()
            .gap(px(8.))
            .child(self.draw_prompt(one, retry, cx))
            .children(dismiss.then(|| self.dismiss(cx)));
        let alone = found.is_none() && !one.loading && one.problem.is_none();
        let list = found.map(|all| {
            let lines = all.iter().enumerate().map(|(at, question)| {
                let on = !one.done.contains(&question.id);
                let (ticked, pressed) = (question.id.clone(), question.id.clone());
                let turn = |id: &str, this: &mut Self| {
                    let Some(one) = &mut this.assistant else {
                        return;
                    };
                    match one.done.iter().position(|done| done == id) {
                        Some(at) => drop(one.done.remove(at)),
                        None => one.done.push(id.to_owned()),
                    }
                };
                let tick = Checkbox::new(SharedString::from(format!("take {at}")))
                    .checked(on)
                    .disabled(one.loading)
                    .accessibility_label(question.title.clone())
                    .on_click(cx.listener(move |this, _: &bool, _, cx| {
                        turn(&ticked, this);
                        cx.notify();
                    }));
                row()
                    .items_start()
                    .gap(px(12.))
                    .py(px(10.))
                    .border_t_1()
                    .border_color(paint.divider_soft)
                    .child(
                        div()
                            .relative()
                            .pt(px(2.))
                            .child(tick)
                            .named(format!("take {}", at + 1)),
                    )
                    .child(
                        div()
                            .id(SharedString::from(format!("what {at}")))
                            .flex_1()
                            .min_w_0()
                            .child(preview(question, cx))
                            .when(!one.loading, |line| {
                                line.on_click(cx.listener(move |this, _, _, cx| {
                                    turn(&pressed, this);
                                    cx.notify();
                                }))
                            }),
                    )
            });
            let lines: Vec<_> = lines.collect();
            let most = (window.viewport_size().height * 0.42).max(px(160.));
            div()
                .id("proposed")
                .max_h(most)
                .overflow_y_scroll()
                .children(lines)
        });
        let count = found.map(|all| {
            all.iter()
                .filter(|one_of| !one.done.contains(&one_of.id))
                .count()
        });
        let actions = count.map(|count| {
            let words = &[("count", count.to_string().into())];
            let insert = pill(button("insert-proposed").primary())
                .label(cx.text_with("forms.ai.insert", words))
                .waits(one.loading || !current || count == 0, cx)
                .on_click(cx.listener(|this, _, window, cx| this.take_questions(window, cx)));
            let discard = button("discard-proposed")
                .ghost()
                .label(cx.text("forms.ai.discard"))
                .on_click(cx.listener(|this, _, window, cx| {
                    this.assistant = None;
                    this.focus.focus(window, cx);
                    cx.notify();
                }));
            row()
                .justify_to_end()
                .gap(px(8.))
                .child(div().relative().child(discard).named("discard-proposed"))
                .child(div().relative().child(insert).named("insert-proposed"))
        });
        let writes = gpui::Focusable::focus_handle(one.goal.read(cx), cx).is_focused(window);
        let waits = one
            .loading
            .then(|| quiet(cx.text("forms.builder.generating"), cx));
        let wrong = one.problem.clone().map(|words| problem(words, cx));
        column()
            .relative()
            .gap(px(10.))
            .px(px(14.))
            .py(px(13.))
            .bg(paint.surface)
            .border_1()
            .border_color(if writes {
                paint.primary
            } else {
                paint.outline_variant
            })
            .rounded(px(if alone { 28. } else { 16. }))
            .shadow(resting())
            .child(prompt)
            .children(waits)
            .children(wrong)
            .children(list)
            .children(actions)
            .named("assistant")
            .into_any_element()
    }
    fn take_questions(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Assistant {
            found: Some((Found::Questions(all), _)),
            done,
            ..
        }) = self.assistant.take()
        else {
            return;
        };
        let chosen = all.into_iter().filter(|one| !done.contains(&one.id));
        let is_quiz = self.held.read(cx).form.quiz_config.enabled;
        let cards = edit::copies(chosen.collect(), is_quiz);
        self.insert(self.active_section(), cards, window, cx);
    }

    /// The choices that are proposed for a question, under its own.
    pub(super) fn draw_options(&mut self, _: &mut Window, cx: &mut Context<Self>) -> Div {
        let Some(one) = self.assistant.as_ref() else {
            return div();
        };
        let line = row().relative().flex_wrap().gap(px(8.)).pt(px(4.));
        let wrong = one.problem.clone().map(|words| problem(words, cx));
        let line = line.children(wrong);
        if one.loading {
            return line
                .child(quiet(cx.text("forms.builder.generating"), cx))
                .child(self.dismiss(cx))
                .named("proposed-options");
        }
        if one.writes {
            let paint = cx.paint();
            let prompt = self.draw_prompt(one, false, cx);
            let prompt = row()
                .flex_1()
                .min_w(px(240.))
                .rounded(px(28.))
                .border_1()
                .border_color(paint.primary)
                .py(px(6.))
                .ps(px(16.))
                .pe(px(8.))
                .child(prompt);
            return line
                .child(prompt)
                .child(self.dismiss(cx))
                .named("proposed-options");
        }
        let left: Vec<String> = match &one.found {
            Some((Found::Choices(all), _)) => all
                .iter()
                .filter(|label| !one.done.contains(label))
                .cloned()
                .collect(),
            _ => vec![],
        };
        let chips: Vec<_> = left
            .iter()
            .enumerate()
            .map(|(at, label)| {
                let own = label.clone();
                let chip = soft(small_button(SharedString::from(format!("choice {at}"))), cx)
                    .rounded_full()
                    .child(symbol("add").size(px(16.)))
                    .worded(label.clone())
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.take_options(vec![own.clone()], window, cx);
                    }));
                div()
                    .relative()
                    .child(chip)
                    .named(format!("propose {}", at + 1))
            })
            .collect();
        let every = (left.len() > 1).then(|| {
            let all = left.clone();
            let every = small_button("every-choice")
                .ghost()
                .text_color(cx.paint().primary)
                .worded(cx.text("forms.ai.addAll"))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.take_options(all.clone(), window, cx);
                }));
            div().relative().child(every).named("propose-all")
        });
        let again = tool("again", "refresh", cx.text("forms.ai.regenerate"), cx)
            .on_click(cx.listener(|this, _, window, cx| this.ask_agent(false, window, cx)));
        let write = tool(
            "write-goal",
            "drive_file_rename_outline",
            cx.text("forms.builder.optionPrompt"),
            cx,
        )
        .on_click(cx.listener(|this, _, window, cx| {
            if let Some(one) = &mut this.assistant {
                one.writes = true;
                let goal = one.goal.clone();
                window.defer(cx, move |window, cx| {
                    goal.update(cx, |goal, cx| goal.focus(window, cx));
                });
            }
            cx.notify();
        }));
        let tools = row()
            .gap(px(4.))
            .children(every)
            .child(div().relative().child(again).named("propose-again"))
            .child(div().relative().child(write).named("propose-goal"))
            .child(self.dismiss(cx));
        line.child(star(20.))
            .children(chips)
            .child(tools)
            .named("proposed-options")
    }
    fn take_options(&mut self, labels: Vec<String>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(one) = &mut self.assistant else {
            return;
        };
        let Some(question) = one.question.clone() else {
            return;
        };
        one.done.extend(labels.iter().cloned());
        let left = match &one.found {
            Some((Found::Choices(all), _)) => all.iter().any(|label| !one.done.contains(label)),
            _ => false,
        };
        if !left {
            self.assistant = None;
        }
        self.change(window, cx, |draft| {
            if let Some(question) = draft.question_mut(&question) {
                let options = question.options.get_or_insert_default();
                options.extend(labels.into_iter().map(edit::choice));
            }
        });
    }
}
