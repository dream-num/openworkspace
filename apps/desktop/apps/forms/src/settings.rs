//! What holds for a form: whether it is a quiz, who may answer and how often, and what follows an answer. The page's is
//! `FormSettingsTab` in `modules/forms/client/FormsApp.tsx`: everything is saved together.

use crate::{
    model::{self, Definition, Identity, PostSubmit, Publishing, QuizConfig},
    one::Held,
    responses::look::{self, accented, beside, card, paler},
    said,
    soft::{Strip, choice as pick, soft, strip},
};
use gpui::{
    AnyElement, App, AppContext, Context, Div, Entity, IntoElement, ParentElement, Pixels, Render,
    SharedString, Styled, Subscription, Window, div, prelude::FluentBuilder, px,
};
use gpui_component::{
    Disableable,
    calendar::Date as Picked,
    date_picker::{DatePickerEvent, DatePickerState, DateTime as PickedTime},
    input::{InputEvent, InputState, TextareaState},
    scroll::ScrollableElement,
    time_field::{HourCycle, TimePrecision},
};
use jiff::{civil::DateTime, tz::TimeZone};
use ows_ui::{
    Calls, Language, Named, Paints, When, Words,
    parts::{area, button, column, glyph, input, measured, quiet, row, switch},
    pick::Day,
};
use serde_json::{Value, json};
use std::mem;

/// What the settings are made of, as the person has them before they save.
#[derive(Clone, Debug, Default, PartialEq)]
struct Draft {
    quiz: QuizConfig,
    publishing: Publishing,
    after: PostSubmit,
}
impl Draft {
    fn of(form: &Definition) -> Self {
        Self {
            quiz: form.quiz_config.clone(),
            publishing: form.publishing.clone(),
            after: form.post_submit.clone(),
        }
    }
    /// What `forms.form.update` takes: all of it, on top of the version it began with.
    fn input(&self, form: &Definition) -> Value {
        json!({
            "id": form.id,
            "expectedVersion": form.version,
            "quizConfig": self.quiz,
            "publishing": self.publishing,
            "postSubmit": self.after,
        })
    }
}
/// How many answers at the most, out of what was typed. Nothing is as many as come.
fn most(text: &str) -> Option<f64> {
    text.trim().parse::<u32>().ok().map(f64::from)
}
/// A moment as it stands on the wall of a place, and back again.
fn local(ms: f64, zone: &TimeZone) -> Option<DateTime> {
    let at = jiff::Timestamp::from_millisecond(ms as i64).ok()?;
    Some(at.to_zoned_datetime(zone.clone()).datetime())
}
fn moment(at: DateTime, zone: &TimeZone) -> Option<f64> {
    let at = at.to_zoned_datetime(zone.clone()).ok()?;
    Some(at.timestamp().as_millisecond() as f64)
}

/// A switch: what it is called for the walk, and what it says and changes.
struct Turn {
    name: &'static str,
    text: &'static str,
    get: fn(&Draft) -> bool,
    set: fn(&mut Draft, bool),
}

const QUIZ: Turn = Turn {
    name: "make-quiz",
    text: "forms.settings.makeQuiz",
    get: |draft| draft.quiz.enabled,
    set: |draft, on| draft.quiz.enabled = on,
};
const OF_QUIZ: [Turn; 2] = [
    Turn {
        name: "show-points",
        text: "forms.settings.showPointValues",
        get: |draft| draft.quiz.show_point_values,
        set: |draft, on| draft.quiz.show_point_values = on,
    },
    Turn {
        name: "show-correct",
        text: "forms.settings.showCorrectAnswers",
        get: |draft| draft.quiz.show_correct_answers,
        set: |draft, on| draft.quiz.show_correct_answers = on,
    },
];
const OF_ANSWERS: [Turn; 5] = [
    Turn {
        name: "anonymous",
        text: "forms.settings.anonymousInternal",
        get: |draft| draft.publishing.anonymous_internal,
        set: |draft, on| draft.publishing.anonymous_internal = on,
    },
    Turn {
        name: "limit-one",
        text: "forms.settings.limitOneResponse",
        get: |draft| draft.publishing.limit_one_response,
        set: |draft, on| draft.publishing.limit_one_response = on,
    },
    Turn {
        name: "allow-edit",
        text: "forms.settings.allowEditAfterSubmit",
        get: |draft| draft.publishing.allow_edit_after_submit,
        set: |draft, on| draft.publishing.allow_edit_after_submit = on,
    },
    Turn {
        name: "shuffle",
        text: "forms.settings.shuffleQuestions",
        get: |draft| draft.publishing.shuffle_questions == Some(true),
        set: |draft, on| draft.publishing.shuffle_questions = Some(on),
    },
    Turn {
        name: "notify-owners",
        text: "forms.settings.notifyOwners",
        get: |draft| draft.publishing.notify_owners,
        set: |draft, on| draft.publishing.notify_owners = on,
    },
];
const COPY: Turn = Turn {
    name: "send-copy",
    text: "forms.settings.sendResponseCopy",
    get: |draft| draft.after.send_copy_to_respondent,
    set: |draft, on| draft.after.send_copy_to_respondent = on,
};
/// Whoever may answer once is offered no second form.
const ANOTHER: Turn = Turn {
    name: "submit-another",
    text: "forms.settings.showSubmitAnother",
    get: |draft| !draft.publishing.limit_one_response && draft.after.show_submit_another,
    set: |draft, on| draft.after.show_submit_another = on,
};

pub struct Settings {
    held: Entity<Held>,
    version: f64,
    draft: Draft,
    most: Entity<InputState>,
    closing: Entity<DatePickerState>,
    message: Entity<TextareaState>,
    busy: bool,
    /// Whether it was saved, or why it was not.
    said: Option<(Strip, SharedString)>,
    wide: Pixels,
    _heard: Vec<Subscription>,
}

impl Settings {
    pub fn new(held: Entity<Held>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let form = &held.read(cx).form;
        let (draft, version) = (Draft::of(form), form.version);
        let most_input = cx.new(|cx| {
            InputState::new(window, cx)
                .validate(|text, _| text.len() <= 7 && text.chars().all(|one| one.is_ascii_digit()))
        });
        let clock = cx.clock();
        let (first_day, twelve) = (clock.first_day, clock.twelve_hours);
        let format = match (cx.language(), twelve) {
            (Language::English, true) => "%b %-d, %Y, %-I:%M %p",
            (Language::English, false) => "%b %-d, %Y, %H:%M",
            (Language::Chinese, true) => "%Y\u{5e74}%-m\u{6708}%-d\u{65e5} %-I:%M %p",
            (Language::Chinese, false) => "%Y\u{5e74}%-m\u{6708}%-d\u{65e5} %H:%M",
        };
        let closing = cx.new(|cx| {
            DatePickerState::new(window, cx)
                .first_day_of_week(first_day)
                .date_format(format)
                .time_precision(TimePrecision::Minute)
                .hour_cycle(if twelve {
                    HourCycle::H12
                } else {
                    HourCycle::H23
                })
        });
        let message = cx.new(|cx| TextareaState::new(window, cx).auto_grow(2, 6));
        let heard = vec![
            cx.observe_in(&held, window, |this, held, window, cx| {
                let version = held.read(cx).form.version;
                if mem::replace(&mut this.version, version) != version {
                    this.draft = Draft::of(&held.read(cx).form);
                    this.fill(window, cx);
                }
                cx.notify();
            }),
            cx.subscribe(&most_input, |this, field, event, cx| {
                if matches!(event, InputEvent::Change) {
                    this.draft.publishing.max_responses = Some(most(&field.read(cx).value()));
                }
            }),
            cx.subscribe(&closing, |this, _, event, cx| {
                let DatePickerEvent::Change(value) = event;
                let at = value.start().and_then(|at| moment(at, &cx.clock().zone));
                this.draft.publishing.closing_at = Some(at);
                cx.notify();
            }),
            cx.subscribe(&message, |this, field, event, cx| {
                if matches!(event, InputEvent::Change) {
                    this.draft.after.confirmation_message = field.read(cx).value().to_string();
                }
            }),
        ];
        let mut this = Self {
            held,
            version,
            draft,
            most: most_input,
            closing,
            message,
            busy: false,
            said: None,
            wide: px(0.),
            _heard: heard,
        };
        this.fill(window, cx);
        this
    }

    /// Puts what the form has into the fields that are written in.
    fn fill(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let most = self.draft.publishing.max_responses.flatten();
        let most = most.map(|most| format!("{most}")).unwrap_or_default();
        self.most
            .update(cx, |field, cx| field.set_value(most, window, cx));
        let closing = self.draft.publishing.closing_at.flatten();
        let closing = closing.and_then(|at| local(at, &cx.clock().zone));
        self.closing.update(cx, |field, cx| match closing {
            Some(at) => field.set_date_time(PickedTime::from(at), window, cx),
            None => field.set_date(Picked::Single(None), window, cx),
        });
        let message = self.draft.after.confirmation_message.clone();
        self.message
            .update(cx, |field, cx| field.set_value(message, window, cx));
    }

    fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let input = self.draft.input(&self.held.read(cx).form);
        (self.busy, self.said) = (true, None);
        cx.notify();
        cx.call_in::<model::Update>(window, input, |this, answer, _, cx| {
            this.busy = false;
            match answer {
                Ok(form) => {
                    this.held.update(cx, |held, cx| {
                        held.form = form;
                        cx.notify();
                    });
                    this.said = Some((Strip::Good, cx.text("forms.settings.savedNotice")));
                }
                Err(error) => this.said = Some((Strip::Bad, cx.problem(&error))),
            }
            cx.notify();
        });
    }

    fn small(&self) -> bool {
        self.wide > px(0.) && self.wide < px(look::SMALL)
    }
    /// A line: what it is, what it means, and at the right what changes it.
    fn line(&self, last: bool, text: &str, under: Option<&str>, control: Div, cx: &App) -> Div {
        row()
            .w_full()
            .min_w_0()
            .min_h(px(if last { 42. } else { 53. }))
            .gap(px(16.))
            .py(px(10.))
            .justify_between()
            .map(|line| match last {
                true => line.pb(px(0.)),
                false => line.border_b_1().border_color(cx.paint().divider_soft),
            })
            .child(
                column()
                    .flex_1()
                    .min_w_0()
                    .gap(px(2.))
                    .child(div().child(cx.text(text)))
                    .children(under.map(|id| quiet(cx.text(id), cx).text_size(px(12.)))),
            )
            .child(control.flex_none())
    }
    fn turn(&self, turn: &'static Turn, last: bool, cx: &mut Context<Self>) -> Div {
        self.turn_with(turn, last, None, false, cx)
    }
    fn turn_with(
        &self,
        turn: &'static Turn,
        last: bool,
        under: Option<&str>,
        off: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let switch = switch(turn.name, cx)
            .accessibility_label(cx.text(turn.text))
            .checked((turn.get)(&self.draft))
            .disabled(off)
            .on_click(cx.listener(|this, on, _, cx| {
                (turn.set)(&mut this.draft, *on);
                cx.notify();
            }));
        let switch = div().relative().child(switch).named(turn.name);
        self.line(last, turn.text, under, switch, cx)
    }
    /// One of a few words, beside what they are about.
    fn choice<T: Clone + PartialEq + 'static>(
        &self,
        name: &'static str,
        text: &'static str,
        value: &T,
        offered: &[(T, &str)],
        set: fn(&mut Draft, T),
        cx: &mut Context<Self>,
    ) -> Div {
        let offered = offered.iter().map(|(one, id)| (one.clone(), cx.text(id)));
        let view = cx.weak_entity();
        let button = pick(name, value, offered.collect(), cx, move |one, _, cx| {
            let _ = view.update(cx, |this, cx| {
                set(&mut this.draft, one);
                cx.notify();
            });
        });
        self.line(false, text, None, button.w(px(280.)), cx)
    }

    fn part(&self, title: &str, content: Vec<Div>, cx: &App) -> Div {
        let title = div()
            .text_size(px(18.))
            .line_height(px(26.))
            .font_weight(ows_ui::MEDIUM)
            .child(cx.text(title));
        card(self.small(), cx)
            .child(title)
            .child(column().w_full().children(content))
    }
    fn field(&self, text: &str, control: impl IntoElement, cx: &App) -> Div {
        let name = div()
            .text_size(px(12.))
            .line_height(px(18.))
            .font_weight(ows_ui::MEDIUM)
            .text_color(cx.paint().on_surface_variant)
            .child(cx.text(text));
        column().min_w_0().gap(px(4.)).child(name).child(control)
    }

    fn draw_quiz(&self, cx: &mut Context<Self>) -> Div {
        let on = self.draft.quiz.enabled;
        let mut lines = vec![self.turn(&QUIZ, !on, cx)];
        if on {
            lines.push(self.choice(
                "release-mode",
                "forms.settings.releaseMode",
                &self.draft.quiz.release_mode,
                &[
                    (
                        "immediately".to_owned(),
                        "forms.settings.releaseImmediately",
                    ),
                    (
                        "after_review".to_owned(),
                        "forms.settings.releaseAfterReview",
                    ),
                ],
                |draft, mode| draft.quiz.release_mode = mode,
                cx,
            ));
            let last = OF_QUIZ.len() - 1;
            lines.extend(
                OF_QUIZ
                    .iter()
                    .enumerate()
                    .map(|(at, one)| self.turn(one, at == last, cx)),
            );
        }
        self.part("forms.settings.quizHeading", lines, cx)
    }
    fn draw_answers(&self, cx: &mut Context<Self>) -> Div {
        let mut lines = vec![self.choice(
            "identity",
            "forms.settings.collectIdentity",
            &self.draft.publishing.collect_identity,
            &[
                (Identity::Verified, "forms.settings.identityVerified"),
                (Identity::RespondentInput, "forms.settings.identityInput"),
                (Identity::DoNotCollect, "forms.settings.identityNone"),
            ],
            |draft, one| draft.publishing.collect_identity = one,
            cx,
        )];
        lines.extend(OF_ANSWERS.iter().map(|one| self.turn(one, false, cx)));
        let most =
            soft(input(&self.most, cx), cx).aria_label(cx.text("forms.settings.maxResponses"));
        let most = div().relative().w_full().child(most).named("most");
        let closing = Day::new(&self.closing)
            .cleanable(true)
            .placeholder("")
            .accessibility_label(cx.text("forms.settings.closingAt"));
        let closing = div().relative().w_full().child(closing).named("closing");
        let most = self.field("forms.settings.maxResponses", most, cx);
        let closing = self.field("forms.settings.closingAt", closing, cx);
        let fields = beside()
            .w_full()
            .items_start()
            .gap(px(16.))
            .pt(px(16.))
            .child(most.flex_1().min_w(px(140.)).max_w(px(200.)))
            .child(closing.flex_1().min_w(px(180.)).max_w(px(260.)));
        lines.push(fields);
        self.part("forms.settings.responsesHeading", lines, cx)
    }
    fn draw_after(&self, cx: &mut Context<Self>) -> Div {
        let message = soft(area(&self.message, cx), cx);
        let message = div().relative().w_full().child(message).named("message");
        let message = self.field("forms.settings.confirmationMessage", message, cx);
        let once = self.draft.publishing.limit_one_response;
        let under = match once {
            true => "forms.settings.anotherLimited",
            false => "forms.settings.anotherHint",
        };
        let lines = vec![
            message.w_full(),
            self.turn(&COPY, false, cx),
            self.turn_with(&ANOTHER, true, Some(under), once, cx),
        ];
        self.part("forms.settings.postSubmitHeading", lines, cx)
    }
}

impl Render for Settings {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.held.read(cx).form.theme.clone();
        let save = button("save-settings")
            .icon(glyph("check"))
            .label(cx.text("forms.action.save"));
        let accent = said::accent(&theme);
        let save = paler(accented(save, accent, cx), self.busy, accent)
            .rounded(px(18.))
            .on_click(cx.listener(|this, _, window, cx| this.save(window, cx)));
        let save = row()
            .relative()
            .justify_end()
            .child(save.named("save-settings"));
        let said = self
            .said
            .clone()
            .map(|(kind, words)| strip(kind, None, words, cx).relative().named("said"));
        let save = column().gap(px(12.)).children(said).child(save);
        let parts: [AnyElement; 4] = [
            self.draw_quiz(cx).into_any_element(),
            self.draw_answers(cx).into_any_element(),
            self.draw_after(cx).into_any_element(),
            save.into_any_element(),
        ];
        let last = parts.len() - 1;
        let parts = parts.into_iter().enumerate();
        let parts = parts.map(|(at, part)| look::laid(part, at == 0, at == last));
        let content = column().w_full().children(parts.collect::<Vec<_>>());
        let wide = |this: &mut Self, place: gpui::Size<Pixels>, cx: &mut Context<Self>| {
            if mem::replace(&mut this.wide, place.width) != place.width {
                cx.notify();
            }
        };
        let page = div()
            .relative()
            .size_full()
            .bg(said::ground(&theme, cx))
            .text_color(cx.paint().on_surface);
        said::dressed(page, &theme)
            .child(measured(wide, cx))
            .child(div().size_full().overflow_y_scrollbar().child(content))
            .named("settings-page")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn form() -> Definition {
        serde_json::from_value(json!({
            "id": "f",
            "version": 3,
            "quizConfig": { "enabled": false, "releaseMode": "immediately", "defaultPoints": 1 },
            "publishing": {
                "audience": { "kind": "users", "userIds": ["ada"] },
                "collectIdentity": "verified",
                "maxResponses": 5,
                "ofLater": 1,
            },
            "postSubmit": { "confirmationMessage": "Thanks", "showSubmitAnother": true },
        }))
        .unwrap()
    }

    #[test]
    fn all_of_it_is_saved_on_top_of_its_version() {
        let form = form();
        let mut draft = Draft::of(&form);
        (QUIZ.set)(&mut draft, true);
        draft.publishing.max_responses = Some(most(""));
        draft.publishing.closing_at = Some(Some(1_000.));
        let input = draft.input(&form);
        assert_eq!(
            (&input["id"], &input["expectedVersion"]),
            (&json!("f"), &json!(3.0))
        );
        assert_eq!(input["quizConfig"]["enabled"], true);
        assert_eq!(input["quizConfig"]["defaultPoints"], 1.0);
        // What is empty is cleared, and whom the form is for stays, with what a newer server says.
        assert_eq!(input["publishing"]["maxResponses"], Value::Null);
        assert!(
            input["publishing"]
                .as_object()
                .unwrap()
                .contains_key("maxResponses")
        );
        assert_eq!(input["publishing"]["closingAt"], 1_000.0);
        assert_eq!(input["publishing"]["audience"]["userIds"], json!(["ada"]));
        assert_eq!(input["publishing"]["ofLater"], 1);
        assert_eq!(input["postSubmit"]["confirmationMessage"], "Thanks");
    }

    #[test]
    fn who_answers_once_is_offered_no_second_form() {
        let mut draft = Draft::of(&form());
        assert!((ANOTHER.get)(&draft));
        (OF_ANSWERS[1].set)(&mut draft, true);
        assert!(!(ANOTHER.get)(&draft));
        assert!(
            draft.after.show_submit_another,
            "it comes back with the limit gone"
        );
    }

    #[test]
    fn a_moment_is_the_wall_clocks() {
        let zone = TimeZone::fixed(jiff::tz::offset(9));
        let at = jiff::civil::date(2026, 12, 31).at(18, 30, 0, 0);
        let ms = moment(at, &zone).unwrap();
        assert_eq!(local(ms, &zone), Some(at));
        assert_eq!(ms, 1_798_709_400_000.);
        assert_eq!((most("12"), most(" "), most("x")), (Some(12.), None, None));
    }
}
