//! Questions that come from elsewhere: from another form, and from the fields of the form's smart table.

use super::{
    Builder,
    body::mark,
    edit::{self, Card, number},
    media::busy_line,
};
use crate::{
    model::{self, Question, Sort},
    soft::{choice, pill, problem, soft},
    table::{Fields, question_type},
};
use gpui::{
    App, AppContext, Context, Div, IntoElement, Render, SharedString, Window, div, prelude::*, px,
};
use gpui_component::{WindowExt, button::ButtonVariants};
use ows_api::forms::{FormList, form_fields::Field};
use ows_ui::{
    Calls, Loaded, MEDIUM, Named, Paints, Sides, Words,
    checkbox::Checkbox,
    parts::{Waits, button, column, framed, quiet, row},
};
use serde_json::{Value, json};

/// A question of another form, or one the agent proposes: what it asks for, and how.
pub(crate) fn preview(question: &Question, cx: &App) -> Div {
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
                .child(div().min_w_0().says(option.label.clone()))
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
                .says(question.title.clone()),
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
        let body = body.child(choice("source-form", &self.source, choices, cx, set));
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
impl Builder {
    pub(super) fn ask_import(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let own = self.held.read(cx).form.id.clone();
        let import = cx.new(|cx| Import::new(own, cx));
        let (view, title) = (cx.entity(), cx.text("forms.builder.import"));
        window.open_dialog(cx, move |dialog, _, cx| {
            let of = import.read(cx);
            let count = of.chosen.len();
            let (fields, takes, import_of) = (view.clone(), view.clone(), import.clone());
            let table = soft(button("import-fields"), cx)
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
                    .rounded_full()
                    .px(px(16.))
                    .label(cx.text_with("forms.builder.insertQuestions", words))
                    .waits(count == 0, cx)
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
            let dialog = framed(dialog, title.clone(), 520.)
                .child(column().gap(px(12.)).child(table).child(import.clone()));
            match insert {
                None => dialog,
                Some(insert) => dialog.footer(
                    row()
                        .w_full()
                        .justify_to_end()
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
        let table = (form.base_file_id.clone(), Some(form.table_id.clone()));
        let have = self.draft.questions.iter();
        let have = have.filter_map(|one| one.base_field_id.clone()).collect();
        let currency = self.currency.clone();
        let fields = cx.new(|cx| Fields::new(table, have, None, window, cx));
        let (view, title) = (cx.entity(), cx.text("forms.fields.add"));
        window.open_dialog(cx, move |dialog, _, cx| {
            let of = fields.read(cx);
            let count = of.count();
            let (takes, fields_of, currency) = (view.clone(), fields.clone(), currency.clone());
            let cancel = button("cancel")
                .ghost()
                .label(cx.text("forms.fields.cancel"))
                .on_click(|_, window, cx| window.close_dialog(cx));
            let words = &[("count", count.to_string().into())];
            let insert = pill(button("confirm").primary())
                .label(cx.text_with("forms.builder.insertQuestions", words))
                .waits(count == 0, cx)
                .on_click(move |_, window, cx| {
                    let taken = fields_of.read(cx).taken();
                    let made = taken.iter().filter_map(|one| question_of(one, &currency));
                    let made: Vec<_> = made.collect();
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
                        .justify_to_end()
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
