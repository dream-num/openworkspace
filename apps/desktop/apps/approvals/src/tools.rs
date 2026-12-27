//! What helps before a template is published: a trial run that sends nothing, a look at what will change, and
//! suggestions from the assistant.

use crate::{
    about::About,
    designer::Designer,
    edit::{list, text},
    form::{self, Form},
    model::{
        Named as Entry, Proposal, Review, Role, Schema, TemplateGenerate, TemplateReview,
        TemplateSimulate,
    },
    outline, preview,
    route::change_words,
    tone::unfolds,
};
use gpui::{
    AnyElement, App, AppContext, Context, Div, Entity, FontWeight, HighlightStyle, IntoElement,
    Render, ScrollHandle, SharedString, StyledText, Subscription, Window, div, prelude::*, px,
};
use gpui_component::{
    Selectable, WindowExt,
    button::ButtonVariants,
    input::{InputEvent, TextareaState},
};
use ows_api::Value;
use ows_ui::{
    Answer, Calls, Named, Paints, Words,
    money::money,
    parts::{
        Waits, Worded, bare, button, chip, column, field, framed, glyph, quiet, row, small_button,
        waiting,
    },
    pick::{Chosen, People},
};
use serde_json::{Map, json};
use std::rc::Rc;

/// The names behind the ids in a route.
#[derive(Clone)]
pub struct Names {
    pub about: Entity<About>,
    pub departments: Vec<(String, SharedString)>,
    pub roles: Vec<Role>,
    pub groups: Vec<Entry>,
}
impl Names {
    pub fn role(&self, id: &str) -> Option<String> {
        let role = self.roles.iter().find(|role| role.id == id)?;
        Some(role.name.clone())
    }
}
/// Takes back a limit the draft would change: it is given those that stay.
pub type Undo = Rc<dyn Fn(Value, &mut App)>;

/// What the server asks back or found out about a design: a question, or what is wrong with which step.
fn draw_findings(review: &Review, cx: &App) -> Vec<AnyElement> {
    let ask = |words: &String| preview::said(words.clone(), cx).into_any_element();
    if !review.questions.is_empty() {
        return review.questions.iter().map(ask).collect();
    }
    if review.issues.is_empty() {
        return vec![];
    }
    let nodes = list(&review.design.chain_spec, "/nodes");
    let issues = review.issues.iter().map(|issue| {
        let mut nodes = nodes.iter();
        let node = nodes.find(|node| Some(text(node, "/id")) == issue.node_id.as_deref());
        let step = node.map_or(issue.node_id.as_deref(), |node| Some(text(node, "/label")));
        let words = labelled(step.unwrap_or_default(), &issue.message);
        match issue.severity.as_str() {
            "error" => div()
                .py(px(4.))
                .text_color(cx.paint().error)
                .child(words)
                .into_any_element(),
            _ => preview::said(words, cx).into_any_element(),
        }
    });
    let head = bold(cx.text("approvals.author.needs"));
    vec![column().child(head).children(issues).into_any_element()]
}
/// What is said of something, behind its name.
fn labelled(name: &str, words: &str) -> StyledText {
    if name.is_empty() {
        return StyledText::new(words.to_owned());
    }
    let name = format!("{name} \u{b7} ");
    let look = HighlightStyle {
        font_weight: Some(FontWeight::BOLD),
        ..Default::default()
    };
    StyledText::new(format!("{name}{words}")).with_highlights([(0..name.len(), look)])
}
fn bold(words: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(16.))
        .line_height(px(20.))
        .font_weight(FontWeight::BOLD)
        .child(words.into())
}
/// Whether something has to be put right first. A trial may name another requester, so that one does not count there.
fn is_blocked(review: &Review, trial: bool) -> bool {
    let stops = |issue: &crate::model::Issue| {
        issue.severity == "error" && !(trial && issue.code == "requester")
    };
    review.issues.iter().any(stops) || !review.questions.is_empty()
}
/// The limits that change with the template, and up to which amount a request has somebody to decide it.
fn draw_limits(review: &Review, names: &Names, undo: Option<&Undo>, cx: &App) -> Option<Div> {
    let changes = review.limit_changes.as_deref().unwrap_or_default();
    if changes.is_empty() && review.limit_checks.is_empty() {
        return None;
    }
    let lines = changes.iter().enumerate().map(|(at, change)| {
        let name = names
            .role(&change.role_id)
            .unwrap_or_else(|| change.role_id.clone());
        let undo = undo.cloned().map(|undo| {
            let mut rest: Vec<Proposal> = changes.to_vec();
            rest.remove(at);
            bare(small_button(("undo-limit", at)), cx)
                .worded(cx.text("approvals.author.undo"))
                .on_click(move |_, window, cx| {
                    undo(json!(rest), cx);
                    window.close_dialog(cx);
                })
                .named(format!("undo-limit {name}"))
        });
        row()
            .flex_wrap()
            .gap(px(10.))
            .child(div().child(change_words(change, &name, cx)))
            .children(undo)
    });
    let title = (!changes.is_empty()).then(|| bold(cx.text("approvals.limits.after")));
    let checks = review.limit_checks.iter().map(|check| {
        let sum = money(check.maximum.amount, Some(&check.maximum.currency), cx);
        let words = cx.text_with(
            "approvals.limits.ceiling",
            &[("amount", sum.as_ref().into())],
        );
        div().child(labelled(&check.label, &words))
    });
    Some(
        column()
            .relative()
            .gap(px(8.))
            .text_size(px(16.))
            .line_height(px(22.))
            .children(title)
            .children(lines)
            .children(checks)
            .named("limits"),
    )
}
/// What the parts that changed are called, and the route as it will be. `none` is said where nothing did.
fn draw_design(
    review: &Review,
    names: &Names,
    undo: Option<&Undo>,
    none: Option<SharedString>,
    window: &mut Window,
    cx: &mut App,
) -> Div {
    let paint = cx.paint();
    let parts = review.changes.iter().map(|part| {
        chip(
            cx.text(&format!("approvals.author.section.{part}")),
            paint.secondary_container,
            paint.on_secondary_container,
        )
    });
    let changed = match review.changes.is_empty() {
        true => none.map(|words| div().text_size(px(16.)).child(words)),
        false => Some(
            row()
                .flex_wrap()
                .gap(px(10.))
                .child(bold(cx.text("approvals.author.changed")))
                .children(parts),
        ),
    };
    let name = div()
        .text_size(px(18.))
        .line_height(px(24.))
        .font_weight(FontWeight::BOLD)
        .child(review.design.name.clone());
    let form = &review.design.form_schema;
    let route = outline::draw(list(&review.design.chain_spec, "/nodes"), form, names, cx);
    let limits = draw_limits(review, names, undo, cx);
    column()
        .gap(px(14.))
        .child(name)
        .children(limits)
        .children(changed)
        .child(route)
        .child(draw_rules(review, names, window, cx))
}
/// The fields and what holds for every request, which are out of the way until somebody asks for them.
fn draw_rules(review: &Review, names: &Names, window: &mut Window, cx: &mut App) -> Div {
    let open = window.use_keyed_state("design-rules", cx, |_, _| false);
    let (shown, paint) = (*open.read(cx), cx.paint());
    let words = cx.text("approvals.author.details");
    let line = unfolds("design-rules", None, words, shown, paint.primary, cx)
        .text_size(px(16.))
        .on_click(move |_, _, cx| {
            open.update(cx, |open, cx| {
                *open = !*open;
                cx.notify();
            })
        })
        .named("design-rules");
    let line = column().child(row().child(line));
    if !shown {
        return line;
    }
    let design = &review.design;
    let rules = crate::designer::rules(&design.special_cases);
    let hours = |name: &str| {
        let hours = rules["timeouts"][name].as_f64();
        hours.unwrap_or_default().to_string()
    };
    let late = cx.text_with(
        "approvals.author.schedule",
        &[
            ("reminder", hours("remindAfterHours").into()),
            ("escalation", hours("escalateAfterHours").into()),
        ],
    );
    let away = if rules["awayDelegate"]["enabled"] == true {
        "approvals.author.awayOn"
    } else {
        "approvals.author.awayOff"
    };
    let fields = Schema::of(&design.form_schema).fields();
    let fields = fields.iter().map(|field| {
        let asked = field.required.then(|| {
            chip(
                cx.text("approvals.designer.required"),
                paint.secondary_container,
                paint.on_secondary_container,
            )
        });
        row()
            .gap(px(6.))
            .child("\u{2022}")
            .child(div().min_w_0().child(field.label.clone()))
            .children(asked)
    });
    let others = design.department_overrides.iter().flatten().map(|one| {
        let id = text(one, "/departmentId");
        let known = names.departments.iter().find(|(known, _)| known == id);
        let name = known.map_or_else(
            || cx.text("approvals.routing.fieldMissing"),
            |(_, name)| name.clone(),
        );
        let nodes = list(one, "/chainSpec/nodes");
        column().gap(px(4.)).child(bold(name)).children(
            (!nodes.is_empty()).then(|| outline::draw(nodes, &design.form_schema, names, cx)),
        )
    });
    line.gap(px(14.))
        .text_size(px(16.))
        .line_height(px(20.))
        .child(column().pl(px(20.)).children(fields))
        .child(div().child(late))
        .child(div().child(cx.text(away)))
        .children(others)
}
fn problem(error: &Option<SharedString>, cx: &App) -> Option<Div> {
    error.clone().map(|words| {
        div()
            .relative()
            .text_color(cx.paint().error)
            .child(words)
            .named("problem")
    })
}
/// How wide these dialogs are, and what stands above and below what scrolls in them.
const WIDE: f32 = 670.;
const AROUND: f32 = 190.;
/// The body of one of these dialogs, which scrolls when it is long, with the line that says that something is on its
/// way over it.
fn body(
    id: &'static str,
    view: impl IntoElement,
    scroll: &ScrollHandle,
    busy: bool,
    window: &Window,
    cx: &App,
) -> Div {
    let most = ows_ui::frame::inner(window).size.height - px(AROUND);
    // The line keeps its place: nothing moves when the answer comes.
    let wait = div().flex_none().h(px(3.));
    let wait = wait.children(busy.then(|| waiting(cx)));
    let shown = div()
        .id(id)
        .max_h(most)
        .track_scroll(scroll)
        .overflow_y_scroll()
        .child(view);
    column().relative().child(wait).child(shown).named(id)
}
/// Cancel, and what the dialog does.
fn ends(act: impl IntoElement, cx: &App) -> Div {
    let cancel = bare(button("cancel"), cx)
        .label(cx.text("ui.cancel"))
        .on_click(|_, window, cx| window.close_dialog(cx))
        .named("cancel");
    row()
        .w_full()
        .justify_end()
        .gap(px(8.))
        .child(cancel)
        .child(act)
}

/// A look at what publishing changes, before it does.
struct Look {
    names: Names,
    undo: Option<Undo>,
    review: Option<Review>,
    error: Option<SharedString>,
    scroll: ScrollHandle,
}
impl Look {
    fn is_busy(&self) -> bool {
        self.review.is_none() && self.error.is_none()
    }
}
impl Render for Look {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let review = self.review.clone();
        let findings = review.iter().flat_map(|review| draw_findings(review, cx));
        let findings: Vec<_> = findings.collect();
        let design = review.filter(|review| review.questions.is_empty());
        let design = design.map(|review| {
            let version = match review.active_version {
                0 => cx.text("approvals.author.unpublished"),
                version => cx.text_with("approvals.author.version", &[("version", version.into())]),
            };
            draw_design(&review, &self.names, self.undo.as_ref(), None, window, cx)
                .child(preview::said(version, cx))
        });
        column()
            .gap(px(14.))
            .min_h(px(40.))
            .children(problem(&self.error, cx))
            .children(findings)
            .children(design)
    }
}

/// Shows what publishing a design changes, and publishes when the person says so. `then` is given what was reviewed.
pub fn review(
    input: Value,
    names: Names,
    undo: Option<Undo>,
    window: &mut Window,
    cx: &mut App,
    then: impl Fn(&Review, &mut Window, &mut App) + 'static,
) {
    let look = cx.new(|cx| {
        cx.call::<TemplateReview>(input, |this: &mut Look, answer, cx| {
            match answer {
                Ok(review) => this.review = Some(review),
                Err(error) => this.error = Some(cx.problem(&error)),
            }
            cx.notify();
        });
        Look {
            names,
            undo,
            review: None,
            error: None,
            scroll: ScrollHandle::new(),
        }
    });
    let then = Rc::new(then);
    window.open_dialog(cx, move |dialog, window, cx| {
        let (this, then) = (look.read(cx), then.clone());
        let review = this.review.clone().filter(|one| !is_blocked(one, false));
        let shown = body(
            "review",
            look.clone(),
            &this.scroll,
            this.is_busy(),
            window,
            cx,
        );
        let publish = button("confirm")
            .primary()
            .icon(glyph("check"))
            .label(cx.text("approvals.author.publish"))
            .waits(review.is_none(), cx)
            .on_click(move |_, window, cx| {
                if let Some(review) = &review {
                    then(review, window, cx);
                    window.close_dialog(cx);
                }
            })
            .named("confirm");
        framed(dialog, cx.text("approvals.author.review"), WIDE)
            .child(shown)
            .footer(ends(publish, cx))
    });
}

/// A trial run: the form is filled in as somebody would, and the server says who would decide. Nothing is sent.
struct Trial {
    input: Value,
    names: Names,
    form: Entity<Form>,
    requester: Entity<People>,
    checked: Option<Review>,
    ran: bool,
    busy: bool,
    error: Option<SharedString>,
    scroll: ScrollHandle,
    _heard: [Subscription; 2],
}
impl Trial {
    fn new(
        input: Value,
        slug: &str,
        names: Names,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let schema = Schema::of(&input["design"]["formSchema"]);
        let form = cx.new(|cx| Form::new(schema, slug, None, names.about.clone(), window, cx));
        let me = cx.text("approvals.author.me");
        let requester = cx.new(|cx| People::new(me, window, cx).one().patient());
        let heard = [
            cx.subscribe(&form, |this: &mut Self, _, _: &form::Changed, cx| {
                this.forget(cx)
            }),
            cx.subscribe(&requester, |this: &mut Self, _, _: &Chosen, cx| {
                this.forget(cx)
            }),
        ];
        cx.call::<TemplateReview>(input.clone(), |this, answer, cx| {
            this.took(answer, false, cx)
        });
        Self {
            input,
            names,
            form,
            requester,
            checked: None,
            ran: false,
            busy: true,
            error: None,
            scroll: ScrollHandle::new(),
            _heard: heard,
        }
    }
    /// What was found holds only for what was tried.
    fn forget(&mut self, cx: &mut Context<Self>) {
        self.ran = false;
        cx.notify();
    }
    fn took(&mut self, answer: Answer<Review>, ran: bool, cx: &mut Context<Self>) {
        self.busy = false;
        match answer {
            Ok(review) => {
                if let Some(preview) = review.previews.first().filter(|_| ran) {
                    let (computed, errors) = (
                        preview.computed_values.clone(),
                        preview.field_errors.clone(),
                    );
                    self.form.update(cx, |form, cx| {
                        form.checked(computed, errors, cx);
                        form.insist(cx);
                    });
                    // The way it takes stands below the form.
                    self.scroll.scroll_to_bottom();
                }
                (self.checked, self.ran, self.error) = (Some(review), ran, None);
            }
            Err(error) => self.error = Some(cx.problem(&error)),
        }
        cx.notify();
    }
    fn is_ready(&self) -> bool {
        let checked = self.checked.as_ref();
        !self.busy && checked.is_some_and(|review| !is_blocked(review, true))
    }
    fn run(&mut self, cx: &mut Context<Self>) {
        if !self.is_ready() {
            return;
        }
        let mut input = self.input.clone();
        input["samples"] = json!([self.form.read(cx).said()]);
        if let Some(who) = self.requester.read(cx).ids().into_iter().next() {
            input["requesterId"] = who.into();
        }
        self.busy = true;
        cx.notify();
        cx.call::<TemplateSimulate>(input, |this, answer, cx| this.took(answer, true, cx));
    }
    /// Values the route turns on, to try with one click.
    fn draw_samples(&self, review: &Review, cx: &mut Context<Self>) -> Option<Div> {
        if review.samples.is_empty() {
            return None;
        }
        let fields = list(&self.input["design"]["formSchema"], "/fields");
        let samples = review
            .samples
            .iter()
            .filter_map(|sample| sample.iter().next())
            .enumerate()
            .map(|(at, (id, value))| {
                let label = fields
                    .iter()
                    .find(|field| text(field, "/id") == id)
                    .map_or(id.as_str(), |field| text(field, "/label"));
                let words = value
                    .as_str()
                    .map_or_else(|| value.to_string(), str::to_owned);
                let on = self.form.read(cx).answers().get(id) == Some(value);
                let (id, value) = (id.clone(), value.clone());
                small_button(("sample", at))
                    .selected(on)
                    .worded(format!("{label} \u{b7} {words}"))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        let mut answers = this.form.read(cx).answers().clone();
                        answers.insert(id.clone(), value.clone());
                        let schema = Schema::of(&this.input["design"]["formSchema"]);
                        let about = this.names.about.clone();
                        this.form =
                            cx.new(|cx| Form::new(schema, "", Some(answers), about, window, cx));
                        this._heard[0] = cx
                            .subscribe(&this.form, |this: &mut Self, _, _: &form::Changed, cx| {
                                this.forget(cx)
                            });
                        this.forget(cx);
                    }))
                    .named(format!("sample {}", at + 1))
            });
        let samples: Vec<_> = samples.collect();
        Some(
            row()
                .flex_wrap()
                .gap(px(8.))
                .child(quiet(cx.text("approvals.author.examples"), cx))
                .children(samples),
        )
    }
}
impl Render for Trial {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let review = self.checked.clone();
        let review = review.as_ref();
        let samples = review.and_then(|review| self.draw_samples(review, cx));
        let findings = review.map(|review| draw_findings(review, cx));
        let result = review
            .filter(|_| self.ran)
            .and_then(|review| Some((review.previews.first()?, review.previous_previews.as_ref())))
            .map(|(found, before)| {
                let draw = |found| preview::draw_trial(found, None, &self.names.departments, cx);
                // Where the draft changes a limit, the way of today stands above.
                let before = before.and_then(|all| all.first()).map(|before| {
                    column()
                        .gap(px(14.))
                        .child(bold(cx.text("approvals.limits.before")))
                        .child(draw(before))
                        .child(bold(cx.text("approvals.limits.after")))
                });
                column()
                    .gap(px(14.))
                    .children(before)
                    .child(draw(found))
                    .relative()
                    .named("trial-result")
            });
        let form = review.map(|_| {
            let requester = div()
                .relative()
                .child(self.requester.clone())
                .named("trial-requester");
            column()
                .gap(px(14.))
                .child(preview::said(cx.text("approvals.author.testHelp"), cx))
                .child(field(cx.text("approvals.author.as"), requester, cx))
                .children(samples)
                .child(self.form.clone())
        });
        column()
            .gap(px(14.))
            .min_h(px(40.))
            .children(problem(&self.error, cx))
            .children(findings.into_iter().flatten())
            .children(form)
            .children(result)
    }
}
pub fn simulate(designer: &Designer, window: &mut Window, cx: &mut Context<Designer>) {
    let (input, slug, names) = (designer.input(), designer.slug.clone(), designer.names(cx));
    let trial = cx.new(|cx| Trial::new(input, &slug, names, window, cx));
    window.open_dialog(cx, move |dialog, window, cx| {
        let (this, asked) = (trial.read(cx), trial.clone());
        let shown = body("trial", trial.clone(), &this.scroll, this.busy, window, cx);
        let word = if this.ran {
            "approvals.author.again"
        } else {
            "approvals.author.run"
        };
        let run = button("confirm")
            .primary()
            .icon(glyph("play_arrow"))
            .label(cx.text(word))
            .waits(!this.is_ready(), cx)
            .on_click(move |_, _, cx| asked.update(cx, |trial, cx| trial.run(cx)))
            .named("confirm");
        framed(dialog, cx.text("approvals.author.simulation"), WIDE)
            .child(shown)
            .footer(ends(run, cx))
    });
}

/// Asks the assistant for a design. What it answers is looked at before it is taken.
struct Assistant {
    input: Value,
    names: Names,
    goal: Entity<TextareaState>,
    review: Option<Review>,
    busy: bool,
    error: Option<SharedString>,
    scroll: ScrollHandle,
    _heard: Subscription,
}
impl Assistant {
    fn ask(&mut self, cx: &mut Context<Self>) {
        let goal = self.goal.read(cx).value().trim().to_owned();
        if goal.is_empty() || self.busy {
            return;
        }
        let mut input = self.input.clone();
        input["goal"] = goal.into();
        (self.busy, self.review, self.error) = (true, None, None);
        cx.notify();
        cx.call::<TemplateGenerate>(input, |this, answer, cx| {
            this.busy = false;
            match answer {
                Ok(review) => this.review = Some(review),
                Err(error) => this.error = Some(cx.problem(&error)),
            }
            cx.notify();
        });
    }
    fn design(&self) -> Option<Value> {
        let review = self.review.as_ref()?;
        let whole = !is_blocked(review, false) && !review.changes.is_empty();
        whole.then(|| json!(review.design))
    }
}
impl Render for Assistant {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let review = self.review.clone().map(|review| {
            let findings = draw_findings(&review, cx);
            let none = cx.text("approvals.author.empty");
            let design = (review.questions.is_empty())
                .then(|| draw_design(&review, &self.names, None, Some(none), window, cx));
            column()
                .relative()
                .gap(px(14.))
                .children(findings)
                .children(design)
                .named("proposal")
        });
        let goal = div()
            .relative()
            // Smaller than elsewhere, as on the page: the example stands on one line and would be cut.
            .child(ows_ui::parts::area(&self.goal, cx).text_size(px(13.)))
            .named("goal");
        column()
            .gap(px(14.))
            .child(field(cx.text("approvals.author.goal"), goal, cx))
            .child(quiet(cx.text("approvals.author.notice"), cx))
            .children(problem(&self.error, cx))
            .children(review)
    }
}
pub fn assist(designer: &Designer, window: &mut Window, cx: &mut Context<Designer>) {
    let (input, names) = (designer.input(), designer.names(cx));
    let hint = cx.text("approvals.author.prompt");
    let assistant = cx.new(|cx| {
        let goal = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(4, 10)
                .placeholder(hint)
        });
        goal.update(cx, |goal, cx| goal.focus(window, cx));
        let heard = cx.subscribe(&goal, |this: &mut Assistant, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                (this.review, this.error) = (None, None);
                cx.notify();
            }
        });
        Assistant {
            input,
            names,
            goal,
            review: None,
            busy: false,
            error: None,
            scroll: ScrollHandle::new(),
            _heard: heard,
        }
    });
    let view = cx.entity();
    window.open_dialog(cx, move |dialog, window, cx| {
        let this = assistant.read(cx);
        let shown = body(
            "assist",
            assistant.clone(),
            &this.scroll,
            this.busy,
            window,
            cx,
        );
        let act = match this.design() {
            Some(design) => {
                let view = view.clone();
                button("confirm")
                    .icon(glyph("check"))
                    .label(cx.text("approvals.author.apply"))
                    .on_click(move |_, window, cx| {
                        view.update(cx, |designer, cx| designer.take(&design, cx));
                        window.close_dialog(cx);
                    })
                    .primary()
                    .named("confirm")
            }
            None => {
                let empty = this.goal.read(cx).value().trim().is_empty();
                let asked = assistant.clone();
                button("generate")
                    .icon(glyph("auto_awesome"))
                    .label(cx.text("approvals.author.generate"))
                    .on_click(move |_, _, cx| asked.update(cx, |this, cx| this.ask(cx)))
                    .primary()
                    .waits(empty || this.busy, cx)
                    .named("generate")
            }
        };
        framed(dialog, cx.text("approvals.author.assistant"), WIDE)
            .child(shown)
            .footer(ends(act, cx))
    });
}

/// The empty design a stored draft is reviewed with: only what names it.
pub fn stored(id: &str, revision: i64) -> Value {
    let mut input = Map::new();
    input.insert("id".into(), id.into());
    input.insert("expectedRevision".into(), revision.into());
    input.into()
}
