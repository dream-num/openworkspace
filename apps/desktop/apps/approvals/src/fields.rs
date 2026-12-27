//! What a template asks for: its sections and fields, each with what its type needs.

use crate::{
    designer::{Designer, Kind, section, share},
    edit::{self, fresh, is_on, list, text},
};
use gpui::{Context, Div, SharedString, Window, prelude::*, px};
use ows_api::Value;
use ows_ui::{
    Named, Paints, Words,
    parts::{
        Worded, bare, chip, column, field, glyph, icon_button, row, signed, small_button, symbol,
    },
};
use serde_json::json;

pub const TYPES: [&str; 19] = [
    "short_answer",
    "paragraph",
    "multiple_choice",
    "checkboxes",
    "dropdown",
    "linear_scale",
    "rating",
    "multiple_choice_grid",
    "checkbox_grid",
    "date",
    "time",
    "file_upload",
    "person",
    "department",
    "number",
    "currency",
    "email",
    "phone",
    "line_items",
];
const FIELDS: &str = "/formSchema/fields";
const SECTIONS: &str = "/formSchema/sections";

fn is_choice(kind: &str) -> bool {
    matches!(
        kind,
        "multiple_choice" | "checkboxes" | "dropdown" | "single_select" | "multi_select"
    )
}

/// Older templates keep the choices of a field as words alone.
fn choices_of(field: &Value) -> Vec<Value> {
    let whole = |(at, one): (usize, &Value)| match one {
        Value::String(label) => json!({ "id": format!("opt_{}", at + 1), "label": label }),
        one => one.clone(),
    };
    list(field, "/options")
        .iter()
        .enumerate()
        .map(whole)
        .collect()
}

/// Where an answer or a section leads, as the word of a choice.
fn way(branch: &Value) -> String {
    match text(branch, "/kind") {
        "submit" => "submit".into(),
        "goto" => format!("goto {}", text(branch, "/sectionId")),
        _ => "continue".into(),
    }
}
fn branch(way: &str) -> Value {
    match way.split_once(' ') {
        Some((_, section)) => json!({ "kind": "goto", "sectionId": section }),
        None => json!({ "kind": way }),
    }
}

/// Writes the choices of every field out, so that each has a place to write to.
pub fn write_out(design: &mut Value) {
    for at in 0..list(design, FIELDS).len() {
        let field = &design["formSchema"]["fields"][at];
        if is_choice(text(field, "/type")) {
            let options = choices_of(field);
            design["formSchema"]["fields"][at]["options"] = options.into();
        }
    }
}

/// The form as the server is told of it: choices that nobody changed stay as they are kept, or an older template would
/// count as changed when it was only looked at.
pub fn folded(form: &Value, kept: &Value) -> Value {
    let mut form = form.clone();
    for field in edit::list_mut(&mut form, "/fields") {
        let mut kept = list(kept, "/fields").iter();
        let kept = kept.find(|kept| kept["id"] == field["id"]);
        let kept = kept.filter(|kept| json!(choices_of(kept)) == field["options"]);
        if let Some(options) = kept.and_then(|kept| kept.get("options")) {
            field["options"] = options.clone();
        }
    }
    form
}

impl Designer {
    fn say_number(cx: &Context<Self>, id: &str, name: &'static str, number: usize) -> String {
        cx.text_with(id, &[(name, number.into())]).to_string()
    }

    fn add_section(&mut self, cx: &mut Context<Self>) {
        let count = list(&self.design, SECTIONS).len();
        let title = |number: usize| {
            Self::say_number(cx, "approvals.designer.sectionDefault", "num", number)
        };
        let (first, next) = (title(1), title(count.max(1) + 1));
        self.change(cx, |design| {
            let sections = edit::list_mut(design, SECTIONS);
            if sections.is_empty() {
                sections.push(json!({ "id": fresh(), "title": first, "order": 0, "nextAction": { "kind": "continue" } }));
            }
            if let Some(last) = sections.last_mut().filter(|last| text(last, "/nextAction/kind") == "submit") {
                last["nextAction"] = json!({ "kind": "continue" });
            }
            sections.push(json!({ "id": fresh(), "title": next, "order": sections.len(), "nextAction": { "kind": "submit" } }));
            let begin = sections[0]["id"].clone();
            for field in edit::list_mut(design, FIELDS) {
                if text(field, "/sectionId").is_empty() {
                    field["sectionId"] = begin.clone();
                }
            }
        });
    }
    /// Takes a section away. Its fields go to the first that is left, and nothing leads to it any more.
    fn remove_section(&mut self, at: usize, cx: &mut Context<Self>) {
        self.change(cx, |design| {
            let sections = edit::list_mut(design, SECTIONS);
            let gone = sections.remove(at)["id"].clone();
            for (order, section) in sections.iter_mut().enumerate() {
                section["order"] = order.into();
                if section.pointer("/nextAction/sectionId") == Some(&gone) {
                    section["nextAction"] = json!({ "kind": "continue" });
                }
            }
            let first = sections[0]["id"].clone();
            for field in edit::list_mut(design, FIELDS) {
                if field["sectionId"] == gone {
                    field["sectionId"] = first.clone();
                }
                for choice in field
                    .get_mut("options")
                    .and_then(Value::as_array_mut)
                    .into_iter()
                    .flatten()
                {
                    if choice.pointer("/branch/sectionId") == Some(&gone) {
                        choice["branch"] = json!({ "kind": "continue" });
                    }
                }
            }
        });
    }
    fn add_field(&mut self, cx: &mut Context<Self>) {
        let used = |number: usize| {
            self.fields()
                .iter()
                .any(|field| text(field, "/id") == format!("field_{number}"))
        };
        let number = (self.fields().len() + 1..)
            .find(|number| !used(*number))
            .unwrap_or_default();
        let label = Self::say_number(cx, "approvals.draft.field", "index", number);
        self.change(cx, |design| {
            let mut field =
                json!({ "id": format!("field_{number}"), "label": label, "type": "short_answer" });
            if let Some(section) = list(design, SECTIONS).first() {
                field["sectionId"] = section["id"].clone();
            }
            edit::list_mut(design, FIELDS).push(field);
        });
    }
    /// Another type of field, with what it cannot do without.
    fn retype(&mut self, at: usize, kind: String, cx: &mut Context<Self>) {
        let option = |number| Self::say_number(cx, "approvals.draft.option", "index", number);
        let column = |number| Self::say_number(cx, "approvals.draft.column", "index", number);
        let row = Self::say_number(cx, "approvals.draft.row", "index", 1);
        let (options, columns) = ([option(1), option(2)], [column(1), column(2)]);
        let (description, amount) = (
            cx.text("approvals.draft.description"),
            cx.text("approvals.draft.amount"),
        );
        self.change(cx, |design| {
            let Some(field) = edit::list_mut(design, FIELDS).get_mut(at) else { return };
            let mut need = |name: &str, value: Value| {
                if field[name].is_null() || field[name].as_array().is_some_and(Vec::is_empty) {
                    field[name] = value;
                }
            };
            match kind.as_str() {
                kind if is_choice(kind) => {
                    need("options", json!([{ "id": "opt_1", "label": options[0] }, { "id": "opt_2", "label": options[1] }]));
                }
                "linear_scale" => {
                    need("scaleMin", 1.into());
                    need("scaleMax", 5.into());
                }
                "rating" => need("ratingMax", 5.into()),
                "multiple_choice_grid" | "checkbox_grid" => {
                    need("gridRows", json!([{ "id": "row_1", "label": row }]));
                    need("gridColumns", json!([{ "id": "col_1", "label": columns[0] }, { "id": "col_2", "label": columns[1] }]));
                }
                "line_items" if list(field, "/lineItemColumns").is_empty() && list(field, "/columns").is_empty() => {
                    field["columns"] = json!([
                        { "id": "description", "label": description.as_ref(), "type": "text", "required": true },
                        { "id": "amount", "label": amount.as_ref(), "type": "currency", "required": true },
                    ]);
                    field["sumColumnId"] = "amount".into();
                }
                _ => {}
            }
            field["type"] = kind.into();
        });
    }

    /// The places one can go on to from a section or an answer.
    fn ways(&self, but: &str, cx: &Context<Self>) -> Vec<(String, SharedString)> {
        let sections = list(&self.design, SECTIONS)
            .iter()
            .filter(|section| text(section, "/id") != but);
        let sections = sections.map(|section| {
            let title = Some(text(section, "/title"))
                .filter(|title| !title.is_empty())
                .unwrap_or(text(section, "/id"));
            (
                format!("goto {}", text(section, "/id")),
                cx.text_with(
                    "approvals.designer.branchGoTo",
                    &[("section", title.into())],
                ),
            )
        });
        let usual = [
            ("continue", "approvals.designer.branchContinue"),
            ("submit", "approvals.designer.branchSubmit"),
        ];
        usual
            .into_iter()
            .map(|(way, word)| (way.to_owned(), cx.text(word)))
            .chain(sections)
            .collect()
    }
    fn draw_way(&self, path: String, but: &str, cx: &Context<Self>) -> Div {
        let now = way(self.design.pointer(&path).unwrap_or(&Value::Null));
        let name = format!("at {path}");
        self.choice(
            name,
            &now,
            self.ways(but, cx),
            move |this, chosen, cx| this.put(&path, branch(&chosen), cx),
            cx,
        )
    }

    fn draw_sections(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Vec<Div> {
        let paint = cx.paint();
        let count = list(&self.design, SECTIONS).len();
        if count < 2 {
            return vec![];
        }
        let lines = (0..count).map(|at| {
            let path = format!("{SECTIONS}/{at}");
            let id = text(&self.design, &format!("{path}/id")).to_owned();
            let title = self.line(&format!("{path}/title"), Kind::Text, "", window, cx);
            row()
                .gap(px(10.))
                .p(px(8.))
                .rounded(px(8.))
                .bg(paint.surface_tonal)
                .child(signed(
                    chip(
                        (at + 1).to_string(),
                        paint.secondary_container,
                        paint.on_secondary_container,
                    ),
                    "flip_to_front",
                ))
                .child(share(1.5, title))
                .child(share(
                    1.,
                    row()
                        .gap(px(6.))
                        .child(symbol("call_split").size(px(14.)).flex_none())
                        .child(self.draw_way(format!("{path}/nextAction"), &id, cx)),
                ))
                .child(
                    bare(
                        icon_button(
                            ("remove-section", at),
                            "delete",
                            cx.text("approvals.action.remove"),
                        ),
                        cx,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| this.remove_section(at, cx)))
                    .named(format!("remove-section {}", at + 1)),
                )
        });
        lines.collect()
    }

    /// Which field holds the sum that limits and conditions go by, and its currency.
    fn draw_amount(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<Div> {
        let chosen = text(&self.design, "/formSchema/amountFieldId").to_owned();
        let sums = self.amounts(cx);
        if sums.is_empty() {
            return None;
        }
        let known = sums.iter().any(|(id, _)| *id == chosen);
        let (open, head) = self.fold(
            "field-settings",
            cx.text("approvals.designer.fieldSettings"),
            known,
            cx,
        );
        let body = open.then(|| {
            let none = (String::new(), cx.text("approvals.designer.none"));
            let sums = sums.into_iter().map(|(id, label)| {
                let words = format!("{label} ({id})");
                (id, words.into())
            });
            let choices = std::iter::once(none).chain(sums).collect();
            let act = |this: &mut Self, chosen: String, cx: &mut Context<Self>| {
                this.change(cx, |design| {
                    edit::put(
                        design,
                        "/formSchema/amountFieldId",
                        (!chosen.is_empty()).then(|| chosen.into()),
                    )
                });
            };
            let sum = self.choice("at /formSchema/amountFieldId", &chosen, choices, act, cx);
            let currency = known.then(|| {
                let line = self.line("/formSchema/defaultCurrency", Kind::Text, "USD", window, cx);
                field(cx.text("approvals.delegation.currency"), line, cx)
                    .flex_none()
                    .w(px(140.))
            });
            row()
                .items_start()
                .gap(px(10.))
                .child(share(
                    1.,
                    field(cx.text("approvals.designer.amountField"), sum, cx),
                ))
                .children(currency)
        });
        Some(column().child(head).children(body))
    }

    fn draw_options(&mut self, at: usize, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let path = format!("{FIELDS}/{at}");
        let given = &self.design.pointer(&path).cloned().unwrap_or_default();
        let options = choices_of(given);
        if list(given, "/options") != options.as_slice() {
            // One that became a choice gets its places here; the others have them from the beginning.
            edit::put(
                &mut self.design,
                &format!("{path}/options"),
                Some(options.clone().into()),
            );
        }
        let leads = matches!(
            text(given, "/type"),
            "multiple_choice" | "dropdown" | "single_select"
        ) && list(&self.design, SECTIONS).len() > 1;
        let section = text(given, "/sectionId").to_owned();
        let lines = (0..options.len()).map(|choice| {
            let place = format!("{path}/options/{choice}");
            let label = self.line(&format!("{place}/label"), Kind::Text, "", window, cx);
            let way = leads.then(|| self.draw_way(format!("{place}/branch"), &section, cx));
            let list = format!("{path}/options");
            // The last choice stays, since a field without one asks nothing.
            let remove = (options.len() > 1).then(|| {
                bare(
                    icon_button(
                        SharedString::from(format!("remove-option {at} {choice}")),
                        "delete",
                        cx.text("approvals.action.remove"),
                    ),
                    cx,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.change(cx, |design| {
                        drop(edit::list_mut(design, &list).remove(choice))
                    })
                }))
                .named(format!("remove-option {} {}", at + 1, choice + 1))
            });
            row()
                .gap(px(10.))
                .child(share(1.5, label))
                .children(way.map(|way| share(1., way)))
                .children(remove)
        });
        let lines: Vec<_> = lines.collect();
        let number = options.len() + 1;
        let label = Self::say_number(cx, "approvals.draft.option", "index", number);
        let to = format!("{path}/options");
        let add = small_button(("add-option", at))
            .icon(glyph("add"))
            .worded(cx.text("approvals.designer.addOption"))
            .on_click(cx.listener(move |this, _, _, cx| {
                let option = json!({ "id": fresh(), "label": label });
                this.change(cx, |design| edit::list_mut(design, &to).push(option));
            }))
            .named(format!("add-option {}", at + 1));
        let place = format!("{path}/allowOther");
        let other = self.tick(
            &place,
            cx.text("approvals.designer.allowOther"),
            is_on(&self.design, &place),
            cx,
        );
        column()
            .gap(px(6.))
            .children(lines)
            .child(row().min_h(px(36.)).gap(px(12.)).child(add).child(other))
    }

    /// What a type needs besides its name.
    fn draw_needs(
        &mut self,
        at: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let path = format!("{FIELDS}/{at}");
        let kind = text(&self.design, &format!("{path}/type")).to_owned();
        // A width of nothing is the room there is.
        let mut lines = |all: &[(&str, &str, Kind, f32)],
                         hint: SharedString,
                         this: &mut Self,
                         cx: &mut Context<Self>| {
            let all = all.iter().map(|(name, word, kind, width)| {
                let place = format!("{path}/{name}");
                let line = this.line(&place, *kind, hint.clone(), window, cx);
                let line = field(cx.text(word), line, cx);
                match *width > 0. {
                    true => line.flex_none().w(px(*width)),
                    false => share(1., line),
                }
            });
            let all: Vec<_> = all.collect();
            row().flex_wrap().items_start().gap(px(10.)).children(all)
        };
        const SCALE: [(&str, &str, Kind, f32); 2] = [
            (
                "scaleMin",
                "approvals.designer.scaleMin",
                Kind::Number,
                140.,
            ),
            (
                "scaleMax",
                "approvals.designer.scaleMax",
                Kind::Number,
                140.,
            ),
        ];
        const RATING: (&str, &str, Kind, f32) = (
            "ratingMax",
            "approvals.designer.ratingMax",
            Kind::Number,
            120.,
        );
        const GRID: [(&str, &str, Kind, f32); 2] = [
            (
                "gridRows",
                "approvals.designer.gridRows",
                Kind::Names("row"),
                0.,
            ),
            (
                "gridColumns",
                "approvals.designer.gridColumns",
                Kind::Names("col"),
                0.,
            ),
        ];
        const BOUNDS: [(&str, &str, Kind, f32); 2] = [
            (
                "validation/min",
                "approvals.designer.validationMin",
                Kind::Number,
                140.,
            ),
            (
                "validation/max",
                "approvals.designer.validationMax",
                Kind::Number,
                140.,
            ),
        ];
        const PATTERN: (&str, &str, Kind, f32) = (
            "validation/pattern",
            "approvals.designer.validationPattern",
            Kind::Text,
            0.,
        );
        let none = SharedString::default();
        Some(match kind.as_str() {
            "linear_scale" => lines(&SCALE, none, self, cx),
            "rating" => lines(&[RATING], none, self, cx),
            "multiple_choice_grid" | "checkbox_grid" => lines(&GRID, none, self, cx),
            "number" | "currency" => lines(&BOUNDS, none, self, cx),
            "short_answer" | "short_text" | "paragraph" => {
                let hint = cx.text("approvals.designer.validationPatternPlaceholder");
                lines(&[PATTERN], hint, self, cx)
            }
            kind if is_choice(kind) => self.draw_options(at, window, cx),
            _ => return None,
        })
    }

    fn draw_field(&mut self, at: usize, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let paint = cx.paint();
        let path = format!("{FIELDS}/{at}");
        let known = self.design.pointer(&path).cloned().unwrap_or_default();
        let kind = text(&known, "/type").to_owned();
        let types = TYPES
            .iter()
            .copied()
            .chain((!TYPES.contains(&kind.as_str())).then_some(kind.as_str()));
        let types = types
            .map(|kind| {
                (
                    kind.to_owned(),
                    cx.text(&format!("approvals.fieldType.{kind}")),
                )
            })
            .collect();
        let typed = self.choice(
            format!("at {path}/type"),
            &kind,
            types,
            move |this, chosen, cx| this.retype(at, chosen, cx),
            cx,
        );
        let sections = list(&self.design, SECTIONS);
        let section = (sections.len() > 1).then(|| {
            let choices = sections.iter().map(|one| {
                let title = Some(text(one, "/title")).filter(|title| !title.is_empty());
                let title = title.unwrap_or(text(one, "/id")).to_owned();
                (text(one, "/id").to_owned(), title.into())
            });
            let now = Some(text(&known, "/sectionId"))
                .filter(|id| !id.is_empty())
                .unwrap_or(text(&sections[0], "/id"))
                .to_owned();
            let to = format!("{path}/sectionId");
            let button = self.choice(
                format!("at {to}"),
                &now,
                choices.collect(),
                move |this, chosen, cx| this.put(&to, chosen, cx),
                cx,
            );
            share(
                1.,
                field(cx.text("approvals.designer.fieldSection"), button, cx),
            )
        });
        let label = self.line(&format!("{path}/label"), Kind::Text, "", window, cx);
        let id = self.line(&format!("{path}/id"), Kind::Text, "", window, cx);
        let needs = self.draw_needs(at, window, cx);
        let place = format!("{path}/required");
        let required = self.tick(
            &place,
            cx.text("approvals.designer.required"),
            is_on(&known, "/required"),
            cx,
        );
        let remove = bare(
            icon_button(
                ("remove-field", at),
                "delete",
                cx.text("approvals.action.remove"),
            ),
            cx,
        )
        .on_click(cx.listener(move |this, _, _, cx| {
            this.change(cx, |design| drop(edit::list_mut(design, FIELDS).remove(at)))
        }))
        .named(format!("remove-field {}", at + 1));
        column()
            .gap(px(8.))
            .p(px(10.))
            .rounded(px(8.))
            .bg(paint.surface_tonal)
            .child(
                row()
                    .flex_wrap()
                    .items_end()
                    .gap(px(10.))
                    .child(share(
                        1.,
                        field(cx.text("approvals.designer.fieldId"), id, cx),
                    ))
                    .child(share(
                        1.5,
                        field(cx.text("approvals.designer.fieldLabel"), label, cx),
                    ))
                    .child(share(
                        1.1,
                        field(cx.text("approvals.designer.fieldType"), typed, cx),
                    ))
                    .children(section)
                    .child(row().flex_none().h(px(36.)).child(required))
                    .child(row().flex_none().h(px(36.)).child(remove)),
            )
            .children(needs)
    }

    pub fn draw_fields(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let button = |name: &'static str,
                      icon: &str,
                      word: &str,
                      act: fn(&mut Self, &mut Context<Self>),
                      cx: &mut Context<Self>| {
            small_button(name)
                .icon(glyph(icon))
                .worded(cx.text(word))
                .on_click(cx.listener(move |this, _, _, cx| act(this, cx)))
                .named(name)
                .into_any_element()
        };
        let (add, split) = (
            "approvals.designer.addField",
            "approvals.designer.addSection",
        );
        let acts = vec![
            button("add-section", "flip_to_front", split, Self::add_section, cx),
            button("add-field", "add", add, Self::add_field, cx),
        ];
        let sections = self.draw_sections(window, cx);
        let amount = self.draw_amount(window, cx);
        let count = self.fields().len();
        let fields: Vec<_> = (0..count)
            .map(|at| self.draw_field(at, window, cx))
            .collect();
        let sections = (!sections.is_empty()).then(|| column().gap(px(8.)).children(sections));
        let body = column()
            .gap(px(10.))
            .children(sections)
            .children(amount)
            .children(fields);
        section(cx.text("approvals.designer.formFields"), acts, body, cx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_way_is_a_word_and_back() {
        for one in [
            json!({ "kind": "continue" }),
            json!({ "kind": "submit" }),
            json!({ "kind": "goto", "sectionId": "sec 2" }),
        ] {
            assert_eq!(branch(&way(&one)), one);
        }
        assert_eq!(way(&Value::Null), "continue");
    }

    #[test]
    fn choices_that_nobody_changed_stay_as_they_are_kept() {
        let kept = json!({ "fields": [{ "id": "a", "type": "single_select", "options": ["One", "Two"] },
            { "id": "b", "type": "short_text" }] });
        let mut design = json!({ "formSchema": kept });
        write_out(&mut design);
        assert_ne!(design["formSchema"], kept);
        assert_eq!(folded(&design["formSchema"], &kept), kept);
        design["formSchema"]["fields"][0]["options"][0]["label"] = "Three".into();
        assert_eq!(
            folded(&design["formSchema"], &kept)["fields"][0]["options"][0],
            json!({ "id": "opt_1", "label": "Three" })
        );
    }
    #[test]
    fn choices_of_an_older_template_become_whole() {
        let choices = choices_of(&json!({ "options": ["USD", { "id": "e", "label": "EUR" }] }));
        assert_eq!(
            choices,
            [
                json!({ "id": "opt_1", "label": "USD" }),
                json!({ "id": "e", "label": "EUR" })
            ]
        );
    }
}
