//! Work that comes in by a form: the answers to it, what becomes of each, and the task one turns into. The page's parts
//! are `Intake` and `ProposedTask` in `ProjectIntake.tsx`.

mod proposal;

use std::collections::BTreeMap;

use gpui::{
    AnyElement, App, AppContext, Context, Div, Entity, IntoElement, Render, SharedString,
    Subscription, Window, div, prelude::*, px,
};
use gpui_component::Disableable;
use jiff::civil::Date;
use ows_api::{Value, projects::preferences_get::IntakeItem};
use ows_client::api::Answer;
use ows_ui::{
    Calls, Loaded, Named, Paints, Route, Sides, When, Words, Workspace,
    fields::hint,
    loading,
    parts::{column, failed, field, row},
    pick::choice_line,
};
use serde::Deserialize;
use serde_json::json;

use crate::{
    fold::{act, way, wrong},
    goal::{Goal, bound},
    groups::fresh,
    prefs::{Own, Prefs},
    sources::{Kind, PROJECT},
};
pub use proposal::{Idea, Proposal};

/// How many answers stand on one page.
const PAGE: usize = 5;
/// How much of an answer is shown, and how much of a name goes into another.
const QUOTE: usize = 500;
const PART: usize = 80;
/// What is published when somebody answered a form.
const ANSWERED: &str = "forms.response.submitted";
/// What can become of an answer.
const STATES: [&str; 4] = ["pending", "later", "clarify", "declined"];

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
struct Form {
    id: String,
    title: String,
    role: String,
}
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
struct Forms {
    forms: Vec<Form>,
}
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
struct Response {
    id: String,
    answers: serde_json::Map<String, Value>,
}
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
struct Page {
    responses: Vec<Response>,
    total: usize,
}
fn read<T: Default + for<'a> Deserialize<'a>>(answer: Value) -> T {
    serde_json::from_value(answer).unwrap_or_default()
}
pub fn first_of(text: &str, count: usize) -> String {
    text.chars().take(count).collect()
}
/// An answer in one line: what was written, or the name of the form where nothing was.
fn quote(response: &Response, form: &Form) -> String {
    let said = response.answers.values().filter_map(Value::as_str);
    let said = first_of(&said.collect::<Vec<_>>().join(" \u{b7} "), QUOTE);
    if said.is_empty() {
        form.title.clone()
    } else {
        said
    }
}
/// What was decided about an answer. What was put off waits again on its day.
fn state_of(own: Option<&Own>, form: &str, response: &str, today: Date) -> String {
    let all = own
        .and_then(|own| own.intake.as_ref())
        .into_iter()
        .flatten();
    let known = all
        .filter(|one| one.form == form && one.response == response)
        .find(|one| {
            let until = one
                .until
                .as_deref()
                .and_then(|day| day.parse::<Date>().ok());
            until.is_none_or(|until| until > today)
        });
    known.map_or_else(|| STATES[0].into(), |one| one.status.clone())
}
fn decide(own: &mut Own, form: &str, response: &str, state: &str, today: Date) {
    let all = own.intake.get_or_insert_default();
    all.retain(|one| one.form != form || one.response != response);
    if state != STATES[0] {
        let until = (state == "later").then(|| today.tomorrow().unwrap_or(today).to_string());
        all.push(IntakeItem {
            form: form.into(),
            response: response.into(),
            status: state.into(),
            until,
        });
    }
}
/// A flow that is kept as a draft of the person: what it does begins once somebody publishes it.
pub fn draft_flow(name: &str, title: &str, more: Value, schedule: Value, work: Value) -> Value {
    let mut document = json!({
        "dsl": "1.0.0", "namespace": "default", "name": format!("{name}-{}", fresh()),
        "version": "1.0.0", "title": title,
    });
    if !more.is_null() {
        document["metadata"] = more;
    }
    json!({ "definition": { "document": document, "schedule": schedule, "do": [work] } })
}
/// Where a flow is changed.
pub fn studio(id: &str) -> Route {
    Route::of(["flows", "f", id])
}

pub struct Intake {
    goal: Entity<Goal>,
    prefs: Entity<Prefs>,
    forms: Loaded<Vec<Form>>,
    form: String,
    offset: usize,
    page: Loaded<Page>,
    /// The task an answer may become, by the answer.
    ideas: BTreeMap<String, Entity<Proposal>>,
    /// Whether a flow can be made, and the one that was made here.
    may_flow: bool,
    flow: Option<String>,
    busy: bool,
    error: Option<SharedString>,
    _heard: [Subscription; 2],
}
impl Intake {
    pub fn new(goal: Entity<Goal>, _: &mut Window, cx: &mut Context<Self>) -> Self {
        let id = goal.read(cx).id.clone();
        let prefs = cx.new(|cx| Prefs::new(&id, cx));
        let heard = [
            cx.observe(&goal, |_, _, cx| cx.notify()),
            cx.observe(&prefs, |_, _, cx| cx.notify()),
        ];
        let mut intake = Self {
            goal,
            prefs,
            forms: Loaded::Waiting,
            form: String::new(),
            offset: 0,
            page: Loaded::Waiting,
            ideas: BTreeMap::new(),
            may_flow: false,
            flow: None,
            busy: false,
            error: None,
            _heard: heard,
        };
        intake.read_forms(cx);
        if Workspace::of(cx).has("automation") {
            cx.usable("automation.flow.create", |this, is_there, cx| {
                this.may_flow = is_there;
                cx.notify();
            });
        }
        intake
    }
    fn read_forms(&mut self, cx: &mut Context<Self>) {
        let ask = |api: ows_client::Api| api.call_value("forms.form.list", &json!({}));
        cx.work(ask, |this, answer: Answer<Value>, cx| {
            this.forms.take(answer.map(|answer| {
                let mut all = read::<Forms>(answer).forms;
                all.retain(|form| form.role != "respondent");
                all
            }));
            cx.notify();
        });
    }
    fn read_page(&mut self, cx: &mut Context<Self>) {
        self.page = Loaded::Waiting;
        self.ideas.clear();
        cx.notify();
        let (form, offset) = (self.form.clone(), self.offset);
        if form.is_empty() {
            return;
        }
        let input = json!({ "formId": form, "limit": PAGE, "offset": offset });
        let ask = move |api: ows_client::Api| api.call_value("forms.response.list", &input);
        cx.work(ask, move |this, answer: Answer<Value>, cx| {
            // Another form or page was chosen meanwhile.
            if this.form == form && this.offset == offset {
                this.page.take(answer.map(read::<Page>));
                cx.notify();
            }
        });
    }
    fn chosen(&self) -> Option<&Form> {
        let forms = self.forms.ready()?;
        forms.iter().find(|form| form.id == self.form)
    }
    /// Makes the flow that turns each new answer into a task, and shows it in the project.
    fn draft(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(record) = self.goal.read(cx).ready() else {
            return;
        };
        let Some((form, list)) = self.chosen().cloned().zip(record.schedule_id.clone()) else {
            return;
        };
        if self.busy {
            return;
        }
        let (of, to) = (first_of(&form.title, PART), first_of(&record.title, PART));
        // What was answered stays in the form: the flow may run as somebody else, who may not read it.
        let work = json!({ "intake": { "call": "todos.item.create:1@default", "with": {
            "list": list, "title": cx.text("projects.updates.forms").to_string(),
            "notes": "${ $workflow.input[0].data.responseId }", "busy": false,
        } } });
        let on = json!({ "one": { "with": { "type": ANSWERED, "data": { "formId": form.id } } } });
        let title = format!("{of} \u{b7} {to}");
        let flow = draft_flow("intake", &title, Value::Null, json!({ "on": on }), work);
        let (project, space) = (record.id.clone(), record.workspace_id.clone());
        (self.busy, self.error) = (true, None);
        cx.notify();
        let make = move |api: ows_client::Api| {
            let made = api
                .call_value("automation.flow.create", &flow)
                .map_err(|error| (None, error))?;
            let id = made["id"].as_str().unwrap_or_default().to_owned();
            let input = bound(&project, &space, Kind::Flow.resource(), &id);
            match api.call_value(&format!("{PROJECT}.bind"), &input) {
                Ok(_) => Ok(id),
                Err(error) => Err((Some(id), error)),
            }
        };
        cx.work_in(window, make, |this, answer, _, cx| {
            this.busy = false;
            match answer {
                Ok(id) => this.flow = Some(id),
                Err((id, error)) => {
                    this.flow = id;
                    this.error = Some(cx.problem(&error));
                }
            }
            this.goal.update(cx, |goal, cx| goal.saved(cx));
            cx.notify();
        });
    }
    fn draw_response(
        &mut self,
        response: &Response,
        form: &Form,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let today = cx.clock().now().date();
        let prefs = self.prefs.read(cx);
        let state = state_of(prefs.value(), &form.id, &response.id, today);
        let holds = prefs.value().is_none() || prefs.busy;
        let problem = prefs.error.clone().map(|words| wrong(words, cx));
        let said = quote(response, form);
        let choices = STATES.map(|one| {
            let name = cx.text(&format!("projects.pulse.{one}"));
            (one.to_owned(), name, false)
        });
        let title = cx.text("projects.pulse.triage");
        let kept = self.prefs.clone();
        let (of, id) = (form.id.clone(), response.id.clone());
        let decided = move |state: String, window: &mut Window, cx: &mut App| {
            let (form, response) = (of.clone(), id.clone());
            kept.update(cx, |prefs, cx| {
                let change = move |own: &mut Own| decide(own, &form, &response, &state, today);
                prefs.change(change, window, cx, |_, _, _| {});
            });
        };
        let name = format!("triage {said}");
        let back = decided.clone();
        let line = choice_line(name, title.clone(), &state, choices.into(), holds, decided);
        let body = if state == STATES[0] {
            let idea = self.ideas.entry(response.id.clone()).or_insert_with(|| {
                let idea = Idea {
                    title: said.clone(),
                    quote: said.clone(),
                    to: Some(Route::of(["forms", form.id.as_str(), "responses"])),
                    source: Some(json!({ "type": "forms.response", "id": response.id })),
                };
                let goal = self.goal.clone();
                cx.new(|cx| Proposal::new(goal, idea, window, cx))
            });
            idea.clone().into_any_element()
        } else {
            let again = act("triage-return", cx.text("projects.pulse.return"), cx)
                .disabled(holds)
                .on_click(move |_, window, cx| back(STATES[0].into(), window, cx))
                .named("triage-return");
            column()
                .gap(px(8.))
                .child(div().says(SharedString::from(said)))
                .child(row().child(again))
                .into_any_element()
        };
        column()
            .gap(px(12.))
            .py(px(10.))
            .border_t_1()
            .border_color(cx.paint().outline_variant)
            .child(field(title, div().max_w(px(280.)).child(line), cx))
            .children(problem)
            .child(body)
            .into_any_element()
    }
    fn draw_pages(&self, total: usize, cx: &mut Context<Self>) -> Div {
        let one = |name: &'static str, words: &str, is_off: bool, offset: usize| {
            act(name, cx.text(words), cx)
                .disabled(is_off)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.offset = offset;
                    this.read_page(cx);
                }))
                .named(name)
        };
        let (before, after) = (self.offset.saturating_sub(PAGE), self.offset + PAGE);
        row()
            .gap(px(8.))
            .child(one(
                "intake-back",
                "projects.graph.previous",
                self.offset == 0,
                before,
            ))
            .child(one(
                "intake-on",
                "projects.graph.next",
                after >= total,
                after,
            ))
    }
}
impl Render for Intake {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let title = cx.text("projects.updates.forms");
        let forms = self.forms.ready().cloned().unwrap_or_default();
        let none = (String::new(), title.clone(), false);
        let choices = forms.iter();
        let choices = choices.map(|form| (form.id.clone(), form.title.clone().into(), false));
        let this = cx.entity();
        let choose = move |form: String, _: &mut Window, cx: &mut App| {
            this.update(cx, |this, cx| {
                (this.form, this.offset) = (form, 0);
                (this.flow, this.error) = (None, None);
                this.read_page(cx);
            });
        };
        let line = choice_line(
            "intake-form",
            title,
            &self.form,
            std::iter::once(none).chain(choices).collect(),
            self.busy,
            choose,
        );
        let waits = matches!(self.forms, Loaded::Waiting)
            || (!self.form.is_empty() && matches!(self.page, Loaded::Waiting));
        let bar =
            (waits || self.busy).then(|| div().relative().h(px(4.)).child(loading::Bar::default()));
        let no_forms = match &self.forms {
            Loaded::Failed(error) => Some(failed(
                error,
                cx.listener(|this, _, _, cx| {
                    this.forms = Loaded::Waiting;
                    this.read_forms(cx);
                    cx.notify();
                }),
                cx,
            )),
            _ => None,
        };
        let make = (self.forms.ready().is_some() && forms.is_empty()).then(|| {
            let words = cx.text("projects.plan.create");
            row().child(way("make-form", words, Route::of(["forms"]), cx))
        });
        let form = self.chosen().cloned();
        let flow = match &self.flow {
            Some(id) => {
                let words = cx.text("projects.panel.studio");
                Some(row().child(way("intake-studio", words, studio(id), cx)))
            }
            None => (self.may_flow && form.is_some()).then(|| {
                let button = act("intake-flow", cx.text("projects.updates.flow"), cx)
                    .disabled(self.busy)
                    .on_click(cx.listener(|this, _, window, cx| this.draft(window, cx)));
                row().child(button.named("intake-flow"))
            }),
        };
        let page = form.as_ref().and(self.page.ready()).cloned();
        let no_page = match &self.page {
            Loaded::Failed(error) => Some(failed(
                error,
                cx.listener(|this, _, _, cx| this.read_page(cx)),
                cx,
            )),
            _ => None,
        };
        let mut answers = vec![];
        for response in page.iter().flat_map(|page| &page.responses) {
            if let Some(form) = &form {
                answers.push(self.draw_response(response, form, window, cx));
            }
        }
        let is_empty = page.as_ref().is_some_and(|page| page.total == 0);
        let nothing = is_empty.then(|| hint(cx.text("projects.pulse.empty"), cx));
        let total = page.map_or(0, |page| page.total);
        let pages = (total > PAGE).then(|| self.draw_pages(total, cx));
        column()
            .relative()
            .gap(px(12.))
            .child(div().max_w(px(360.)).child(line))
            .children(bar)
            .children(no_forms)
            .children(make)
            .children(self.error.clone().map(|words| wrong(words, cx)))
            .children(flow)
            .children(no_page)
            .children(answers)
            .children(nothing)
            .children(pages)
            .named("intake")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;

    #[test]
    fn an_answer_that_was_put_off_waits_again_on_its_day() {
        let (today, mut own) = (date(2027, 1, 4), Own::default());
        assert_eq!(state_of(Some(&own), "f", "a", today), "pending");
        decide(&mut own, "f", "a", "later", today);
        decide(&mut own, "f", "b", "declined", today);
        assert_eq!(state_of(Some(&own), "f", "a", today), "later");
        assert_eq!(state_of(Some(&own), "f", "a", date(2027, 1, 5)), "pending");
        assert_eq!(state_of(Some(&own), "f", "b", date(2027, 1, 5)), "declined");
        decide(&mut own, "f", "b", "pending", today);
        assert_eq!(own.intake.map(|all| all.len()), Some(1));
    }

    #[test]
    fn an_answer_is_quoted_by_what_was_written() {
        let form = Form {
            title: "Requests".into(),
            ..Form::default()
        };
        let mut one = Response::default();
        assert_eq!(quote(&one, &form), "Requests");
        one.answers = read(json!({ "a": "New sign", "b": 3, "c": "By Friday" }));
        assert_eq!(quote(&one, &form), "New sign \u{b7} By Friday");
    }
}
