//! My policies: the rules in force for the person, today or on another day, with the file each was locked in. The
//! page's side is `MyPoliciesView.tsx`.

use gpui::{
    AnyElement, App, AppContext, Context, Div, Entity, FontWeight, Hsla, IntoElement, Render,
    SharedString, Subscription, Window, div, prelude::*, px,
};
use gpui_component::{
    button::ButtonVariants,
    calendar::Date as Chosen,
    date_picker::{DatePickerEvent, DatePickerState},
    input::{InputEvent, InputState},
    scroll::ScrollableElement,
};
use ows_api::projects::{self as api, PolicyAnswerForDateOutput, policy_get::Policy};
use ows_ui::{
    Calls, Loaded, MEDIUM, Named, Paints, Route, When, Words, open,
    parts::{
        Pressed, Waits, Worded, button, column, failed, glyph, heading, input, main_head, measured,
        quiet, row, small_button, symbol, waiting,
    },
    pick::{Day, date_field},
    pieces,
};
use serde_json::json;

use crate::focus::{WIDE, small};

/// A policy stands under the others where there is less room than this.
const NARROW: f32 = 800.;

pub struct Policies {
    wanted: Option<String>,
    policies: Loaded<Vec<Policy>>,
    day: Entity<DatePickerState>,
    date: Option<String>,
    question: Entity<InputState>,
    answer: Option<PolicyAnswerForDateOutput>,
    asking: bool,
    error: Option<SharedString>,
    narrow: bool,
    turn: usize,
    _heard: [Subscription; 3],
}
impl Policies {
    pub fn new(wanted: Option<String>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let day = date_field(None, window, cx);
        let hint = cx.text("projects.policies.askPlaceholder");
        let question = cx.new(|cx| InputState::new(window, cx).placeholder(hint));
        let heard = [
            cx.subscribe(&day, |this, _, event, cx| {
                let DatePickerEvent::Change(date) = event;
                this.date = date.start().map(|date| date.date().to_string());
                this.read(cx);
            }),
            cx.subscribe_in(&question, window, |this, _, event, window, cx| {
                if matches!(event, InputEvent::PressEnter { .. }) {
                    this.check(window, cx);
                }
            }),
            cx.follow(&["projects."], |this, cx| this.read(cx)),
        ];
        let mut policies = Self {
            wanted,
            policies: Loaded::Waiting,
            day,
            date: None,
            question,
            answer: None,
            asking: false,
            error: None,
            narrow: false,
            turn: 0,
            _heard: heard,
        };
        policies.read(cx);
        policies
    }
    pub fn want(&mut self, id: &str, cx: &mut Context<Self>) {
        self.wanted = Some(id.to_owned());
        cx.notify();
    }
    fn read(&mut self, cx: &mut Context<Self>) {
        self.turn += 1;
        let (turn, date) = (self.turn, self.date.clone());
        let name = format!("policies {}", date.as_deref().unwrap_or("today"));
        let input = api::PolicyMineInput {
            as_of: date.map(|date| json!(date)),
            query: None,
        };
        cx.read::<api::PolicyMine>(&name, input, move |this, answer, cx| {
            if this.turn == turn {
                this.policies.take(answer.map(|answer| answer.policies));
                cx.notify();
            }
        });
        cx.notify();
    }
    /// Reads what is in force on the day, and answers the question if there is one.
    fn check(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.asking {
            return;
        }
        self.error = None;
        self.read(cx);
        let question = self.question.read(cx).value().trim().to_owned();
        if question.is_empty() {
            return;
        }
        self.asking = true;
        let input = api::PolicyAnswerForDateInput {
            question,
            as_of: self.date.clone().map(|date| json!(date)),
            ..Default::default()
        };
        cx.call_in::<api::PolicyAnswerForDate>(window, input, |this, answer, _, cx| {
            this.asking = false;
            match answer {
                Ok(answer) => this.answer = Some(answer),
                Err(error) => this.error = Some(cx.problem(&error)),
            }
            cx.notify();
        });
        cx.notify();
    }
    /// Back to what is in force now.
    fn reset(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        (self.date, self.answer) = (None, None);
        self.day.update(cx, |day, cx| {
            day.set_date(Chosen::Single(None), window, cx);
        });
        self.read(cx);
    }
    fn choose(&mut self, policy: &Policy, cx: &mut Context<Self>) {
        self.wanted = Some(policy.id.clone());
        cx.notify();
        if policy.updated_since_last_opened != Some(true) {
            return;
        }
        let input = api::PolicyMarkOpenedInput {
            policy_id: policy.id.clone(),
        };
        // Reading a policy does not depend on whether this is noted.
        cx.call::<api::PolicyMarkOpened>(input, |this, answer, cx| {
            if let (Ok(answer), Loaded::Ready(all)) = (answer, &mut this.policies) {
                let known = all.iter_mut().find(|one| one.id == answer.policy.id);
                if let Some(known) = known {
                    *known = answer.policy;
                }
            }
            cx.notify();
        });
    }
    /// A day of the calendar, which has no zone.
    fn date(text: Option<&str>, cx: &App) -> SharedString {
        let date = text.and_then(|text| text.get(..10)?.parse().ok());
        date.map_or("\u{2014}".into(), |date| cx.clock().dated(date).into())
    }

    fn draw_answer(&self, cx: &App) -> Option<AnyElement> {
        let paint = cx.paint();
        let answer = self.answer.as_ref()?;
        let from = answer.citations.first().map(|from| {
            let words = cx.text_with(
                "projects.policies.versionEffectiveChip",
                &[
                    ("title", from.title.clone().into()),
                    ("version", from.version_number.into()),
                    ("date", Self::date(Some(&from.effective_from), cx).into()),
                ],
            );
            pill(
                words,
                paint.secondary_container,
                paint.on_secondary_container,
            )
        });
        let head = row()
            .flex_wrap()
            .gap(px(8.))
            .text_size(px(13.))
            .child(symbol("admin_panel_settings").size(px(16.)))
            .child(
                div()
                    .font_weight(FontWeight::BOLD)
                    .child(cx.text("projects.policies.answerHeading")),
            )
            .children(from);
        let answer = column()
            .relative()
            .px(px(14.))
            .py(px(12.))
            .gap(px(6.))
            .rounded(px(12.))
            .bg(paint.primary_container)
            .text_color(paint.on_primary_container)
            .child(head)
            .child(div().line_height(px(21.)).child(answer.answer.clone()))
            .named("answer");
        Some(answer.into_any_element())
    }
    fn draw_line(&self, policy: &Policy, on: bool, cx: &mut Context<Self>) -> AnyElement {
        let paint = cx.paint();
        let scope = if policy.department_ids.is_empty() {
            "projects.policies.scopeOrgWide"
        } else {
            "projects.policies.scopeDepartment"
        };
        let date = Self::date(policy.effective_from.as_deref(), cx);
        let under = cx.text_with(
            "projects.policies.effectiveFromLabel",
            &[("date", date.into())],
        );
        let version = cx.text_with(
            "projects.policies.versionBadge",
            &[("version", policy.version_number.into())],
        );
        let version = pill(
            version,
            paint.secondary_container,
            paint.on_secondary_container,
        );
        let updated = (policy.updated_since_last_opened == Some(true)).then(|| {
            let words = cx.text("projects.policies.updatedPill");
            pill(words, paint.primary, paint.on_primary)
        });
        let chosen = policy.clone();
        let (line, ground) = if on {
            (paint.primary, paint.surface_tonal)
        } else {
            (paint.outline_variant, paint.surface)
        };
        column()
            .id(SharedString::from(policy.id.clone()))
            .role(gpui::Role::Button)
            .aria_label(policy.title.clone())
            .aria_toggled(on.into())
            .relative()
            .gap(px(6.))
            .px(px(14.))
            .py(px(12.))
            .rounded(px(12.))
            .border_1()
            .border_color(line)
            .bg(ground)
            .pressed(paint.focus_ring)
            .hover(|line| line.bg(paint.surface_tonal))
            .on_click(cx.listener(move |this, _, _, cx| this.choose(&chosen, cx)))
            .child(
                row()
                    .justify_between()
                    .gap(px(8.))
                    .child(
                        div()
                            .min_w_0()
                            .font_weight(MEDIUM)
                            .child(policy.title.clone()),
                    )
                    .child(
                        row()
                            .flex_none()
                            .gap(px(6.))
                            .child(version)
                            .children(updated),
                    ),
            )
            .child(small(policy.summary.clone(), cx))
            .child(
                row()
                    .justify_between()
                    .gap(px(8.))
                    .text_size(px(12.))
                    .line_height(px(18.))
                    .text_color(paint.on_surface_variant)
                    .child(
                        row()
                            .gap(px(4.))
                            .child(symbol("lock").size(px(14.)))
                            .child(under),
                    )
                    .child(cx.text(scope)),
            )
            .named(format!("policy {}", policy.title))
            .into_any_element()
    }
    fn draw_policy(&self, policy: &Policy, cx: &App) -> AnyElement {
        let paint = cx.paint();
        let head = cx.text_with(
            "projects.policies.versionEffectiveChip",
            &[
                ("title", policy.category.clone().into()),
                ("version", policy.version_number.into()),
                (
                    "date",
                    Self::date(policy.effective_from.as_deref(), cx).into(),
                ),
            ],
        );
        let file = policy.drive_file_id.clone().map(|id| {
            let version = policy.pinned_file_version.as_ref();
            let version = version
                .map(|version| format!(" (v{version})"))
                .unwrap_or_default();
            small_button("open-policy-file")
                .icon(glyph("description").size(px(14.)))
                .text_color(paint.primary)
                .worded(format!(
                    "{}{version}",
                    cx.text("projects.policies.openLockedFile")
                ))
                .on_click(move |_, window, cx| open(Route::of(["file", id.as_str()]), window, cx))
                .named("open-policy-file")
        });
        let limits = policy
            .policy_limits
            .as_object()
            .filter(|limits| !limits.is_empty());
        let limits = limits.map(|limits| {
            let lines = limits.iter().map(|(name, value)| {
                let value = value
                    .as_str()
                    .map_or_else(|| value.to_string(), str::to_owned);
                column()
                    .flex_1()
                    .min_w(px(160.))
                    .gap(px(2.))
                    .child(
                        small(name.replace(['_', '-'], " "), cx)
                            .text_size(px(12.))
                            .line_height(px(16.)),
                    )
                    .child(value)
            });
            column()
                .gap(px(8.))
                .child(
                    small(cx.text("projects.policies.limitsHeading"), cx)
                        .font_weight(FontWeight::BOLD),
                )
                .child(
                    row()
                        .flex_wrap()
                        .items_start()
                        .gap_x(px(16.))
                        .gap_y(px(10.))
                        .children(lines.collect::<Vec<_>>()),
                )
        });
        column()
            .relative()
            .gap(px(12.))
            .p(px(16.))
            .rounded(px(12.))
            .border_1()
            .border_color(paint.outline_variant)
            .bg(paint.surface)
            .child(
                row()
                    .flex_wrap()
                    .items_start()
                    .justify_between()
                    .gap(px(10.))
                    .child(
                        column()
                            .min_w_0()
                            .gap(px(4.))
                            .child(
                                div()
                                    .text_size(px(18.))
                                    .line_height(px(24.))
                                    .font_weight(FontWeight::BOLD)
                                    .child(policy.title.clone()),
                            )
                            .child(small(head, cx)),
                    )
                    .children(file),
            )
            .child(div().line_height(px(22.)).child(policy.rules_text.clone()))
            .children(limits)
            .named("policy")
            .into_any_element()
    }
    /// The day that is asked about, and a question about it.
    fn draw_bar(&self, cx: &mut Context<Self>) -> Div {
        let paint = cx.paint();
        let waits = self.asking || matches!(self.policies, Loaded::Waiting);
        let label = |id: &str| small(cx.text(id), cx);
        let day = column()
            .w(px(180.))
            .flex_none()
            .gap(px(5.))
            .child(label("projects.policies.checkAsOfLabel"))
            .child(
                div()
                    .relative()
                    .child(Day::new(&self.day))
                    .named("policy-day"),
            );
        let question = column()
            .flex_1()
            .min_w(px(240.))
            .gap(px(5.))
            .child(label("projects.policies.askLabel"))
            .child(
                div()
                    .relative()
                    .child(input(&self.question, cx))
                    .named("policy-question"),
            );
        let check = button("ask-policy")
            .primary()
            .worded(cx.text("projects.policies.checkButton"))
            .loading(self.asking)
            .waits(waits, cx)
            .on_click(cx.listener(|this, _, window, cx| this.check(window, cx)))
            .named("ask-policy");
        let today = self.date.is_some().then(|| {
            button("reset-policy-day")
                .text_color(paint.primary)
                .worded(cx.text("projects.policies.resetDate"))
                .on_click(cx.listener(|this, _, window, cx| this.reset(window, cx)))
                .named("reset-policy-day")
        });
        row()
            .flex_wrap()
            .items_end()
            .gap(px(12.))
            .px(px(14.))
            .py(px(12.))
            .rounded(px(12.))
            .border_1()
            .border_color(paint.outline_variant)
            .bg(paint.surface_tonal)
            .child(day)
            .child(question)
            .child(row().gap(px(8.)).child(check).children(today))
    }
    fn draw_all(&self, cx: &mut Context<Self>) -> AnyElement {
        let all = match &self.policies {
            Loaded::Waiting => return waiting(cx).into_any_element(),
            Loaded::Failed(error) => {
                let again = cx.listener(|this, _, _, cx| this.read(cx));
                return failed(error, again, cx).into_any_element();
            }
            Loaded::Ready(all) => all,
        };
        let shown = all.iter().find(|one| Some(&one.id) == self.wanted.as_ref());
        let Some(shown) = shown.or(all.first()) else {
            return quiet(cx.text("projects.policies.empty"), cx)
                .relative()
                .w_full()
                .px(px(16.))
                .py(px(44.))
                .text_center()
                .named("no-policies")
                .into_any_element();
        };
        let lines = all
            .iter()
            .map(|one| self.draw_line(one, one.id == shown.id, cx));
        let lines = column().gap(px(8.)).children(lines.collect::<Vec<_>>());
        let policy = self.draw_policy(shown, cx);
        let both = if self.narrow {
            column().child(lines).child(policy)
        } else {
            let part = |share: f32, least: f32| {
                let part = div().flex_basis(px(0.)).min_w(px(least));
                part.flex_grow(share)
            };
            row()
                .items_start()
                .child(part(1., 260.).child(lines))
                .child(part(1.4, 300.).child(policy))
        };
        both.gap(px(16.)).into_any_element()
    }
}
/// A word or two in a color of their own.
fn pill(words: SharedString, ground: Hsla, ink: Hsla) -> Div {
    div()
        .flex_none()
        .px(px(8.))
        .py(px(2.))
        .rounded_full()
        .text_size(px(12.))
        .line_height(px(16.))
        .font_weight(MEDIUM)
        .bg(ground)
        .text_color(ink)
        .child(words)
}
impl Render for Policies {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let room = measured(
            |this: &mut Self, room, cx| {
                let narrow = room.width < px(NARROW);
                if std::mem::replace(&mut this.narrow, narrow) != narrow {
                    cx.notify();
                }
            },
            cx,
        );
        let error = self.error.clone().map(|error| {
            div()
                .relative()
                .text_color(cx.paint().error)
                .child(error)
                .named("policy-problem")
        });
        let page = pieces::page(WIDE)
            .child(small(cx.text("projects.policies.subtitle"), cx))
            .child(self.draw_bar(cx))
            .children(error)
            .children(self.draw_answer(cx))
            .child(self.draw_all(cx));
        column()
            .size_full()
            .child(main_head(cx).child(heading(cx.text("projects.policies.heading"))))
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .child(room)
                    .child(div().size_full().overflow_y_scrollbar().child(page))
                    .named("policies"),
            )
    }
}
