//! Who decides while the person is away, and what the person's own agent may decide for them: a dialog over the list,
//! as the page's `DelegationModal.tsx`.

use crate::{
    about::About,
    amount,
    cover::{Changed, Scope, around},
    model::{
        AgentDelegation, AgentDelegationList, AgentDelegationSet, Delegate, DelegateGet,
        DelegateSet, Template,
    },
};
use gpui::{
    AnyElement, App, AppContext, Context, Div, Entity, FontWeight, IntoElement, Render,
    SharedString, Subscription, Window, div, prelude::*, px,
};
use gpui_component::{
    Disableable, WindowExt,
    button::{Button, ButtonVariants},
    calendar::Date as Picked,
    date_picker::{DatePickerEvent, DatePickerState},
    input::{InputEvent, InputState},
};
use jiff::{ToSpan, civil::Date};
use ows_api::approvals as api;
use ows_ui::{
    Calls, Loaded, Named, Off, Paints, Route, Sides, When, Words,
    checkbox::Checkbox,
    money::money,
    open,
    parts::{
        Waits, Worded, bare, button, column, confirm, failed, field, framed, input, pointed, quiet,
        row, small_button, toast, toast_problem, waiting_rows,
    },
    pick::{Chosen, Day, People, Someone, choice_field},
    said,
};

/// Opens the dialog.
pub fn ask(about: Entity<About>, window: &mut Window, cx: &mut App) {
    said::done(window, cx);
    let page = cx.new(|cx| Delegations::new(about, window, cx));
    window.open_dialog(cx, move |dialog, _, cx| {
        let close = bare(button("close-delegations"), cx)
            .label(cx.text("approvals.action.close"))
            .on_click(|_, window, cx| window.close_dialog(cx))
            .named("close-delegations");
        framed(dialog, cx.text("approvals.delegation.title"), 640.)
            .child(page.clone())
            .footer(row().w_full().justify_to_end().child(close))
    });
}

/// Which of the two the dialog shows.
#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Away,
    Agent,
}

struct Delegations {
    about: Entity<About>,
    tab: Tab,
    away: Loaded<Option<Delegate>>,
    person: Entity<People>,
    from: Entity<DatePickerState>,
    to: Entity<DatePickerState>,
    reason: Entity<InputState>,
    scope: Entity<Scope>,
    agent: Loaded<Vec<AgentDelegation>>,
    template: Option<String>,
    approve: bool,
    decline: bool,
    most: Entity<InputState>,
    /// It follows the template until somebody writes one: a limit in a currency its requests are never in would not
    /// hold.
    currency: Entity<InputState>,
    typed: bool,
    busy: bool,
    _heard: Vec<Subscription>,
}

impl Delegations {
    fn new(about: Entity<About>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let line =
            |hint: SharedString, value: &str, window: &mut Window, cx: &mut Context<Self>| {
                let value = value.to_owned();
                cx.new(|cx| {
                    InputState::new(window, cx)
                        .placeholder(hint)
                        .default_value(value)
                })
            };
        let hint = cx.text("approvals.delegation.delegatePlaceholder");
        let person = cx.new(|cx| People::new(hint, window, cx).one());
        let (from, to) = (
            ows_ui::pick::date_field(None, window, cx),
            ows_ui::pick::date_field(None, window, cx),
        );
        let hint = cx.text("approvals.delegation.reasonPlaceholder");
        let reason = line(hint, "", window, cx);
        let most = line("".into(), "1000", window, cx);
        let currency = line("".into(), "", window, cx);
        let scope = cx.new(|_| Scope::new(about.clone(), None, false));
        let heard = vec![
            cx.observe_in(&about, window, |this, _, window, cx| {
                this.follow_currency(window, cx);
                cx.notify();
            }),
            cx.subscribe(&person, |_, _, _: &Chosen, cx| cx.notify()),
            cx.subscribe(&from, |_, _, _: &DatePickerEvent, cx| cx.notify()),
            cx.subscribe(&to, |_, _, _: &DatePickerEvent, cx| cx.notify()),
            cx.subscribe(&scope, |_, _, _: &Changed, cx| cx.notify()),
            cx.subscribe(&most, |_, _, _: &InputEvent, cx| cx.notify()),
            cx.subscribe(&currency, |this, field, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    this.typed = field.read(cx).value().trim() != this.own_currency(cx);
                }
            }),
            cx.follow(&["approvals."], |this, cx| this.read_agent(cx)),
        ];
        let mut this = Self {
            about,
            tab: Tab::Away,
            away: Loaded::Waiting,
            person,
            from,
            to,
            reason,
            scope,
            agent: Loaded::Waiting,
            template: None,
            approve: true,
            decline: false,
            most,
            currency,
            typed: false,
            busy: false,
            _heard: heard,
        };
        this.show(None, window, cx);
        this.follow_currency(window, cx);
        this.read(window, cx);
        this.read_agent(cx);
        this
    }

    fn read(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        cx.call_in::<DelegateGet>(
            window,
            api::DelegateGetInput {},
            |this, answer, window, cx| {
                this.away = match answer {
                    Ok(answer) => {
                        this.show(answer.delegate.as_ref(), window, cx);
                        Loaded::Ready(answer.delegate)
                    }
                    Err(error) => Loaded::Failed(error),
                };
                cx.notify();
            },
        );
    }
    /// The currency requests of the chosen template are in.
    fn own_currency(&self, cx: &App) -> String {
        let template = self.chosen(cx);
        template.map_or_else(|| "USD".into(), |one| amount::currency_of(&one))
    }
    fn follow_currency(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let own = self.own_currency(cx);
        if !self.typed && self.currency.read(cx).value() != own {
            self.currency
                .update(cx, |field, cx| field.set_value(own, window, cx));
        }
    }
    fn read_agent(&mut self, cx: &mut Context<Self>) {
        cx.read::<AgentDelegationList>("", api::AgentDelegationListInput {}, |this, answer, _| {
            this.agent.take(answer.map(|answer| answer.delegations));
        });
    }

    /// Fills the fields with what holds, or with a week from today.
    fn show(&mut self, away: Option<&Delegate>, window: &mut Window, cx: &mut Context<Self>) {
        let today = cx.clock().now().date();
        let day = |ms: i64, cx: &Context<Self>| cx.clock().at(ms).date();
        let (from, to) = match away {
            Some(away) => (day(away.starts_at, cx), day(away.ends_at, cx)),
            None => (today, today.checked_add(7.days()).unwrap_or(today)),
        };
        for (field, date) in [(&self.from, from), (&self.to, to)] {
            field.update(cx, |field, cx| {
                field.set_date(Picked::Single(Some(date)), window, cx)
            });
        }
        let person = away.map(|away| {
            let name = away
                .delegate_user_name
                .clone()
                .unwrap_or_else(|| away.delegate_user_id.clone());
            Someone::person(away.delegate_user_id.clone(), name)
        });
        self.person.update(cx, |people, cx| {
            people.set(person.into_iter().collect(), cx)
        });
        let reason = away
            .and_then(|away| away.reason.clone())
            .unwrap_or_default();
        self.reason
            .update(cx, |field, cx| field.set_value(reason, window, cx));
        self.scope.update(cx, |scope, cx| {
            scope.templates = away.and_then(|away| away.template_ids.clone());
            scope.pending = away
                .and_then(|away| away.transfer_pending)
                .unwrap_or_default();
            cx.notify();
        });
    }

    fn dates(&self, cx: &Context<Self>) -> Option<(Date, Date)> {
        let (from, to) = (
            self.from.read(cx).date().start()?,
            self.to.read(cx).date().start()?,
        );
        (from <= to).then_some((from, to))
    }
    fn is_whole(&self, cx: &Context<Self>) -> bool {
        self.dates(cx).is_some()
            && !self.person.read(cx).chosen().is_empty()
            && !self.scope.read(cx).is_open()
    }

    /// Names the person and the days before it holds.
    fn ask(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (Some((from, to)), Some(person)) = (
            self.dates(cx),
            self.person.read(cx).chosen().first().cloned(),
        ) else {
            return;
        };
        let clock = cx.clock();
        let words = [
            ("name", person.name.clone().into()),
            ("from", clock.date_of(from).into()),
            ("to", clock.date_of(to).into()),
        ];
        let lead = cx.text_with(
            if self.scope.read(cx).pending {
                "approvals.away.leadPending"
            } else {
                "approvals.away.lead"
            },
            &words,
        );
        let view = cx.entity();
        confirm(
            cx.text_with("approvals.away.title", &words[..1]),
            lead,
            cx.text("approvals.action.save"),
            false,
            move |window, cx| {
                view.update(cx, |this, cx| {
                    this.save(person.id.clone(), from, to, window, cx)
                })
            },
            window,
            cx,
        );
    }
    fn save(
        &mut self,
        person: String,
        from: Date,
        to: Date,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let zone = cx.clock().zone.clone();
        let begin = |date: Date| {
            let zoned = date.at(0, 0, 0, 0).to_zoned_datetime(zone.clone()).ok()?;
            Some(zoned.timestamp().as_millisecond())
        };
        let reason = self.reason.read(cx).value().trim().to_owned();
        let scope = self.scope.read(cx);
        let input = api::DelegateSetInput {
            template_ids: scope.templates.clone(),
            transfer_pending: Some(scope.pending),
            delegate_user_id: Some(Some(person)),
            starts_at: begin(from),
            // The last day counts as a whole.
            ends_at: to.tomorrow().ok().and_then(begin).map(|end| end - 1),
            reason: (!reason.is_empty()).then_some(reason),
            active: Some(true),
        };
        self.set(input, "approvals.delegation.saved", window, cx);
    }
    fn clear(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let input = api::DelegateSetInput {
            active: Some(false),
            ..Default::default()
        };
        self.set(input, "approvals.delegation.cleared", window, cx);
    }
    fn set(
        &mut self,
        input: api::DelegateSetInput,
        said: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.busy = true;
        cx.notify();
        cx.call_in::<DelegateSet>(window, input, move |this, answer, window, cx| {
            this.busy = false;
            match answer {
                Ok(answer) => {
                    let away = answer.delegate.filter(|away| away.active);
                    this.show(away.as_ref(), window, cx);
                    this.away = Loaded::Ready(away);
                    toast(cx.text(said), window, cx);
                }
                Err(error) => toast_problem(&error, window, cx),
            }
            cx.notify();
        });
    }

    /// Lets the person's agent decide requests of a template. It acts in the person's name, so it is asked about.
    fn grant(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(template) = self.chosen(cx) else {
            return;
        };
        let name = template.title(cx);
        let most = self.most.read(cx).value().trim().replace(',', "");
        let currency = self.currency.read(cx).value().trim().to_uppercase();
        let input = api::AgentDelegationSetInput {
            template_id: template.id.clone(),
            allow_approve: Some(self.approve),
            allow_decline: Some(self.decline),
            max_amount: Some(most.parse().ok()),
            currency: Some(Some(if currency.is_empty() {
                self.own_currency(cx)
            } else {
                currency
            })),
            active: Some(true),
            ..Default::default()
        };
        let view = cx.entity();
        confirm(
            cx.text_with("approvals.agentGrant.title", &[("name", name.into())]),
            cx.text("approvals.agentGrant.lead"),
            cx.text("approvals.delegation.grant"),
            false,
            move |window, cx| {
                view.update(cx, |this, cx| {
                    this.set_agent(input.clone(), "approvals.delegation.agentSaved", window, cx)
                });
            },
            window,
            cx,
        );
    }
    fn set_agent(
        &mut self,
        input: api::AgentDelegationSetInput,
        said: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.busy = true;
        cx.call_in::<AgentDelegationSet>(window, input, move |this, answer, window, cx| {
            this.busy = false;
            match answer {
                Ok(_) => {
                    toast(cx.text(said), window, cx);
                    this.read_agent(cx);
                }
                Err(error) => toast_problem(&error, window, cx),
            }
            cx.notify();
        });
    }
    /// The template the agent is to decide, the first until another is chosen.
    fn chosen(&self, cx: &App) -> Option<Template> {
        let all = self.about.read(cx).published();
        let known = all
            .iter()
            .position(|one| Some(&one.id) == self.template.as_ref());
        all.into_iter().nth(known.unwrap_or_default())
    }

    fn draw_away(&self, cx: &mut Context<Self>) -> AnyElement {
        let away = match &self.away {
            Loaded::Waiting => return waiting_rows(4).into_any_element(),
            Loaded::Failed(error) => {
                let again = cx.listener(|this, _, window, cx| this.read(window, cx));
                return failed(error, again, cx).into_any_element();
            }
            Loaded::Ready(away) => away.as_ref(),
        };
        let leave = away
            .and_then(|away| away.leave_request_id.clone())
            .map(|id| {
                row().child(
                    Button::new("leave-request")
                        .link()
                        .label(cx.text("approvals.cover.source"))
                        .on_click(move |_, window, cx| {
                            window.close_dialog(cx);
                            open(Route::of(["approvals", &id]), window, cx)
                        })
                        .named("leave-request"),
                )
            });
        let day = |state: &Entity<DatePickerState>, name: &'static str, words: &str, cx: &App| {
            let day = div()
                .relative()
                .child(Day::new(state).disabled(self.busy))
                .named(name);
            field(cx.text(words), day, cx).flex_1().min_w_0()
        };
        let clear = away.map(|_| {
            button("clear-delegate")
                .label(cx.text("approvals.delegation.clear"))
                .disabled(self.busy)
                .on_click(cx.listener(|this, _, window, cx| this.clear(window, cx)))
                .named("clear-delegate")
        });
        let person = div()
            .relative()
            .child(self.person.clone())
            .named("delegate");
        let reason = div()
            .relative()
            .child(input(&self.reason, cx).off(self.busy, cx))
            .named("delegate-reason");
        column()
            .gap(px(12.))
            .child(lead("approvals.delegation.awayHelp", cx))
            .children(leave)
            .child(field(
                cx.text("approvals.delegation.delegatePerson"),
                person,
                cx,
            ))
            .child(
                row()
                    .items_start()
                    .gap(px(10.))
                    .child(day(
                        &self.from,
                        "delegate-from",
                        "approvals.delegation.startDate",
                        cx,
                    ))
                    .child(day(
                        &self.to,
                        "delegate-to",
                        "approvals.delegation.endDate",
                        cx,
                    )),
            )
            .child(field(cx.text("approvals.delegation.reason"), reason, cx))
            .child(around(cx).child(self.scope.clone()))
            .child(
                row()
                    .gap(px(10.))
                    .child(
                        button("save-delegate")
                            .primary()
                            .label(cx.text("approvals.action.save"))
                            .waits(self.busy || !self.is_whole(cx), cx)
                            .on_click(cx.listener(|this, _, window, cx| this.ask(window, cx)))
                            .named("save-delegate"),
                    )
                    .children(clear),
            )
            .into_any_element()
    }

    fn draw_grant(&self, cx: &mut Context<Self>) -> Option<Div> {
        let chosen = self.chosen(cx)?.id;
        let templates = self.about.read(cx).published();
        let templates = templates
            .iter()
            .map(|one| (one.id.clone(), one.title(cx).into()))
            .collect();
        let this = cx.entity();
        let template = choice_field(
            "agent-template",
            &chosen,
            templates,
            move |template, window, cx| {
                this.update(cx, |this, cx| {
                    this.template = Some(template);
                    this.follow_currency(window, cx);
                    cx.notify();
                });
            },
        );
        let tick = |id: &'static str,
                    label: &str,
                    on: bool,
                    set: fn(&mut Self, bool),
                    cx: &mut Context<Self>| {
            let tick = Checkbox::new(id)
                .label(cx.text(label))
                .checked(on)
                .on_click(cx.listener(move |this, on: &bool, _, cx| {
                    set(this, *on);
                    cx.notify();
                }));
            pointed(tick, id)
        };
        let most = self.most.read(cx).value().trim().replace(',', "");
        let fits = most.is_empty() || most.parse::<f64>().is_ok_and(|most| most >= 0.);
        let amount = div()
            .relative()
            .child(input(&self.most, cx).off(self.busy, cx))
            .named("agent-most");
        let currency = div()
            .relative()
            .child(input(&self.currency, cx).off(self.busy, cx))
            .named("agent-currency");
        Some(
            around(cx)
                .gap(px(10.))
                .py(px(14.))
                .child(field(cx.text("approvals.new.template"), template, cx))
                .child(
                    row()
                        .flex_wrap()
                        .min_h(px(40.))
                        .gap(px(10.))
                        .child(tick(
                            "agent-approve",
                            "approvals.delegation.allowApprove",
                            self.approve,
                            |this, on| this.approve = on,
                            cx,
                        ))
                        .child(tick(
                            "agent-decline",
                            "approvals.delegation.allowDecline",
                            self.decline,
                            |this, on| this.decline = on,
                            cx,
                        )),
                )
                .child(
                    row()
                        .gap(px(10.))
                        .child(
                            field(cx.text("approvals.delegation.maxAmount"), amount, cx)
                                .flex_1()
                                .min_w_0(),
                        )
                        .child(
                            field(cx.text("approvals.delegation.currency"), currency, cx)
                                .w(px(110.))
                                .flex_none(),
                        ),
                )
                .child(
                    button("grant")
                        .primary()
                        .w_full()
                        .label(cx.text("approvals.delegation.grant"))
                        .waits(self.busy || !fits || !(self.approve || self.decline), cx)
                        .on_click(cx.listener(|this, _, window, cx| this.grant(window, cx)))
                        .named("grant"),
                ),
        )
    }
    fn draw_granted(&self, one: &AgentDelegation, cx: &mut Context<Self>) -> Div {
        let paint = cx.paint();
        let named = self
            .about
            .read(cx)
            .published()
            .into_iter()
            .find(|template| template.id == one.template_id);
        let name = named
            .map(|template| template.title(cx))
            .or(one.template_name.clone())
            .unwrap_or(one.template_id.clone());
        let most = one.max_amount.map(|most| {
            let most = money(most, Some(one.currency.as_deref().unwrap_or("USD")));
            cx.text_with(
                "approvals.delegation.limitLabel",
                &[("amount", most.as_ref().into())],
            )
        });
        let id = one.template_id.clone();
        column()
            .gap(px(8.))
            .px(px(18.))
            .py(px(16.))
            .rounded(px(8.))
            .border_1()
            .border_color(paint.outline_variant)
            .child(
                row()
                    .gap(px(12.))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .font_weight(FontWeight::BOLD)
                            .child(ows_ui::cut::cut(name.clone())),
                    )
                    .child(
                        small_button(SharedString::from(format!("revoke {id}")))
                            .worded(cx.text("approvals.delegation.revoke"))
                            .disabled(self.busy)
                            .on_click(cx.listener(move |this, _, window, cx| {
                                let input = api::AgentDelegationSetInput {
                                    template_id: id.clone(),
                                    active: Some(false),
                                    ..Default::default()
                                };
                                let said = "approvals.delegation.agentRevoked";
                                this.set_agent(input, said, window, cx);
                            }))
                            .named(format!("revoke {name}")),
                    ),
            )
            .children(most.map(|words| quiet(words, cx)))
    }
    fn draw_agent(&self, cx: &mut Context<Self>) -> AnyElement {
        match &self.agent {
            Loaded::Waiting => waiting_rows(2).into_any_element(),
            Loaded::Failed(error) => {
                let again = cx.listener(|this, _, _, cx| this.read_agent(cx));
                failed(error, again, cx).into_any_element()
            }
            Loaded::Ready(granted) => {
                let granted: Vec<_> = granted
                    .iter()
                    .map(|one| self.draw_granted(one, cx))
                    .collect();
                column()
                    .gap(px(12.))
                    .child(lead("approvals.delegation.agentHelp", cx))
                    .children(self.draw_grant(cx))
                    .children(granted)
                    .into_any_element()
            }
        }
    }
}

/// What a tab is about.
fn lead(words: &str, cx: &App) -> Div {
    quiet(cx.text(words), cx)
        .text_size(px(13.))
        .line_height(px(20.))
}

impl Render for Delegations {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tab = |tab: Tab, id: &'static str, words: &str, cx: &mut Context<Self>| {
            let on = self.tab == tab;
            button(id)
                .map(|button| if on { button.primary() } else { button })
                .label(cx.text(words))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.tab = tab;
                    cx.notify();
                }))
                .named(id)
        };
        let tabs = row()
            .flex_wrap()
            .gap(px(8.))
            .child(tab(
                Tab::Away,
                "away-tab",
                "approvals.delegation.awayTab",
                cx,
            ))
            .child(tab(
                Tab::Agent,
                "agent-tab",
                "approvals.delegation.agentTab",
                cx,
            ));
        let body = match self.tab {
            Tab::Away => self.draw_away(cx),
            Tab::Agent => self.draw_agent(cx),
        };
        column()
            .relative()
            .gap(px(20.))
            .child(tabs)
            .child(body)
            .named("delegations-page")
    }
}
