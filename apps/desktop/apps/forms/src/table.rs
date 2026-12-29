//! The fields of a smart table as questions: of a form that is made for them, or more of one that is there. The answers
//! go to its columns. `TableFieldsDialog.tsx` of the page.

use crate::{
    Forms,
    builder::{busy_line, look},
    model::Sort,
    soft::{choice, field, pill, problem, soft},
};
use gpui::{
    AnyElement, App, AppContext, Context, Entity, IntoElement, Render, SharedString, Subscription,
    Window, div, prelude::*, px, relative,
};
use gpui_component::{
    Disableable, WindowExt,
    button::ButtonVariants,
    input::{InputEvent, InputState},
};
use ows_api::forms::{
    FormCreate, FormCreateInput, FormFields, FormFieldsInput, FormFieldsOutput,
    form_create::Question, form_fields::Field,
};
use ows_ui::{
    Calls, Loaded, MEDIUM, Named, Paints, Route, Sides, Words,
    checkbox::Checkbox,
    cut::cut,
    drive::Shelf,
    parts::{Ask, Waits, button, column, framed, input, quiet, row, small_button, symbol},
};
use serde_json::json;

/// The longest title a form takes.
const TITLE: usize = 160;

/// The question that writes into a field of this type, or `None` for one no question fits.
pub(crate) fn question_type(field: &Field) -> Option<&'static str> {
    let choices = field.options.as_ref().is_some_and(|all| !all.is_empty());
    Some(match field.r#type.as_deref()? {
        "text" => "short_answer",
        "singleSelect" if choices => "multiple_choice",
        "multiSelect" if choices => "checkboxes",
        "number" => "number",
        "date" => "date",
        "currency" => "currency",
        "rating" => "rating",
        "email" => "email",
        "phone" => "phone",
        _ => return None,
    })
}
/// Why no question fits a field.
fn refusal(field: &Field) -> Option<&'static str> {
    if question_type(field).is_some() {
        return None;
    }
    Some(match field.r#type.as_deref() {
        Some("singleSelect" | "multiSelect") => "forms.fields.noChoices",
        _ => "forms.fields.unsupported",
    })
}

/// `Sign-ups (Responses)` is the table of the form `Sign-ups`.
fn title_from(table: &str) -> String {
    let name = table.trim();
    let end = "(responses)";
    let at = name.len().saturating_sub(end.len());
    let name = match name.get(at..) {
        Some(last) if last.eq_ignore_ascii_case(end) => name[..at].trim(),
        _ => name,
    };
    name.chars().take(TITLE).collect()
}

/// The questions for the chosen fields, in the order of the table.
fn questions(fields: &[Field], chosen: &[String]) -> Vec<Question> {
    let mut questions = vec![];
    for field in fields {
        let (Some(id), Some(kind)) = (&field.id, question_type(field)) else {
            continue;
        };
        if !chosen.contains(id) {
            continue;
        }
        let at = questions.len();
        let options = field.options.iter().flatten().enumerate();
        let options: Vec<_> = options
            .map(|(option, label)| json!({ "id": format!("field-{at}-{option}"), "label": label }))
            .collect();
        questions.push(Question {
            id: format!("field-{at}"),
            order: at as i64,
            section_id: "sec-1".into(),
            base_field_id: Some(id.clone()),
            linked_field: Some(true),
            title: field.name.clone().unwrap_or_default(),
            r#type: kind.into(),
            options: (!options.is_empty()).then_some(options),
            ..Default::default()
        });
    }
    questions
}

/// A list of the fields of a table, out of which a person takes some.
pub(crate) struct Fields {
    base: String,
    /// The table of the file that is looked at: its first one where none is named.
    table: Option<String>,
    /// The fields that are asked for already.
    have: Vec<String>,
    read: Loaded<FormFieldsOutput>,
    chosen: Vec<String>,
    search: Entity<InputState>,
    /// What the form is called that is made. None where the questions go into one that is there.
    title: Option<Entity<InputState>>,
    /// The form is being made.
    busy: bool,
    problem: Option<SharedString>,
    turn: usize,
    _typed: Subscription,
}

impl Forms {
    /// Asks for the smart table first where none is named, and then for its fields.
    pub(crate) fn ask_for_table(
        &mut self,
        base: Option<String>,
        table: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(base) = base {
            return ask_for_fields(base, table, window, cx);
        }
        let shelf = cx.new(|cx| Shelf::new(false, &["base"], vec![], window, cx));
        let (shown, asked) = (shelf.clone(), shelf.clone());
        Ask::new(cx.text("forms.fields.chooseFile"), cx.text("ui.choose"))
            .width(560.)
            .ready(move |cx| !asked.read(cx).chosen().is_empty())
            .open(
                move |_, _| shown.clone().into_any_element(),
                move |window, cx| {
                    let chosen = shelf.read(cx).chosen().first().map(|file| file.id.clone());
                    if let Some(id) = chosen {
                        // The dialog that asked gives the focus back as it closes.
                        window.defer(cx, move |window, cx| ask_for_fields(id, None, window, cx));
                    }
                    true
                },
                window,
                cx,
            );
    }
}
/// Makes a form of the fields that are chosen.
fn ask_for_fields(base: String, table: Option<String>, window: &mut Window, cx: &mut App) {
    let fields = cx.new(|cx| {
        let title = cx.new(|cx| InputState::new(window, cx));
        Fields::new((base, table), vec![], Some(title), window, cx)
    });
    let title = cx.text("forms.fields.create");
    window.open_dialog(cx, move |dialog, _, cx| {
        let of = fields.read(cx);
        let ready = of.form(cx).is_some();
        let words = cx.text(match of.busy {
            true => "forms.home.creating",
            false => "forms.create",
        });
        let make = fields.clone();
        let cancel = button("cancel")
            .ghost()
            .label(cx.text("forms.fields.cancel"))
            .disabled(of.busy)
            .on_click(|_, window, cx| window.close_dialog(cx));
        let make = pill(button("confirm").primary())
            .label(words)
            .waits(!ready || of.busy, cx)
            .on_click(move |_, window, cx| {
                make.update(cx, |this, cx| this.make(window, cx));
            });
        framed(dialog, title.clone(), 520.)
            .child(
                div()
                    .relative()
                    .child(fields.clone())
                    .named("from-table-dialog"),
            )
            .footer(
                row()
                    .w_full()
                    .gap(px(8.))
                    .justify_to_end()
                    .child(div().relative().child(cancel).named("cancel"))
                    .child(div().relative().child(make).named("confirm")),
            )
    });
}

impl Fields {
    pub(crate) fn new(
        (base, table): (String, Option<String>),
        have: Vec<String>,
        title: Option<Entity<InputState>>,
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
            have,
            read: Loaded::Waiting,
            chosen: vec![],
            search,
            title,
            busy: false,
            problem: None,
            turn: 0,
            _typed: typed,
        };
        this.look(window, cx);
        this
    }
    fn look(&mut self, window: &Window, cx: &mut Context<Self>) {
        (self.read, self.problem) = (Loaded::Waiting, None);
        self.turn += 1;
        let turn = self.turn;
        let input = FormFieldsInput {
            base_file_id: self.base.clone(),
            table_id: self.table.clone(),
        };
        cx.call_in::<FormFields>(window, input, move |this, answer, window, cx| {
            if this.turn != turn {
                return;
            }
            if let (Ok(answer), Some(title)) = (&answer, &this.title)
                && title.read(cx).value().is_empty()
            {
                let name = match title_from(&answer.name) {
                    none if none.is_empty() => cx.text("forms.untitled").to_string(),
                    name => name,
                };
                title.update(cx, |title, cx| title.set_value(name, window, cx));
            }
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
    /// How many are chosen, where they can be taken.
    pub(crate) fn count(&self) -> usize {
        self.read.ready().map_or(0, |_| self.chosen.len())
    }
    /// The chosen ones in the order of the table.
    pub(crate) fn taken(&self) -> Vec<Field> {
        let fields = self.read.ready().map(|read| read.fields.as_slice());
        let fields = fields.unwrap_or_default().iter();
        let chosen = fields.filter(|field| {
            let id = field.id.as_ref();
            id.is_some_and(|id| self.chosen.contains(id)) && self.refusal(field).is_none()
        });
        chosen.cloned().collect()
    }
    /// The form that would be made, once a table, a field and a title are there.
    fn form(&self, cx: &App) -> Option<FormCreateInput> {
        let read = self.read.ready()?;
        let title = self.title.as_ref()?.read(cx).value().trim().to_owned();
        let questions = questions(&read.fields, &self.chosen);
        (!title.is_empty() && !questions.is_empty()).then(|| FormCreateInput {
            title: title.chars().take(TITLE).collect(),
            base_file_id: Some(self.base.clone()),
            table_id: Some(read.table_id.clone()),
            questions: Some(questions),
            ..Default::default()
        })
    }
    fn make(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(input) = self.form(cx).filter(|_| !self.busy) else {
            return;
        };
        (self.busy, self.problem) = (true, None);
        cx.call_in::<FormCreate>(window, input, |this, answer, window, cx| {
            this.busy = false;
            match answer {
                Ok(form) => {
                    window.close_dialog(cx);
                    ows_ui::open(Route::of(["forms", &form.id]), window, cx);
                }
                Err(error) => this.problem = Some(cx.problem(&error)),
            }
            cx.notify();
        });
        cx.notify();
    }
    /// Why a field cannot be chosen.
    fn refusal(&self, field: &Field) -> Option<&'static str> {
        if field.id.as_ref().is_some_and(|id| self.have.contains(id)) {
            return Some("forms.fields.added");
        }
        refusal(field)
    }

    /// The file, and which of its tables is asked.
    fn draw_source(&self, read: &FormFieldsOutput, cx: &mut Context<Self>) -> AnyElement {
        let paint = cx.paint();
        let table = match self.title {
            None => div()
                .font_weight(MEDIUM)
                .child(cut(read.table_name.clone()))
                .into_any_element(),
            Some(_) => {
                let tables = read.tables.iter();
                let tables = tables
                    .filter_map(|one| Some((one.id.clone()?, one.name.clone()?.into())))
                    .collect();
                let view = cx.entity();
                choice(
                    "tables-field",
                    &read.table_id,
                    tables,
                    cx,
                    move |id, window, cx| {
                        view.update(cx, |this, cx| {
                            this.table = Some(id);
                            this.chosen.clear();
                            let search = this.search.clone();
                            search.update(cx, |search, cx| search.set_value("", window, cx));
                            this.look(window, cx);
                        });
                    },
                )
                .into_any_element()
            }
        };
        row()
            .gap(px(10.))
            .child(
                symbol("table")
                    .size(px(18.))
                    .flex_none()
                    .text_color(paint.on_surface_variant),
            )
            .child(div().flex_1().min_w_0().child(cut(read.name.clone())))
            .child(
                div()
                    .relative()
                    .flex_none()
                    .w(relative(0.45))
                    .child(table)
                    .named("tables"),
            )
            .into_any_element()
    }
    fn draw_field(
        &self,
        (at, field): (usize, &Field),
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let paint = cx.paint();
        let id = field.id.clone().unwrap_or_default();
        let name = field.name.clone().unwrap_or_default();
        let refusal = self.refusal(field);
        let on = self.have.contains(&id) || self.chosen.contains(&id);
        let about = match refusal {
            Some(refusal) => cx.text(refusal),
            None => {
                let sort = Sort::from(question_type(field).unwrap_or_default());
                cx.text(&format!("forms.qtype.{}", look(&sort).0))
            }
        };
        let can = refusal.is_none() && !self.busy;
        let turn = move |this: &mut Self, cx: &mut Context<Self>| {
            match this.chosen.iter().position(|one| *one == id) {
                Some(at) => drop(this.chosen.remove(at)),
                None => this.chosen.push(id.clone()),
            }
            cx.notify();
        };
        let ticks = turn.clone();
        let tick = Checkbox::new(SharedString::from(format!("tick {at}")))
            .accessibility_label(name.clone())
            .checked(on)
            .disabled(!can)
            .on_click(cx.listener(move |this, _: &bool, _, cx| ticks(this, cx)));
        // The whole line is pressed, as on the page.
        row()
            .id(SharedString::from(format!("line {at}")))
            .relative()
            .min_h(px(48.))
            .px(px(10.))
            .gap(px(10.))
            .when(at > 0, |line| {
                line.border_t_1().border_color(paint.divider_soft)
            })
            .when(refusal.is_some(), |line| {
                line.text_color(paint.on_surface_variant)
            })
            .when(on && refusal.is_none(), |line| {
                line.bg(ows_ui::look::over(paint.tertiary, 0.09, paint.surface))
            })
            .when(can, |line| {
                line.cursor_pointer()
                    .when(!on, |line| {
                        line.hover(|line| line.bg(paint.surface_container_low))
                    })
                    .on_click(cx.listener(move |this, _, _, cx| turn(this, cx)))
            })
            .child(tick)
            .child(div().flex_1().min_w_0().child(cut(name.clone())))
            .child(quiet(about, cx).max_w(relative(0.5)).text_end())
            .named(format!("field {name}"))
    }
}

impl Render for Fields {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let body = column().gap(px(12.));
        let paint = cx.paint();
        let read = match &self.read {
            Loaded::Waiting => return body.child(busy_line(cx)),
            Loaded::Failed(error) => {
                let words = cx.text(match error.code() {
                    "forbidden" => "forms.fields.noAccess",
                    _ => "forms.fields.loadFailure",
                });
                let again = soft(small_button("reload"), cx)
                    .label(cx.text("forms.fields.reload"))
                    .on_click(cx.listener(|this, _, window, cx| this.look(window, cx)));
                return body.child(problem(words, cx)).child(row().child(again));
            }
            Loaded::Ready(read) => read,
        };
        let title = self.title.as_ref().map(|title| {
            let label = cx.text("forms.builder.formTitleLabel");
            let line = soft(input(title, cx), cx)
                .aria_label(label.clone())
                .disabled(self.busy);
            let line = div().relative().child(line).named("form-title");
            field(label, line, cx)
        });
        let label = cx.text("forms.fields.search");
        let search = soft(input(&self.search, cx), cx).aria_label(label).prefix(
            symbol("search")
                .size(px(18.))
                .text_color(paint.on_surface_variant),
        );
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
            .disabled(self.busy || open.is_empty())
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
            .px(px(10.))
            .child(div().relative().child(every).named("every"))
            .child(quiet(cx.text_with("forms.fields.count", count), cx));
        let high = read.fields.len().clamp(1, 7) as f32 * 48. + 2.;
        let most = (window.viewport_size().height * 0.34).max(px(48.));
        let none = shown.is_empty().then(|| {
            quiet(cx.text("forms.fields.empty"), cx)
                .p(px(14.))
                .text_center()
        });
        let lines = shown.into_iter().enumerate();
        let lines: Vec<_> = lines.map(|line| self.draw_field(line, cx)).collect();
        body.children(self.problem.clone().map(|words| problem(words, cx)))
            .child(self.draw_source(read, cx))
            .children(title)
            .child(search)
            .child(every)
            .child(
                div()
                    .id("fields")
                    .h(px(high).min(most))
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

#[cfg(test)]
mod tests {
    use super::*;

    fn field(id: &str, kind: &str, options: &[&str]) -> Field {
        Field {
            id: Some(id.into()),
            name: Some(id.to_uppercase()),
            r#type: Some(kind.into()),
            primary: None,
            options: Some(options.iter().map(|option| option.to_string()).collect()),
        }
    }

    #[test]
    fn the_title_leaves_out_what_a_response_table_adds() {
        assert_eq!(title_from("Sign-ups (Responses) "), "Sign-ups");
        assert_eq!(title_from("Stock"), "Stock");
        assert_eq!(title_from("\u{62a5}\u{540d}"), "\u{62a5}\u{540d}");
        assert_eq!(title_from(&"a".repeat(200)).len(), TITLE);
    }

    #[test]
    fn chosen_fields_become_questions() {
        let fields = [
            field("name", "text", &[]),
            field("size", "singleSelect", &["S", "M"]),
            field("tags", "multiSelect", &[]),
            field("sum", "formula", &[]),
            field("due", "date", &[]),
        ];
        let chosen = ["due", "size", "tags", "sum"].map(str::to_owned);
        let asked = questions(&fields, &chosen);
        let kinds: Vec<_> = asked.iter().map(|one| one.r#type.as_str()).collect();
        assert_eq!(kinds, ["multiple_choice", "date"]);
        assert_eq!(asked[0].options.as_ref().map(Vec::len), Some(2));
        assert_eq!(asked[1].order, 1);
        assert_eq!(refusal(&fields[2]), Some("forms.fields.noChoices"));
        assert_eq!(refusal(&fields[3]), Some("forms.fields.unsupported"));
        assert_eq!(refusal(&fields[4]), None);
    }
}
