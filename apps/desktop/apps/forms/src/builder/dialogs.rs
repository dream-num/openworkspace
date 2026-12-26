//! Questions that come from elsewhere: from another form, and from the fields of the form's smart table.

use super::{
    Builder,
    body::mark,
    edit::{self, Card, number},
    media::busy_line,
};
use crate::{
    model::{self, Question, Sort},
    table::question_type,
};
use gpui::{
    AnyElement, App, AppContext, Context, Div, Entity, IntoElement, Render, SharedString,
    Subscription, Window, div, prelude::*, px, relative,
};
use gpui_component::{
    Disableable, WindowExt,
    button::ButtonVariants,
    checkbox::Checkbox,
    input::{InputEvent, InputState},
};
use ows_api::forms::{FormFields, FormFieldsInput, FormFieldsOutput, FormList, form_fields::Field};
use ows_ui::{
    Calls, Loaded, MEDIUM, Named, Paints, Words,
    cut::cut,
    fields::problem,
    parts::{button, column, framed, input, quiet, row, symbol},
    pick,
};
use serde_json::{Value, json};

/// A question of another form, or one the agent proposes: what it asks for, and how.
pub(super) fn preview(question: &Question, cx: &App) -> Div {
    let (word, _) = edit::look(&question.sort);
    let kind = match question.sort {
        Sort::Other(_) => String::new(),
        _ => cx.text(&format!("forms.qtype.{word}")).to_string(),
    };
    let quiz = question.quiz.as_ref();
    let points = quiz.map(|quiz| {
        let points = &[("points", number(quiz.points).into())];
        cx.text_with("forms.quiz.pointsBadge", points).to_string()
    });
    let required = question
        .required
        .then(|| cx.text("forms.builder.requiredToggle").to_string());
    let about: Vec<_> = [Some(kind), required, points]
        .into_iter()
        .flatten()
        .collect();
    let options = question
        .options
        .iter()
        .flatten()
        .enumerate()
        .map(|(at, option)| {
            row()
                .gap(px(8.))
                .child(mark(&question.sort, at + 1, cx))
                .child(div().min_w_0().child(option.label.clone()))
        });
    let labels = |cells: &Option<Vec<model::Cell>>| {
        let cells = cells.iter().flatten().map(|cell| cell.label.as_str());
        cells.collect::<Vec<_>>().join(" · ")
    };
    let mut more = vec![];
    if question.grid_rows.is_some() {
        more.push(format!(
            "{} / {}",
            labels(&question.grid_rows),
            labels(&question.grid_columns)
        ));
    }
    if let Some(most) = question.rating_max {
        more.push(format!("{} {most}", cx.text("forms.builder.ratingMax")));
    }
    if let Some(most) = question.scale_max {
        more.push(format!("{} – {most}", question.scale_min.unwrap_or(1)));
    }
    if quiz.is_some_and(|quiz| quiz.manual_grading == Some(true)) {
        more.push(cx.text("forms.quiz.manualGrading").to_string());
    }
    let answers = quiz
        .and_then(|quiz| quiz.correct_answers.as_ref())
        .and_then(|key| match key {
            Value::Array(all) => {
                let word =
                    |one: &Value| one.as_str().map_or_else(|| one.to_string(), str::to_owned);
                Some(all.iter().map(word).collect::<Vec<_>>().join(" · "))
            }
            Value::Number(one) => Some(one.to_string()),
            _ => None,
        });
    if let Some(answers) = answers {
        more.push(format!(
            "{} · {answers}",
            cx.text("forms.builder.answerKeyToggle")
        ));
    }
    let text = question.description.clone().filter(|text| !text.is_empty());
    column()
        .gap(px(4.))
        .child(
            div()
                .text_size(px(16.))
                .font_weight(MEDIUM)
                .child(question.title.clone()),
        )
        .children(text.map(|text| quiet(text, cx)))
        .child(quiet(about.join(" · "), cx))
        .children(options)
        .children(more.into_iter().map(|line| quiet(line, cx)))
}

/// Questions of another form.
struct Import {
    own: String,
    forms: Loaded<Vec<(String, SharedString)>>,
    source: Option<String>,
    read: Option<Loaded<Vec<Question>>>,
    chosen: Vec<String>,
    turn: usize,
}
impl Import {
    fn new(own: String, cx: &mut Context<Self>) -> Self {
        cx.call::<FormList>(Default::default(), |this, answer, cx| {
            this.forms.take(answer.map(|answer| {
                let forms = answer.forms.into_iter();
                let forms = forms.filter(|form| form.id != this.own && form.role != "respondent");
                forms.map(|form| (form.id, form.title.into())).collect()
            }));
            cx.notify();
        });
        Self {
            own,
            forms: Loaded::Waiting,
            source: None,
            read: None,
            chosen: vec![],
            turn: 0,
        }
    }
    fn choose(&mut self, form: String, cx: &mut Context<Self>) {
        self.source = Some(form.clone());
        self.read = Some(Loaded::Waiting);
        self.chosen.clear();
        self.turn += 1;
        let turn = self.turn;
        cx.call::<model::Get>(json!({ "id": form }), move |this, answer, cx| {
            if this.turn == turn {
                let mut read = Loaded::Waiting;
                read.take(
                    answer.map(|read| read.form.map(|form| form.questions).unwrap_or_default()),
                );
                this.read = Some(read);
                cx.notify();
            }
        });
        cx.notify();
    }
    fn questions(&self) -> &[Question] {
        let read = self.read.as_ref().and_then(Loaded::ready);
        read.map(Vec::as_slice).unwrap_or_default()
    }
    fn turn(&mut self, id: &str) {
        match self.chosen.iter().position(|one| one == id) {
            Some(at) => drop(self.chosen.remove(at)),
            None => self.chosen.push(id.to_owned()),
        }
    }
}
impl Render for Import {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let body = column().gap(px(12.));
        let forms = match &self.forms {
            Loaded::Waiting => return body.child(busy_line(cx)),
            Loaded::Failed(error) => return body.child(problem(cx.problem(error), cx)),
            Loaded::Ready(forms) if forms.is_empty() => {
                return body.child(quiet(cx.text("forms.builder.noForms"), cx));
            }
            Loaded::Ready(forms) => forms,
        };
        let mut choices: Vec<(Option<String>, SharedString)> = vec![];
        if self.source.is_none() {
            choices.push((None, cx.text("forms.builder.sourceForm")));
        }
        choices.extend(
            forms
                .iter()
                .map(|(id, title)| (Some(id.clone()), title.clone())),
        );
        let view = cx.entity();
        let set = move |form: Option<String>, _: &mut Window, cx: &mut App| {
            if let Some(form) = form {
                view.update(cx, |this, cx| this.choose(form, cx));
            }
        };
        let body = body.child(pick::choice_field(
            "source-form",
            &self.source,
            choices,
            set,
        ));
        let questions = match &self.read {
            None => return body,
            Some(Loaded::Waiting) => return body.child(busy_line(cx)),
            Some(Loaded::Failed(error)) => return body.child(problem(cx.problem(error), cx)),
            Some(Loaded::Ready(none)) if none.is_empty() => {
                return body.child(problem(cx.text("forms.builder.noQuestions"), cx));
            }
            Some(Loaded::Ready(questions)) => questions,
        };
        let paint = cx.paint();
        let lines = questions.iter().enumerate().map(|(at, question)| {
            let (ticked, pressed) = (question.id.clone(), question.id.clone());
            let tick = Checkbox::new(SharedString::from(format!("take {at}")))
                .checked(self.chosen.contains(&question.id))
                .accessibility_label(question.title.clone())
                .on_click(cx.listener(move |this, _: &bool, _, cx| {
                    this.turn(&ticked);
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
                        .named(format!("import {}", at + 1)),
                )
                .child(
                    div()
                        .id(SharedString::from(format!("what {at}")))
                        .flex_1()
                        .min_w_0()
                        .child(preview(question, cx))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.turn(&pressed);
                            cx.notify();
                        })),
                )
        });
        let lines: Vec<_> = lines.collect();
        body.child(
            div()
                .id("questions")
                .max_h(window.viewport_size().height * 0.5)
                .overflow_y_scroll()
                .children(lines),
        )
    }
}

/// Fields of the form's own table that become questions.
struct Fields {
    base: String,
    table: String,
    currency: String,
    have: Vec<String>,
    read: Loaded<FormFieldsOutput>,
    chosen: Vec<String>,
    search: Entity<InputState>,
    _typed: Subscription,
}
/// The question for a field, with the name and the choices of its column.
fn question_of(field: &Field, currency: &str) -> Option<Question> {
    let options = field.options.iter().flatten();
    let options: Vec<_> = options.map(|label| edit::choice(label.clone())).collect();
    let sort = Sort::from(question_type(field)?);
    Some(Question {
        id: edit::new_id("q"),
        currency_code: (sort == Sort::Currency).then(|| currency.to_owned()),
        sort,
        base_field_id: Some(field.id.clone()?),
        linked_field: Some(true),
        title: field.name.clone().unwrap_or_default(),
        options: (!options.is_empty()).then_some(options),
        ..Question::default()
    })
}
impl Fields {
    fn new(
        (base, table): (String, String),
        have: Vec<String>,
        currency: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let hint = cx.text("forms.fields.search");
        let search = cx.new(|cx| InputState::new(window, cx).placeholder(hint));
        let typed = cx.subscribe(&search, |_, _, event, cx| {
            if let InputEvent::Change = event {
                cx.notify();
            }
        });
        let mut this = Self {
            base,
            table,
            currency,
            have,
            read: Loaded::Waiting,
            chosen: vec![],
            search,
            _typed: typed,
        };
        this.look(cx);
        this
    }
    fn look(&mut self, cx: &mut Context<Self>) {
        self.read = Loaded::Waiting;
        let input = FormFieldsInput {
            base_file_id: self.base.clone(),
            table_id: Some(self.table.clone()),
        };
        cx.call::<FormFields>(input, |this, answer, cx| {
            this.read.take(answer);
            let fields = this.read.ready().map(|read| read.fields.as_slice());
            let usable = |id: &String| {
                let mut fields = fields.unwrap_or_default().iter();
                fields.any(|one| one.id.as_ref() == Some(id) && question_type(one).is_some())
            };
            this.chosen.retain(usable);
            cx.notify();
        });
        cx.notify();
    }
    /// Why a field cannot be chosen.
    fn refusal(&self, field: &Field) -> Option<&'static str> {
        if field.id.as_ref().is_some_and(|id| self.have.contains(id)) {
            return Some("forms.fields.added");
        }
        if question_type(field).is_some() {
            return None;
        }
        Some(match field.r#type.as_deref() {
            Some("singleSelect" | "multiSelect") => "forms.fields.noChoices",
            _ => "forms.fields.unsupported",
        })
    }
    fn made(&self) -> Vec<Question> {
        let fields = self.read.ready().map(|read| read.fields.as_slice());
        let fields = fields.unwrap_or_default().iter();
        let chosen = fields.filter(|field| {
            let id = field.id.as_ref();
            id.is_some_and(|id| self.chosen.contains(id)) && self.refusal(field).is_none()
        });
        chosen
            .filter_map(|field| question_of(field, &self.currency))
            .collect()
    }
}
impl Render for Fields {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let body = column().gap(px(12.));
        let paint = cx.paint();
        let read = match &self.read {
            Loaded::Waiting => return body.child(busy_line(cx)),
            Loaded::Failed(error) => {
                let words = cx.text(match error.code() {
                    "forbidden" => "forms.fields.noAccess",
                    _ => "forms.fields.loadFailure",
                });
                let again = button("reload")
                    .label(cx.text("forms.fields.reload"))
                    .on_click(cx.listener(|this, _, _, cx| this.look(cx)));
                return body.child(problem(words, cx)).child(row().child(again));
            }
            Loaded::Ready(read) => read,
        };
        let source = row()
            .gap(px(8.))
            .child(symbol("table").size(px(18.)).flex_none())
            .child(div().flex_1().min_w_0().child(cut(read.name.clone())))
            .child(
                div()
                    .min_w_0()
                    .max_w(relative(0.52))
                    .font_weight(MEDIUM)
                    .child(cut(read.table_name.clone())),
            );
        let label = cx.text("forms.fields.search");
        let search = input(&self.search, cx)
            .aria_label(label)
            .prefix(symbol("search").size(px(18.)));
        let search = div().relative().child(search).named("search-fields");
        let words = self.search.read(cx).value().trim().to_lowercase();
        let shown = read.fields.iter().filter(|field| {
            let name = field.name.as_deref().unwrap_or_default();
            name.to_lowercase().contains(&words)
        });
        let shown: Vec<_> = shown.collect();
        let open = shown.iter().filter(|field| self.refusal(field).is_none());
        let open: Vec<_> = open.filter_map(|field| field.id.clone()).collect();
        let all = !open.is_empty() && open.iter().all(|id| self.chosen.contains(id));
        let every = Checkbox::new("every")
            .label(cx.text("forms.fields.selectAll"))
            .checked(all)
            .disabled(open.is_empty())
            .on_click(cx.listener(move |this, _: &bool, _, cx| {
                this.chosen.retain(|id| !open.contains(id));
                if !all {
                    this.chosen.extend(open.iter().cloned());
                }
                cx.notify();
            }));
        let count = &[("count", self.chosen.len().to_string().into())];
        let every = row()
            .justify_between()
            .child(div().relative().child(every).named("every"))
            .child(quiet(cx.text_with("forms.fields.count", count), cx));
        let high = read.fields.len().clamp(1, 7) as f32 * 48. + 2.;
        let none = shown.is_empty().then(|| {
            quiet(cx.text("forms.fields.empty"), cx)
                .p(px(14.))
                .text_center()
        });
        let lines = shown.into_iter().enumerate().map(|(at, field)| {
            let id = field.id.clone().unwrap_or_default();
            let name = field.name.clone().unwrap_or_default();
            let refusal = self.refusal(field);
            let on = self.have.contains(&id) || self.chosen.contains(&id);
            let about = match refusal {
                Some(refusal) => cx.text(refusal),
                None => {
                    let sort = Sort::from(question_type(field).unwrap_or_default());
                    cx.text(&format!("forms.qtype.{}", edit::look(&sort).0))
                }
            };
            let tick = Checkbox::new(SharedString::from(id.clone()))
                .label(name.clone())
                .checked(on)
                .disabled(refusal.is_some())
                .on_click(cx.listener(move |this, on: &bool, _, cx| {
                    this.chosen.retain(|one| *one != id);
                    if *on {
                        this.chosen.push(id.clone());
                    }
                    cx.notify();
                }));
            row()
                .min_h(px(48.))
                .px(px(10.))
                .gap(px(10.))
                .justify_between()
                .when(at > 0, |line| {
                    line.border_t_1().border_color(paint.divider_soft)
                })
                .when(on && refusal.is_none(), |line| {
                    line.bg(paint.primary_container.opacity(0.4))
                })
                .child(
                    div()
                        .relative()
                        .min_w_0()
                        .child(tick)
                        .named(format!("field {name}")),
                )
                .child(quiet(about, cx).text_right())
        });
        let lines: Vec<AnyElement> = lines.map(IntoElement::into_any_element).collect();
        body.child(source)
            .child(search)
            .child(every)
            .child(
                div()
                    .id("fields")
                    .h(px(high))
                    .overflow_y_scroll()
                    .border_1()
                    .border_color(paint.outline_variant)
                    .rounded(px(8.))
                    .children(none)
                    .children(lines),
            )
            .child(quiet(cx.text("forms.fields.hint"), cx))
    }
}

impl Builder {
    pub(super) fn ask_import(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let own = self.held.read(cx).form.id.clone();
        let import = cx.new(|cx| Import::new(own, cx));
        let (view, title) = (cx.entity(), cx.text("forms.builder.import"));
        window.open_dialog(cx, move |dialog, _, cx| {
            let of = import.read(cx);
            let count = of.chosen.len();
            let (fields, takes, import_of) = (view.clone(), view.clone(), import.clone());
            let table = button("import-fields")
                .w_full()
                .label(cx.text("forms.fields.add"))
                .on_click(move |_, window, cx| {
                    window.close_dialog(cx);
                    fields.update(cx, |this, cx| {
                        this.ask_fields(this.active_section(), window, cx);
                    });
                });
            let insert = (!of.questions().is_empty()).then(|| {
                let words = &[("count", count.to_string().into())];
                button("confirm")
                    .primary()
                    .label(cx.text_with("forms.builder.insertQuestions", words))
                    .disabled(count == 0)
                    .on_click(move |_, window, cx| {
                        let of = import_of.read(cx);
                        let all = of.questions().iter();
                        let chosen = all.filter(|one| of.chosen.contains(&one.id)).cloned();
                        let chosen: Vec<_> = chosen.collect();
                        window.close_dialog(cx);
                        let view = takes.clone();
                        // The dialog gives the focus back as it closes, and the first question takes it after that.
                        window.defer(cx, move |window, cx| {
                            view.update(cx, |this, cx| {
                                let is_quiz = this.held.read(cx).form.quiz_config.enabled;
                                let cards = edit::copies(chosen, is_quiz);
                                this.insert(this.active_section(), cards, window, cx);
                            });
                        });
                    })
            });
            let table = div()
                .relative()
                .child(row().child(table))
                .named("import-fields");
            let dialog = framed(dialog, title.clone(), 560.)
                .child(column().gap(px(12.)).child(table).child(import.clone()));
            match insert {
                None => dialog,
                Some(insert) => dialog.footer(
                    row()
                        .w_full()
                        .justify_end()
                        .child(div().relative().child(insert).named("confirm")),
                ),
            }
        });
    }
    pub(super) fn ask_fields(
        &mut self,
        section: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let form = &self.held.read(cx).form;
        let table = (form.base_file_id.clone(), form.table_id.clone());
        let have = self.draft.questions.iter();
        let have = have.filter_map(|one| one.base_field_id.clone()).collect();
        let currency = self.currency.clone();
        let fields = cx.new(|cx| Fields::new(table, have, currency, window, cx));
        let (view, title) = (cx.entity(), cx.text("forms.fields.add"));
        window.open_dialog(cx, move |dialog, _, cx| {
            let of = fields.read(cx);
            let count = of.chosen.len();
            let ready = of.read.ready().is_some() && count > 0;
            let (takes, fields_of) = (view.clone(), fields.clone());
            let cancel = button("cancel")
                .label(cx.text("forms.fields.cancel"))
                .on_click(|_, window, cx| window.close_dialog(cx));
            let words = &[("count", count.to_string().into())];
            let insert = button("confirm")
                .primary()
                .label(cx.text_with("forms.builder.insertQuestions", words))
                .disabled(!ready)
                .on_click(move |_, window, cx| {
                    let made = fields_of.read(cx).made();
                    window.close_dialog(cx);
                    let view = takes.clone();
                    window.defer(cx, move |window, cx| {
                        view.update(cx, |this, cx| {
                            let cards =
                                made.into_iter().map(Box::new).map(Card::Question).collect();
                            this.insert(section, cards, window, cx);
                        });
                    });
                });
            framed(dialog, title.clone(), 520.)
                .child(fields.clone())
                .footer(
                    row()
                        .w_full()
                        .gap(px(8.))
                        .justify_end()
                        .child(div().relative().child(cancel).named("cancel"))
                        .child(div().relative().child(insert).named("confirm")),
                )
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_field_becomes_a_question_of_its_column() {
        let field = |kind: &str, options: &[&str]| Field {
            id: Some("f".into()),
            name: Some("Size".into()),
            r#type: Some(kind.into()),
            primary: None,
            options: Some(options.iter().map(|one| one.to_string()).collect()),
        };
        let choice = question_of(&field("singleSelect", &["S", "M"]), "EUR").unwrap();
        assert_eq!(
            (&choice.sort, choice.title.as_str()),
            (&Sort::MultipleChoice, "Size")
        );
        assert_eq!(choice.options.as_ref().map(Vec::len), Some(2));
        assert_eq!(choice.linked_field, Some(true));
        assert_eq!(choice.base_field_id.as_deref(), Some("f"));
        assert_eq!(choice.currency_code, None);
        let amount = question_of(&field("currency", &[]), "EUR").unwrap();
        assert_eq!(amount.currency_code.as_deref(), Some("EUR"));
        assert_eq!(amount.options, None);
        assert!(question_of(&field("formula", &[]), "EUR").is_none());
        assert!(question_of(&field("multiSelect", &[]), "EUR").is_none());
    }
}
