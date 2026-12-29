//! The inputs of a step, each drawn by its schema: choices, numbers, words with variables, lists, and objects with
//! fields of their own. No input is known by name here, so a step a module adds has a form at once.

use super::{
    Editor,
    form::{hint, labeled, link, listed, name_of, of_reference, reference, round, wrong},
    guide::hints_of,
    text::Kind,
    text::Line,
};
use crate::{
    model::{tree::escaped, variables::types},
    words,
};
use gpui::{Context, Div, SharedString, Window, div, prelude::*, px};
use gpui_component::Disableable;
use ows_ui::{
    Named, Paints, Sides, Words,
    checkbox::Checkbox,
    parts::{column, row},
};
use serde_json::{Map, Value, json};

/// The templates of a site that are no longer offered. A step that has one keeps it.
/// How high a computation is, which nothing is put into.
const LOW: f32 = 36.;
const RETIRED: [&str; 5] = ["event", "club", "project", "team", "help-center"];

/// An input: where the definition keeps it, and what its schema says.
pub struct Field<'a> {
    /// The JSON pointer of its value.
    pub at: String,
    /// Where its words are: the capability, and the fields it is inside of.
    pub parent: Option<String>,
    pub key: &'a str,
    pub schema: &'a Value,
    pub required: bool,
    /// Whether its hints are shown. The fields of a repeated record say theirs once, above.
    pub hinted: bool,
}
/// A field that is described by others: where it is, where its words are, and what describes it.
struct Record<'a> {
    at: &'a str,
    path: Option<&'a str>,
    schema: &'a Value,
}
impl<'a> Field<'a> {
    pub fn new(at: String, parent: Option<String>, key: &'a str, schema: &'a Value) -> Self {
        Self {
            at,
            parent,
            key,
            schema,
            required: false,
            hinted: true,
        }
    }
    pub fn required(mut self, required: bool) -> Self {
        self.required = required;
        self
    }
    pub fn hinted(mut self, hinted: bool) -> Self {
        self.hinted = hinted;
        self
    }
}

impl Editor {
    /// Words with variables in them, and the button that puts one in.
    pub(super) fn words(
        &mut self,
        at: &str,
        schema: &Value,
        placeholder: Option<SharedString>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let value = self.at(at);
        let place = at.to_owned();
        self.words_of(
            at,
            value,
            schema,
            placeholder,
            move |this, value, cx| this.put(&place, value, cx),
            window,
            cx,
        )
    }
    #[allow(clippy::too_many_arguments)]
    pub(super) fn words_of(
        &mut self,
        key: &str,
        value: Value,
        schema: &Value,
        placeholder: Option<SharedString>,
        write: impl Fn(&mut Self, Option<Value>, &mut Context<Self>) + Clone + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let computed = !value.is_null() && crate::model::expression::pieces(&value).is_none();
        let mut line = Line::new(key, Kind::Words, value);
        if computed {
            line = line.high(LOW);
        }
        line.hint = placeholder;
        if !computed {
            let insert =
                |this: &Self, key: &str, cx: &mut Context<Self>| this.insert(key, schema, cx);
            return self.typed_with(line, insert, write, window, cx);
        }
        // A computation is shown as it is written, and can only be replaced as a whole.
        let clear = write.clone();
        let typed = self.typed(line, write, window, cx).font_family("Menlo");
        let label = cx.text("flows.panel.clear");
        let button = link(format!("clear {key}"), "", label, cx);
        let button = button.on_click(cx.listener(move |this, _, _, cx| {
            clear(this, Some("".into()), cx);
        }));
        let line = row().w_full().gap(px(6.));
        line.child(typed.flex_1()).child(button)
    }

    /// One input with its label, its hints and what is wrong with it.
    pub(super) fn field(
        &mut self,
        field: Field,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let Field {
            at,
            parent,
            key,
            schema,
            required,
            hinted,
        } = field;
        let parent = parent.as_deref();
        let path = parent.map(|parent| format!("{parent}.{key}"));
        let path = path.as_deref();
        let asks = parent == Some(crate::catalog::ASK);
        let approvers = asks && key == "approvers";
        let label = if asks && key == "timeoutSeconds" {
            cx.text("flows.panel.replyWithin")
        } else if parent == Some("office.tool.result") && key == "id" {
            cx.text("flows.drive.task")
        } else {
            words::label(path, key, cx)
        };
        let mark = if required { " *" } else { "" };
        let mut form = column().w_full().min_w_0().gap(px(4.));
        form = form.child(name_of(format!("{label}{mark}")));
        if approvers {
            form = form.child(hint(cx.text("flows.panel.approversHint"), cx));
        } else if hinted {
            for (part, own, path) in hints_of(schema, path) {
                let text = words::of_input(path.as_deref(), part, &own, cx);
                form = form.child(hint(text, cx));
            }
            form = form.children(self.guide(&at, path, schema, cx));
        }
        let control = if approvers {
            self.approvers(&at, schema, window, cx)
        } else if asks && key == "timeoutSeconds" {
            self.reply_within(&at, schema, window, cx)
        } else {
            self.control(&at, path, schema, window, cx)
        };
        let problem = self.problem_at(&at, cx);
        form.child(control).children(problem)
    }

    /// What a field is filled in with, by the kinds of value its schema takes.
    pub(super) fn control(
        &mut self,
        at: &str,
        path: Option<&str>,
        schema: &Value,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let value = self.at(at);
        let kinds = types(schema);
        let takes = |kind: &str| kinds.contains(&kind);
        let words = takes("string") || kinds.is_empty();
        let place = at.to_owned();
        if let Some(reference) = reference(&value).filter(|_| {
            words::choices(schema).is_some() || !words || takes("array") || takes("object")
        }) {
            return self.chip(at, &reference, cx, move |this, _, cx| {
                this.put(&place, None, cx);
            });
        }
        if let Some(mut choices) = words::choices(schema) {
            if path == Some("sites.project.create.template") {
                let stays = |id: &str| !RETIRED.contains(&id) || value == id;
                choices.retain(|one| one.as_str().is_none_or(stays));
            }
            return self.choices(at, path, choices, &value, cx);
        }
        let of_items = words::choices(&schema["items"]).filter(|_| path.is_some());
        if let Some(choices) = of_items
            && let Some(chosen) = listed(&value)
            && chosen.iter().all(|one| choices.contains(one))
        {
            return self.checks(at, path, choices, chosen, schema, cx);
        }
        if (takes("number") || takes("integer")) && !words {
            let place = place.clone();
            let number = self.typed(
                Line::new(at, Kind::Number, value),
                move |this, value, cx| this.put(&place, value, cx),
                window,
                cx,
            );
            let line = row().w_full().gap(px(8.)).child(number.flex_1());
            return line.children(self.whole(at, schema, cx));
        }
        if takes("boolean") && !words {
            let options = vec![
                (String::new(), cx.text("flows.panel.choose")),
                ("true".into(), cx.text("flows.panel.yes")),
                ("false".into(), cx.text("flows.panel.no")),
            ];
            let current = value.as_bool().map(|yes| yes.to_string());
            let current = current.unwrap_or_default();
            let choice = self.select(
                at.to_owned(),
                options,
                &current,
                cx,
                move |this, value, _, cx| {
                    let value = (!value.is_empty()).then(|| Value::Bool(value == "true"));
                    this.put(&place, value, cx);
                },
            );
            let line = row().w_full().gap(px(8.)).child(choice.flex_1());
            return line.children(self.whole(at, schema, cx));
        }
        if takes("object") {
            return self.object(at, path, schema, true, window, cx);
        }
        if takes("array") {
            let plain = schema["items"]["type"] == "string" || schema["items"].is_null();
            return match listed(&value).filter(|_| plain) {
                Some(items) => self.list(at, items, schema, window, cx),
                None => self.json(at, schema, window, cx),
            };
        }
        self.words(at, schema, None, window, cx)
    }

    /// The button that makes a variable the whole value.
    pub(super) fn whole(&self, at: &str, schema: &Value, cx: &mut Context<Self>) -> Option<Div> {
        let place = at.to_owned();
        self.variable(at, schema, true, cx, move |this, reference, _, cx| {
            this.put(&place, Some(of_reference(&reference)), cx);
        })
    }

    fn choices(
        &self,
        at: &str,
        path: Option<&str>,
        choices: Vec<Value>,
        value: &Value,
        cx: &mut Context<Self>,
    ) -> Div {
        let written = |choice: &Value| match choice {
            Value::String(text) => text.clone(),
            other => other.to_string(),
        };
        let mut options = vec![(String::new(), cx.text("flows.panel.choose"))];
        options.extend(
            choices
                .iter()
                .map(|choice| (written(choice), words::option(path, choice, cx))),
        );
        // Nothing chosen is not the same as the choice of nothing.
        let is_set = self.definition.pointer(at).is_some();
        let current = if is_set {
            written(value)
        } else {
            String::new()
        };
        let place = at.to_owned();
        self.select(
            at.to_owned(),
            options,
            &current,
            cx,
            move |this, value, _, cx| {
                let value = choices.iter().find(|choice| written(choice) == value);
                this.put(&place, value.cloned(), cx);
            },
        )
    }

    fn checks(
        &self,
        at: &str,
        path: Option<&str>,
        choices: Vec<Value>,
        chosen: Vec<Value>,
        schema: &Value,
        cx: &mut Context<Self>,
    ) -> Div {
        let mut boxes = row().w_full().flex_wrap().gap_x(px(16.)).gap_y(px(4.));
        for choice in choices {
            let (place, on) = (at.to_owned(), chosen.contains(&choice));
            let label = words::option(path, &choice, cx);
            let name = SharedString::from(format!("{at} {}", choice.as_str().unwrap_or_default()));
            let chosen = chosen.clone();
            let check = Checkbox::new(name.clone())
                .checked(on)
                .label(label)
                .disabled(!self.is_editable())
                .on_click(cx.listener(move |this, on: &bool, _, cx| {
                    let mut next: Vec<_> = chosen
                        .iter()
                        .filter(|one| **one != choice)
                        .cloned()
                        .collect();
                    next.extend(on.then(|| choice.clone()));
                    this.put(&place, (!next.is_empty()).then(|| next.into()), cx);
                }));
            let check = row().relative().h(px(32.)).child(check);
            boxes = boxes.child(check.named(name));
        }
        let whole = self.whole(at, schema, cx);
        column().w_full().gap(px(4.)).child(boxes).children(whole)
    }

    /// A list of texts, one under the other.
    pub(super) fn list(
        &mut self,
        at: &str,
        items: Vec<Value>,
        schema: &Value,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let mut rows = column().w_full().gap(px(8.));
        let none = Value::Null;
        for place in 0..items.len() {
            let item = format!("{at}/{place}");
            let typed = self.words(&item, &none, None, window, cx);
            let gone = self.take_away(&item, cx.text("flows.panel.removeItem"), cx);
            let line = row().gap(px(8.)).child(typed.flex_1());
            rows = rows.child(line.children(gone));
        }
        let (place, next) = (at.to_owned(), format!("{at}/{}", items.len()));
        let add = self.is_editable().then(|| {
            let name = format!("add {at}");
            link(name.clone(), "add", cx.text("flows.panel.addItem"), cx)
                .on_click(cx.listener(move |this, _, _, cx| {
                    if this.at(&place).is_array() {
                        this.put(&next, Some("".into()), cx);
                    } else {
                        this.put(&place, Some(json!([""])), cx);
                    }
                }))
                .named(name)
        });
        let line = row().flex_wrap().gap(px(8.)).children(add);
        rows.child(line.children(self.whole(at, schema, cx)))
    }
    pub(super) fn take_away(
        &self,
        at: &str,
        label: SharedString,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let place = at.to_owned();
        let name = SharedString::from(format!("remove {at}"));
        self.is_editable().then(|| {
            round(name.clone(), "close", label, cx)
                .on_click(cx.listener(move |this, _, _, cx| this.put(&place, None, cx)))
                .named(name)
        })
    }

    /// A value the form has no better field for, as JSON.
    pub(super) fn json(
        &mut self,
        at: &str,
        schema: &Value,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        self.json_of(Kind::Json, at, schema, window, cx)
    }
    /// The same for what is long, such as a schema, which no variable is.
    /// It is marked where it does not read as JSON, and nowhere else.
    pub(super) fn pretty(&mut self, at: &str, window: &mut Window, cx: &mut Context<Self>) -> Div {
        self.json_of(Kind::Pretty, at, &Value::Null, window, cx)
    }
    fn json_of(
        &mut self,
        kind: Kind,
        at: &str,
        schema: &Value,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let (value, place) = (self.at(at), at.to_owned());
        let half = self.is_half(at, cx);
        let line = Line::new(at, kind, value);
        let line = if kind == Kind::Pretty {
            line.wrong(half)
        } else {
            line
        };
        let typed = self.typed(
            line,
            move |this, value, cx| this.put(&place, value, cx),
            window,
            cx,
        );
        column()
            .w_full()
            .gap(px(4.))
            .child(typed)
            .children(
                (kind == Kind::Json)
                    .then(|| self.whole(at, schema, cx))
                    .flatten(),
            )
            .children(half.then(|| wrong(cx.text("flows.panel.notJson"), cx)))
    }

    /// The fields of an object: those its schema names, and rows of a name and a value where it takes any.
    pub(super) fn object(
        &mut self,
        at: &str,
        path: Option<&str>,
        schema: &Value,
        hinted: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let none = Map::new();
        let known = schema["properties"].as_object().unwrap_or(&none);
        let required = schema["required"].as_array();
        let is_required = |key: &str| required.is_some_and(|all| all.iter().any(|one| one == key));
        let paint = cx.paint();
        // Named fields inside a field stand in from it, along a line.
        let mut form = column().w_full().min_w_0().gap(px(12.));
        let inside = path.is_some() && !known.is_empty() && hinted;
        if inside {
            form = form
                .ps(px(12.))
                .border_s(px(2.))
                .border_color(paint.outline_variant);
        }
        for (key, inner) in known {
            let place = format!("{at}/{}", escaped(key));
            let field = Field::new(place, path.map(str::to_owned), key, inner)
                .required(is_required(key))
                .hinted(hinted);
            form = form.child(self.field(field, window, cx));
        }
        let any = &schema["additionalProperties"];
        if *any == Value::Bool(false) {
            return form;
        }
        let record = any["properties"].is_object();
        if record {
            form = form.children(self.record_help(at, path, any, cx));
        }
        let value = self.at(at);
        let free: Vec<String> = value
            .as_object()
            .into_iter()
            .flat_map(Map::keys)
            .filter(|key| !known.contains_key(*key))
            .cloned()
            .collect();
        for key in &free {
            let place = format!("{at}/{}", escaped(key));
            let name = self.name_of_field(at, key, known, window, cx);
            let label = cx.text_with("flows.panel.removeField", &[("name", key.clone().into())]);
            let remove = self.take_away(&place, label, cx);
            if record {
                let entry = path.map(|path| format!("{path}.entry"));
                let of = Record {
                    at: &place,
                    path: entry.as_deref(),
                    schema: any,
                };
                form = form.child(self.record(of, name, remove, window, cx));
                continue;
            }
            let value = self.words(&place, any, None, window, cx);
            let head = row().w_full().items_start().gap(px(8.));
            // A computation is as wide as the name over it.
            let given = self.at(&place);
            let computed = !given.is_null() && crate::model::expression::pieces(&given).is_none();
            let value = row().w_full().gap(px(8.)).child(value.flex_1());
            let value = value.children(computed.then(|| div().flex_none().w(px(36.))));
            let remove = remove.map(|remove| div().pt(px(6.)).child(remove));
            let head = head.child(name.flex_1()).children(remove);
            let entry = column().w_full().gap(px(8.)).child(head);
            form = form.child(entry.child(value));
        }
        if !self.is_editable() {
            return form;
        }
        let place = at.to_owned();
        let taken: Vec<String> = known.keys().cloned().chain(free.iter().cloned()).collect();
        let name = format!("add {at}");
        let add = link(name.clone(), "add", cx.text("flows.panel.addField"), cx);
        let add = add.on_click(cx.listener(move |this, _, _, cx| {
            let free = (1..).map(|at| format!("field{at}"));
            let mut free = free.filter(|name| !taken.contains(name));
            let name = free.next().unwrap_or_default();
            let start = if record {
                json!({ "type": "string" })
            } else {
                "".into()
            };
            this.put(&format!("{place}/{name}"), Some(start), cx);
        }));
        form.child(row().child(add.named(name)))
    }

    /// A field that is described: its name, its kind and what takes it away in one line, over what else is said of it.
    fn record(
        &mut self,
        of: Record,
        name: Div,
        remove: Option<impl IntoElement>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let paint = cx.paint();
        let known = of.schema["properties"].as_object();
        let mut fields = known.into_iter().flatten().map(|(key, inner)| {
            let place = format!("{}/{}", of.at, escaped(key));
            let field = Field::new(place, of.path.map(str::to_owned), key, inner);
            field.hinted(false)
        });
        let first = fields.next();
        let rest: Vec<_> = fields.collect();
        let kind = first.map(|field| self.field(field, window, cx));
        let named = labeled(cx.text("flows.panel.valueName"), name);
        // Beside the fields, and not beside their names.
        let remove = remove.map(|remove| div().flex_none().pt(px(30.)).child(remove));
        let head = row()
            .w_full()
            .items_start()
            .gap(px(8.))
            .child(named.flex_1())
            .children(kind.map(|kind| kind.w(gpui::relative(0.34)).flex_none()))
            .children(remove);
        let mut card = column()
            .w_full()
            .gap(px(12.))
            .p(px(12.))
            .rounded(px(12.))
            .border_1()
            .border_color(paint.outline_variant)
            .bg(paint.surface_container_low)
            .child(head);
        for field in rest {
            card = card.child(self.field(field, window, cx));
        }
        card
    }

    /// The name of a field that a person made up. It is written when they are done with it, and not where another
    /// field has it.
    fn name_of_field(
        &mut self,
        at: &str,
        key: &str,
        known: &Map<String, Value>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let name = format!("name {at}/{key}");
        let known: Vec<String> = known.keys().cloned().collect();
        let (place, before, doubled) = (at.to_owned(), key.to_owned(), format!("double {name}"));
        let is_double = self.manual.contains_key(&doubled);
        let typed = self.typed(
            Line::new(&name, Kind::Name, key.into()),
            move |this, next, cx| {
                let next = next.as_ref().and_then(Value::as_str).unwrap_or_default();
                let next = next.trim().to_owned();
                let Value::Object(fields) = this.at(&place) else {
                    return;
                };
                if next.is_empty() || fields.contains_key(&next) || known.contains(&next) {
                    this.manual.insert(doubled.clone(), String::new());
                    return cx.notify();
                }
                this.manual.remove(&doubled);
                // It keeps its place among the others.
                let fields = fields.into_iter().map(|(name, value)| {
                    if name == before {
                        (next.clone(), value)
                    } else {
                        (name, value)
                    }
                });
                this.put(&place, Some(Value::Object(fields.collect())), cx);
            },
            window,
            cx,
        );
        column()
            .gap(px(4.))
            .child(typed)
            .children(is_double.then(|| wrong(cx.text("flows.panel.duplicateName"), cx)))
    }

    /// The deadline of an approval: elapsed time, whatever the clocks do meanwhile.
    fn reply_within(
        &mut self,
        at: &str,
        schema: &Value,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let value = self.at(at);
        if !value.is_null() && !value.is_number() {
            return self.control(at, None, schema, window, cx);
        }
        let seconds = value.as_i64();
        let own = match seconds {
            Some(seconds) if seconds % 60 != 0 => 1,
            Some(seconds) if seconds % 3600 != 0 => 60,
            _ => 3600,
        };
        let name = format!("unit {at}");
        let unit = self.manual.get(&name).and_then(|unit| unit.parse().ok());
        let unit: i64 = unit.unwrap_or(own);
        let count = seconds.map(|seconds| seconds as f64 / unit as f64);
        let count = count.map_or(Value::Null, |count| {
            if count.fract() == 0. {
                json!(count as i64)
            } else {
                json!(count)
            }
        });
        let (place, unit_place) = (at.to_owned(), at.to_owned());
        let line =
            Line::new(at, Kind::Number, count.clone()).hint(cx.text("flows.step.defaultLimit"));
        let number = self.typed(
            line,
            move |this, value, cx| {
                let count = value.as_ref().and_then(Value::as_f64);
                let seconds = count.map(|count| json!((count * unit as f64) as i64));
                this.put(&place, seconds, cx);
            },
            window,
            cx,
        );
        let units = [
            (3600, "flows.panel.unit.hours"),
            (60, "flows.panel.unit.minutes"),
            (1, "flows.panel.unit.seconds"),
        ];
        let units = units.map(|(unit, label)| (unit.to_string(), cx.text(label)));
        let key = name.clone();
        let choice = self.select(
            name,
            units.to_vec(),
            &unit.to_string(),
            cx,
            move |this, chosen, _, cx| {
                let next: i64 = chosen.parse().unwrap_or(3600);
                this.manual.insert(key.clone(), chosen);
                if let Some(count) = count.as_f64() {
                    let seconds = json!((count * next as f64) as i64);
                    this.put(&unit_place, Some(seconds), cx);
                }
                cx.notify();
            },
        );
        let halves = [number, choice].map(|half| div().flex_1().w_0().child(half));
        let form = column().w_full().gap(px(4.));
        form.child(row().gap(px(8.)).children(halves))
            .children(self.whole(at, schema, cx))
    }
}
