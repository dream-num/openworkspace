//! A step that decides by amount: with whom it begins, whose limits count, and what an amount would lead to. The
//! server works the route out as it would for a request, and nothing is sent.

use crate::{
    amount,
    designer::{CHANGES, Designer, share, summary},
    edit::{is_on, list, text},
    model::{Answers, EffectiveLimit, Money, Proposal, Review, Role, TemplateSimulate},
    preview,
};
use gpui::{
    App, Context, Div, Entity, FontWeight, IntoElement, Render, Role as Part, SharedString,
    Subscription, Task, WeakEntity, Window, div, prelude::*, px,
};
use gpui_component::{
    Disableable, Selectable,
    button::ButtonVariants,
    input::{InputEvent, InputState},
};
use ows_api::Value;
use ows_ui::{
    Calls, Named, Paints, Route, Sides, Words,
    money::{money, number},
    parts::{Pressed, Worded, column, field, input, quiet, row, small_button, tonal, waiting},
    pick::{Chosen, People, choice_field},
    workspace::open_in_browser,
};
use serde_json::json;
use std::{collections::HashSet, time::Duration};

/// Where an administrator says what every role may decide.
const LIMITS: &str = "#/admin/p/approvals.management/limits";

pub struct Limits {
    designer: WeakEntity<Designer>,
    step: String,
    /// Where the step stands in the design, which its designer says each time it draws it.
    place: String,
    /// What is simulated: the design with the limits it would change.
    input: Value,
    amount: Entity<InputState>,
    currency: String,
    requester: Entity<People>,
    review: Option<Review>,
    error: Option<SharedString>,
    busy: bool,
    turn: usize,
    waits: Option<Task<()>>,
    shows_before: bool,
    /// The limit of a role for this template, while it is written.
    writes: bool,
    role: String,
    maximum: Entity<InputState>,
    unit: Entity<InputState>,
    _heard: Vec<Subscription>,
}

fn number_of(state: &Entity<InputState>, cx: &App) -> Option<f64> {
    let said = state.read(cx).value().trim().parse::<f64>().ok();
    said.filter(|value| value.is_finite())
}
fn is_code(code: &str) -> bool {
    code.len() == 3 && code.bytes().all(|letter| letter.is_ascii_uppercase())
}
/// A text that opens and closes what stands below it.
fn fold(
    id: &'static str,
    words: SharedString,
    open: bool,
    act: impl Fn(&mut Limits, &mut Context<Limits>) + 'static,
    cx: &Context<Limits>,
) -> Div {
    let line = summary(words.clone(), open, cx)
        .id(id)
        .role(Part::Button)
        .aria_label(words)
        .aria_expanded(open)
        .relative()
        .pressed(cx.paint().primary)
        .on_click(cx.listener(move |this, _, _, cx| {
            act(this, cx);
            cx.notify();
        }));
    row().child(line.named(id))
}
/// One of the fields that stand in a row here, as many as have room.
fn some(value: Div) -> Div {
    share(1., value).min_w(px(128.))
}

impl Limits {
    fn new(
        designer: Entity<Designer>,
        step: String,
        place: String,
        input: Value,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let line =
            |cx: &mut Context<Self>, window: &mut Window| cx.new(|cx| InputState::new(window, cx));
        let (amount, maximum) = (line(cx, window), line(cx, window));
        let unit = cx.new(|cx| InputState::new(window, cx));
        let me = cx.text("approvals.author.me");
        let requester = cx.new(|cx| People::new(me, window, cx).one().patient());
        let heard = vec![
            cx.observe(&designer, |this: &mut Self, designer, cx| {
                let input = designer.read(cx).input();
                if this.input != input {
                    this.input = input;
                    this.look(cx);
                }
            }),
            cx.subscribe(&amount, |this: &mut Self, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    this.look(cx);
                }
            }),
            cx.subscribe(&requester, |this: &mut Self, _, _: &Chosen, cx| {
                this.look(cx)
            }),
            cx.subscribe(&maximum, |_, _, _: &InputEvent, cx| cx.notify()),
            cx.subscribe(&unit, |_, _, _: &InputEvent, cx| cx.notify()),
            // A limit may have been changed meanwhile, in the browser.
            cx.observe_window_activation(window, |this: &mut Self, window, cx| {
                if window.is_window_active() {
                    this.look(cx);
                }
            }),
        ];
        let mut this = Self {
            designer: designer.downgrade(),
            step,
            place,
            input,
            amount,
            currency: String::new(),
            requester,
            review: None,
            error: None,
            busy: false,
            turn: 0,
            waits: None,
            shows_before: false,
            writes: false,
            role: String::new(),
            maximum,
            unit,
            _heard: heard,
        };
        this.look(cx);
        this
    }

    fn form(&self) -> &Value {
        &self.input["design"]["formSchema"]
    }
    fn rule(&self) -> Option<Value> {
        let place = format!("/design{}/target", self.place);
        amount::rule(self.input.pointer(&place)?)
    }
    /// The currencies the form offers.
    fn currencies(&self) -> Vec<String> {
        let asked = text(self.form(), "/currencyFieldId");
        let fields = list(self.form(), "/fields");
        let known = fields.iter().find(|field| text(field, "/id") == asked);
        let options = known.map_or(&[][..], |field| list(field, "/options"));
        let label = |one: &Value| one["label"].as_str().or(one.as_str()).map(str::to_owned);
        options.iter().filter_map(label).collect()
    }
    fn chosen_currency(&self) -> &str {
        let offered = self.currencies().contains(&self.currency);
        if offered { &self.currency } else { "" }
    }
    /// The currency an amount is in: the chosen one, that of the last answer, or the form's own.
    fn unit(&self) -> String {
        let found = self
            .review
            .as_ref()
            .and_then(|review| review.previews.first())
            .and_then(|preview| preview.currency.as_deref());
        let all = [
            self.chosen_currency(),
            found.unwrap_or_default(),
            text(self.form(), "/defaultCurrency"),
        ];
        let known = all.into_iter().find(|code| !code.is_empty());
        known.unwrap_or("USD").to_owned()
    }
    /// The limits the draft would change: what was said here, or else what the server keeps with it.
    fn changes(&self) -> Vec<Proposal> {
        match self.input.get(CHANGES) {
            Some(changes) => serde_json::from_value(changes.clone()).unwrap_or_default(),
            None => self
                .review
                .as_ref()
                .and_then(|review| review.limit_changes.clone())
                .unwrap_or_default(),
        }
    }
    /// The roles the rule names, or all where it names none.
    fn holds(rule: &Value, role: &str) -> bool {
        let named = list(rule, "/roleIds");
        !amount::by_role(rule) || named.is_empty() || named.iter().any(|id| id == role)
    }

    /// Asks what the amount would lead to, once nothing more is typed for a moment.
    fn look(&mut self, cx: &mut Context<Self>) {
        cx.notify();
        self.turn += 1;
        self.error = None;
        self.busy = amount::field(self.form()).is_some();
        if !self.busy {
            (self.review, self.waits) = (None, None);
            return;
        }
        self.waits = Some(cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(300))
                .await;
            let _ = this.update(cx, |this, cx| this.simulate(cx));
        }));
    }
    fn simulate(&mut self, cx: &mut Context<Self>) {
        let turn = self.turn;
        let mut input = self.input.clone();
        let sample = number_of(&self.amount, cx).map_or_else(
            || Answers::new().into(),
            |sum| amount::sample(self.form(), sum, self.chosen_currency()),
        );
        input["samples"] = json!([sample]);
        input["limitNodeId"] = self.step.clone().into();
        if let Some(who) = self.requester.read(cx).ids().pop() {
            input["requesterId"] = who.into();
        }
        cx.call::<TemplateSimulate>(input, move |this, answer, cx| {
            // Something was changed while the server thought.
            if this.turn != turn {
                return;
            }
            this.busy = false;
            match answer {
                Ok(review) => this.review = Some(review),
                Err(error) => (this.review, this.error) = (None, Some(cx.problem(&error))),
            }
            cx.notify();
        });
    }

    fn in_design(
        &self,
        act: impl FnOnce(&mut Designer, &mut Context<Designer>),
        cx: &mut Context<Self>,
    ) {
        // Without its designer the step is gone, and nobody can press this.
        let _ = self.designer.update(cx, act);
    }
    fn put_rule(&self, act: impl FnOnce(&mut Value), cx: &mut Context<Self>) {
        let Some(mut rule) = self.rule() else { return };
        act(&mut rule);
        rule["requireCoverage"] = true.into();
        let place = format!("{}/target", self.place);
        let target = json!({ "kind": "manager_chain", "stopRule": rule });
        self.in_design(|designer, cx| designer.put(&place, target, cx), cx);
    }
    fn put_changes(&self, changes: &[Proposal], cx: &mut Context<Self>) {
        let changes = json!(changes);
        let place = format!("/{CHANGES}");
        self.in_design(|designer, cx| designer.put(&place, changes, cx), cx);
    }
    /// Says what the role holds for this template once it is published, or that its own limit counts again.
    fn propose(&self, limit: Option<Money>, cx: &mut Context<Self>) {
        let roles = self.designer.read_with(cx, |designer, _| {
            let known = designer.roles.iter().find(|role| role.id == self.role);
            known.map(|role| role.version)
        });
        let Ok(Some(version)) = roles else { return };
        let mut changes = self.changes();
        let expected_version = self.version(&changes);
        changes.retain(|change| change.role_id != self.role);
        changes.push(Proposal {
            role_id: self.role.clone(),
            expected_role_version: version,
            expected_version,
            approval_limit: limit,
        });
        self.put_changes(&changes, cx);
    }
    /// The version of the template's own limit for the role that is written, nought where there is none.
    fn version(&self, changes: &[Proposal]) -> i64 {
        let pending = changes.iter().find(|change| change.role_id == self.role);
        pending.map_or_else(
            || {
                self.limit_of(&self.role)
                    .and_then(|limit| limit.version)
                    .unwrap_or_default()
            },
            |change| change.expected_version,
        )
    }
    fn limit_of(&self, role: &str) -> Option<&EffectiveLimit> {
        let limits = self.review.as_ref()?.effective_limits.as_ref()?;
        limits.iter().find(|limit| limit.role_id == role)
    }
    fn choose_role(&mut self, role: String, window: &mut Window, cx: &mut Context<Self>) {
        let limit = self.limit_of(&role).map(|limit| &limit.approval_limit);
        let (sum, unit) = limit.map_or_else(
            || (String::new(), self.unit()),
            |limit| (limit.amount.to_string(), limit.currency.clone()),
        );
        self.role = role;
        self.maximum
            .update(cx, |line, cx| line.set_value(sum, window, cx));
        self.unit
            .update(cx, |line, cx| line.set_value(unit, window, cx));
        cx.notify();
    }
}

impl Limits {
    fn draw_rule(
        &self,
        rule: &Value,
        roles: &[Role],
        fields: &[(String, SharedString)],
        cx: &mut Context<Self>,
    ) -> Div {
        let this = cx.entity();
        let by_role = amount::by_role(rule);
        let begins = choice_field(
            format!("begins {}", self.step),
            &by_role,
            vec![
                (false, cx.text("approvals.target.manager")),
                (true, cx.text("approvals.limits.byRole")),
            ],
            move |by_role, _, cx| {
                let source = if by_role {
                    "role_holders"
                } else {
                    "manager_chain"
                };
                this.update(cx, |this, cx| {
                    this.put_rule(
                        |rule| {
                            rule["source"] = source.into();
                            crate::edit::put(rule, "/fallbackRoleId", None);
                        },
                        cx,
                    )
                });
            },
        );
        let this = cx.entity();
        let after = (!by_role).then(|| {
            let covers = is_on(rule, "/requireCoverage");
            let now = match text(rule, "/fallbackRoleId") {
                "" if !covers => "legacy",
                id => id,
            };
            let old = (!covers).then(|| ("legacy".to_owned(), cx.text("approvals.limits.legacy")));
            let named = roles
                .iter()
                .map(|role| (role.id.clone(), SharedString::from(&role.name)));
            let choices = old
                .into_iter()
                .chain([(String::new(), cx.text("approvals.limits.stop"))])
                .chain(named)
                .collect();
            let button = choice_field(
                format!("after {}", self.step),
                &now.to_owned(),
                choices,
                move |role: String, _, cx| {
                    // What an earlier version did cannot be chosen again.
                    if role == "legacy" {
                        return;
                    }
                    this.update(cx, |this, cx| {
                        let role = (!role.is_empty()).then(|| role.into());
                        this.put_rule(|rule| crate::edit::put(rule, "/fallbackRoleId", role), cx)
                    });
                },
            );
            field(cx.text("approvals.limits.fallback"), button, cx)
        });
        let chosen = amount::field(self.form());
        let designer = self.designer.clone();
        let sum = (fields.len() > 1 || chosen.is_none()).then(|| {
            let now = chosen
                .as_ref()
                .map(|field| text(field, "/id").to_owned())
                .unwrap_or_default();
            let none = chosen
                .is_none()
                .then(|| (String::new(), cx.text("approvals.routing.fieldMissing")));
            let choices = none.into_iter().chain(fields.iter().cloned()).collect();
            let button = choice_field(
                format!("counts {}", self.step),
                &now,
                choices,
                move |id: String, _, cx| {
                    if !id.is_empty() {
                        let _ = designer.update(cx, |designer, cx| {
                            designer.put("/formSchema/amountFieldId", id, cx)
                        });
                    }
                },
            );
            field(cx.text("approvals.designer.amountField"), button, cx)
        });
        row()
            .flex_wrap()
            .items_start()
            .gap(px(10.))
            .child(some(field(cx.text("approvals.limits.start"), begins, cx)))
            .children(after.map(some))
            .children(sum.map(some))
    }

    /// The limits that count for this step, and what the draft would change about them.
    fn draw_effective(&self, rule: &Value, roles: &[Role], cx: &mut Context<Self>) -> Option<Div> {
        let paint = cx.paint();
        let review = self.review.as_ref()?;
        let limits: Vec<_> = review
            .effective_limits
            .as_ref()?
            .iter()
            .filter(|limit| Self::holds(rule, &limit.role_id))
            .collect();
        // After the managers only the one role is asked.
        let any = amount::by_role(rule) || !is_on(rule, "/requireCoverage");
        let counts = |limit: &&&EffectiveLimit| {
            any || !limit.holders.is_empty() || limit.role_id == text(rule, "/fallbackRoleId")
        };
        let lines: Vec<_> = limits
            .iter()
            .filter(counts)
            .enumerate()
            .map(|(at, limit)| {
                let holders = if limit.holders.is_empty() {
                    cx.text("approvals.limits.noHolder")
                } else {
                    limit.holders.join(" \u{b7} ").into()
                };
                let sum = &limit.approval_limit;
                row()
                    .relative()
                    .flex_wrap()
                    .items_baseline()
                    .gap_x(px(10.))
                    .gap_y(px(4.))
                    .py(px(6.))
                    .when(at > 0, |line| {
                        line.border_t_1().border_color(paint.outline_variant)
                    })
                    .child(
                        column()
                            .min_w_0()
                            .me_auto()
                            .child(limit.role_name.clone())
                            .child(quiet(holders, cx)),
                    )
                    .child(
                        div()
                            .font_weight(FontWeight::BOLD)
                            .child(money(sum.amount, Some(&sum.currency))),
                    )
                    .child(quiet(source_words(&limit.source, cx), cx))
                    .named(format!("limit {}", limit.role_name))
            })
            .collect();
        let none = lines.is_empty().then(|| {
            quiet(
                cx.text(if limits.is_empty() {
                    "approvals.limits.empty"
                } else {
                    "approvals.limits.noHolder"
                }),
                cx,
            )
        });
        let changes = self.changes();
        let title = if changes.is_empty() && review.previous_previews.is_none() {
            "approvals.limits.effective"
        } else {
            "approvals.limits.after"
        };
        let manage = review.can_manage_limits.then(|| {
            small_button("manage-limits")
                .ghost()
                .worded(cx.text("approvals.limits.manage"))
                .text_color(paint.primary)
                .on_click(|_, _, cx| {
                    if let Some(page) = Route::parse(LIMITS, "") {
                        open_in_browser(&page, cx);
                    }
                })
                .named("manage-limits")
        });
        let drafts = review
            .can_manage_limits
            .then(|| self.draw_drafts(rule, roles, &changes, cx));
        let head = row()
            .min_h(px(28.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .font_weight(FontWeight::BOLD)
                    .says(cx.text(title)),
            )
            .children(manage);
        Some(
            column()
                .relative()
                .gap(px(10.))
                .p(px(12.))
                .rounded(px(8.))
                .bg(paint.surface_tonal)
                .child(head)
                .children((!lines.is_empty()).then(|| column().children(lines)))
                .children(none)
                .children(drafts)
                .named("effective-limits"),
        )
    }
    fn draw_drafts(
        &self,
        rule: &Value,
        roles: &[Role],
        changes: &[Proposal],
        cx: &mut Context<Self>,
    ) -> Div {
        let name = |id: &str| {
            let role = roles.iter().find(|role| role.id == id);
            role.map_or(id, |role| &role.name).to_owned()
        };
        let pending: Vec<_> = changes
            .iter()
            .enumerate()
            .map(|(at, change)| {
                let mut rest = changes.to_vec();
                rest.remove(at);
                let name = name(&change.role_id);
                let undo = small_button(("undo-limit", at))
                    .ghost()
                    .worded(cx.text("approvals.author.undo"))
                    .text_color(cx.paint().primary)
                    .on_click(cx.listener(move |this, _, _, cx| this.put_changes(&rest, cx)))
                    .named(format!("undo-limit {name}"));
                row()
                    .gap(px(8.))
                    .child(quiet(change_words(change, &name, cx), cx))
                    .child(undo)
            })
            .collect();
        let words = cx.text("approvals.limits.stage");
        let shut = fold(
            "draft-limit",
            words,
            self.writes,
            |this, _| this.writes = !this.writes,
            cx,
        );
        let form = self
            .writes
            .then(|| self.draw_draft(rule, roles, changes, cx));
        column()
            .gap(px(8.))
            .children(pending)
            .child(shut)
            .children(form)
    }
    fn draw_draft(
        &self,
        rule: &Value,
        roles: &[Role],
        changes: &[Proposal],
        cx: &mut Context<Self>,
    ) -> Div {
        let this = cx.entity();
        let named = roles.iter().filter(|role| Self::holds(rule, &role.id));
        let named = named.map(|role| (role.id.clone(), SharedString::from(&role.name)));
        let choices = std::iter::once((String::new(), cx.text("approvals.author.noRole")))
            .chain(named)
            .collect();
        let who = choice_field(
            format!("limit-role {}", self.step),
            &self.role,
            choices,
            move |role, window, cx| {
                this.update(cx, |this, cx| this.choose_role(role, window, cx));
            },
        );
        let role = roles.iter().find(|role| role.id == self.role).map(|role| {
            let own = role.approval_limit.as_ref().map_or_else(
                || cx.text("approvals.limits.noGeneral"),
                |limit| {
                    let sum = money(limit.amount, Some(&limit.currency));
                    format!("{} \u{b7} {sum}", cx.text("approvals.limits.generalLimit")).into()
                },
            );
            let code = self.unit.read(cx).value().trim().to_uppercase();
            let sum = number_of(&self.maximum, cx).filter(|sum| *sum >= 0.);
            let limit = sum.filter(|_| is_code(&code)).map(|amount| Money {
                amount,
                currency: code,
            });
            let apply = tonal(small_button("apply-limit"), cx)
                .worded(cx.text("approvals.author.apply"))
                .disabled(limit.is_none())
                .on_click(cx.listener(move |this, _, _, cx| this.propose(limit.clone(), cx)))
                .named("apply-limit");
            let remove = (self.version(changes) > 0).then(|| {
                small_button("remove-limit")
                    .ghost()
                    .worded(cx.text("approvals.limits.remove"))
                    .text_color(cx.paint().primary)
                    .on_click(cx.listener(|this, _, _, cx| this.propose(None, cx)))
                    .named("remove-limit")
            });
            let line = |state: &Entity<InputState>, name: &'static str| {
                div().relative().child(input(state, cx)).named(name)
            };
            column()
                .gap(px(10.))
                .child(quiet(own, cx))
                .child(
                    row()
                        .items_start()
                        .gap(px(10.))
                        .child(
                            share(
                                1.,
                                field(
                                    cx.text("approvals.limits.maximum"),
                                    line(&self.maximum, "maximum"),
                                    cx,
                                ),
                            )
                            .min_w(px(90.)),
                        )
                        .child(
                            share(
                                1.,
                                field(
                                    cx.text("approvals.delegation.currency"),
                                    line(&self.unit, "limit-currency"),
                                    cx,
                                ),
                            )
                            .min_w(px(90.)),
                        ),
                )
                .child(row().gap(px(8.)).child(apply).children(remove))
        });
        column()
            .gap(px(10.))
            .child(field(cx.text("approvals.designer.orgRole"), who, cx))
            .children(role)
    }

    /// The amount to try, with the amounts at which somebody else decides.
    fn draw_sample(&self, rule: &Value, cx: &mut Context<Self>) -> Div {
        let paint = cx.paint();
        let (now, unit) = (number_of(&self.amount, cx), self.unit());
        let line = div()
            .relative()
            .child(input(&self.amount, cx))
            .named("sample-amount");
        let currencies = self.currencies();
        let currency = if currencies.len() > 1 {
            let this = cx.entity();
            let choices = currencies
                .into_iter()
                .map(|code| (code.clone(), SharedString::from(code)))
                .collect();
            let button = choice_field(
                format!("sample-currency {}", self.step),
                &unit,
                choices,
                move |code, _, cx| {
                    this.update(cx, |this, cx| {
                        this.currency = code;
                        this.look(cx);
                    });
                },
            );
            some(field(cx.text("approvals.delegation.currency"), button, cx))
        } else {
            row().flex_none().h(px(36.)).child(unit.clone())
        };
        let limits = self
            .review
            .as_ref()
            .and_then(|review| review.effective_limits.as_deref())
            .unwrap_or_default();
        let held = limits
            .iter()
            .filter(|limit| !limit.holders.is_empty() && Self::holds(rule, &limit.role_id))
            .map(|limit| &limit.approval_limit);
        let turns = amount::thresholds(held, rule, &unit);
        let turns: Vec<_> = turns
            .into_iter()
            .enumerate()
            .map(|(at, value)| {
                let words = number(value, 6);
                small_button(("turn", at))
                    .selected(now == Some(value))
                    .worded(words.clone())
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.amount
                            .update(cx, |line, cx| line.set_value(value.to_string(), window, cx));
                        this.look(cx);
                    }))
                    .named(format!("turn {words}"))
            })
            .collect();
        let turns = (!turns.is_empty()).then(|| {
            row()
                .id("turns")
                .max_h(px(104.))
                .overflow_y_scroll()
                .flex_wrap()
                .gap(px(8.))
                .child(
                    div()
                        .text_size(px(12.))
                        .says(cx.text("approvals.author.examples")),
                )
                .children(turns)
        });
        let who = div()
            .relative()
            .child(self.requester.clone())
            .named("sample-requester");
        column()
            .gap(px(12.))
            .text_color(paint.on_surface)
            .child(
                row()
                    .items_end()
                    .gap(px(10.))
                    .child(some(field(cx.text("approvals.limits.sample"), line, cx)))
                    .child(currency),
            )
            .children(turns)
            .child(field(cx.text("approvals.author.as"), who, cx))
            .child(quiet(cx.text("approvals.limits.quickHelp"), cx))
    }

    /// What the amount leads to, beside what it leads to today where the draft changes a limit.
    fn draw_result(&self, cx: &mut Context<Self>) -> Div {
        let paint = cx.paint();
        let error = self.error.clone().map(|words| {
            row()
                .relative()
                .gap(px(8.))
                .text_color(paint.error)
                .says(words)
                .child(
                    small_button("retry")
                        .ghost()
                        .worded(cx.text("approvals.definition.retry"))
                        .text_color(paint.primary)
                        .on_click(cx.listener(|this, _, _, cx| this.look(cx)))
                        .named("retry"),
                )
        });
        let review = self.review.as_ref();
        let issues = review.into_iter().flat_map(|review| &review.issues);
        let issues: Vec<_> = issues
            .map(|issue| {
                div()
                    .text_color(if issue.severity == "error" {
                        paint.error
                    } else {
                        paint.on_surface_variant
                    })
                    .says(issue.message.clone())
            })
            .collect();
        let sum = number_of(&self.amount, cx);
        let departments = self
            .designer
            .read_with(cx, |designer, cx| designer.departments(cx))
            .unwrap_or_default();
        let draw = |found: &crate::model::Preview, whole: bool| {
            let mut found = found.clone();
            // The other fields are empty here, which says nothing about the route.
            let omitted = self.omitted(&found);
            found
                .blocking_errors
                .retain(|words| !omitted.contains(words));
            let other = found.amount != sum || found.amount.is_none_or(|sum| sum < 0.);
            if !whole && !self.busy && other {
                found.steps.clear();
            }
            preview::draw_trial(&found, Some(&self.step), &departments, cx)
        };
        let found = review
            .filter(|_| sum.is_some())
            .and_then(|review| Some((review.previews.first()?, review.previous_previews.as_ref())));
        let found = found.map(|(found, before)| {
            let before = before.and_then(|all| all.first()).map(|before| {
                let words = cx.text("approvals.limits.before");
                let shut = fold(
                    "before-change",
                    words,
                    self.shows_before,
                    |this, _| this.shows_before = !this.shows_before,
                    cx,
                );
                let route = self
                    .shows_before
                    .then(|| draw(before, true).relative().named("route-before"));
                column()
                    .gap(px(8.))
                    .child(shut)
                    .children(route)
                    .child(preview::strong(cx.text("approvals.limits.after")))
            });
            column()
                .gap(px(12.))
                .children(before)
                .child(draw(found, false).relative().map(|route| {
                    if self.busy {
                        route
                    } else {
                        route.named("route-now")
                    }
                }))
        });
        // The answer to what stood here before stays in its place, so that nothing moves under the pointer.
        let found = column()
            .gap(px(12.))
            .when(self.busy, |old| old.opacity(0.4))
            .children(issues)
            .children(found);
        column()
            .gap(px(12.))
            .child(
                div()
                    .relative()
                    .h(px(3.))
                    .children(self.busy.then(|| waiting(cx))),
            )
            .children(error)
            .child(found)
    }
    fn omitted(&self, found: &crate::model::Preview) -> HashSet<String> {
        let form = self.form();
        let chosen = text(form, "/amountFieldId");
        let counts = |id: &str| {
            id == chosen
                || id == text(form, "/currencyFieldId")
                || list(form, "/fields")
                    .iter()
                    .any(|field| text(field, "/id") == id && text(field, "/totalFieldId") == chosen)
        };
        let errors = found.field_errors.iter();
        errors
            .filter(|error| !counts(&error.field_id))
            .map(|error| error.message.clone())
            .collect()
    }
}

/// Whether a limit is the template's own or the role's.
pub fn source_words(source: &str, cx: &App) -> SharedString {
    cx.text(if source == "template" {
        "approvals.limits.template"
    } else {
        "approvals.limits.generalLimit"
    })
}
/// What a role would hold for the template.
pub fn change_words(change: &Proposal, role: &str, cx: &App) -> SharedString {
    let limit = change.approval_limit.as_ref().map_or_else(
        || cx.text("approvals.limits.generalLimit"),
        |limit| money(limit.amount, Some(&limit.currency)),
    );
    format!("{role} \u{b7} {limit}").into()
}

impl Render for Limits {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(rule) = self.rule() else {
            return div();
        };
        let known = self.designer.read_with(cx, |designer, cx| {
            (designer.roles.clone(), designer.amounts(cx))
        });
        let (roles, fields) = known.unwrap_or_default();
        let all = column()
            .gap(px(12.))
            .child(self.draw_rule(&rule, &roles, &fields, cx));
        let Some(chosen) = amount::field(self.form()) else {
            return all.child(quiet(cx.text("approvals.routing.fieldMissing"), cx));
        };
        let basis = (fields.len() == 1).then(|| {
            let id = text(&chosen, "/id");
            let label = fields.iter().find(|(known, _)| known == id);
            let label = label.map(|(_, label)| label.clone()).unwrap_or_default();
            let unit = self.unit();
            let values = [
                ("field", label.as_ref().into()),
                ("currency", unit.as_str().into()),
            ];
            quiet(cx.text_with("approvals.author.basis", &values), cx)
        });
        all.children(basis)
            .children(self.draw_effective(&rule, &roles, cx))
            .child(self.draw_sample(&rule, cx))
            .child(self.draw_result(cx))
    }
}

impl Designer {
    /// The settings of a step that decides by amount. What is tried in them stays while the step is open.
    pub(super) fn draw_limits(
        &mut self,
        place: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let step = text(&self.design, &format!("{place}/id")).to_owned();
        // A department's own route may hold a step of the same id.
        let route = place.split("/chainSpec").next().unwrap_or_default();
        let key = format!("{route} {step}");
        let limits = match self.limits.get(&key) {
            Some(limits) => limits.clone(),
            None => {
                let (designer, input) = (cx.entity(), self.input());
                let limits =
                    cx.new(|cx| Limits::new(designer, step, place.to_owned(), input, window, cx));
                self.limits.insert(key.clone(), limits.clone());
                limits
            }
        };
        limits.update(cx, |limits, _| {
            if limits.place != place {
                limits.place = place.to_owned();
            }
        });
        self.drawn.insert(key);
        div().child(limits)
    }
}
