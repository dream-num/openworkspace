//! People in the panel: whom an approval asks.

use super::{
    Editor,
    form::{hint, labeled, listed, reference, round},
};
use crate::model::expression::is_expression;
use crate::told::Told;
use gpui::{
    AppContext, Context, Div, Entity, SharedString, Subscription, Window, div, prelude::*, px,
};
use gpui_component::Disableable;
use ows_api::Capability;
use ows_ui::{
    Named, Sides, Words,
    checkbox::Checkbox,
    parts::{column, row},
    pick::{Chosen as Picked, People, Someone},
    who::{self, Card},
};
use serde_json::{Value, json};

/// A field to find people in. Whoever is chosen goes into the definition, and the field is empty again.
pub struct Chosen {
    people: Entity<People>,
    _picked: Subscription,
}

impl Editor {
    /// The field, made when it is first drawn.
    pub(super) fn find_person(
        &mut self,
        key: &str,
        placeholder: SharedString,
        without: Vec<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
        picked: impl Fn(&mut Self, Someone, &mut Context<Self>) + 'static,
    ) -> Entity<People> {
        if let Some(known) = self.people.get(key) {
            let people = known.people.clone();
            people.update(cx, |people, _| people.leave_out(without));
            return people;
        }
        let people = cx.new(|cx| People::new(placeholder, window, cx).without(without));
        let heard = cx.subscribe_in(
            &people,
            window,
            move |this, people, _: &Picked, window, cx| {
                let chosen = people.read(cx).chosen().first().cloned();
                if let Some(someone) = chosen {
                    people.update(cx, |people, cx| people.clear(window, cx));
                    picked(this, someone, cx);
                }
            },
        );
        let known = Chosen {
            people: people.clone(),
            _picked: heard,
        };
        self.people.insert(key.to_owned(), known);
        people
    }

    /// Whom an approval asks. Nobody named means the one who runs the flow.
    pub(super) fn approvers(
        &mut self,
        at: &str,
        schema: &Value,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let value = self.at(at);
        let place = at.to_owned();
        if let Some(reference) = reference(&value) {
            return self.chip(at, &reference, cx, move |this, _, cx| {
                this.put(&place, None, cx);
            });
        }
        let Some(items) = listed(&value).filter(|items| items.iter().all(Value::is_string)) else {
            return self.json(at, schema, window, cx);
        };
        let ids: Vec<String> = items
            .iter()
            .filter_map(Value::as_str)
            .map(str::to_owned)
            .collect();
        let mut rows = column().w_full().gap(px(8.));
        for (index, id) in ids.iter().enumerate() {
            let name = format!("{at}/{index}");
            let (place, last) = (at.to_owned(), ids.len() == 1);
            let remove = move |this: &mut Self, _: &mut Window, cx: &mut Context<Self>| {
                let from = if last {
                    place.clone()
                } else {
                    format!("{place}/{index}")
                };
                this.put(&from, None, cx);
            };
            if let Some(reference) = reference(&items[index]) {
                rows = rows.child(self.chip(&name, &reference, cx, remove));
                continue;
            }
            let said = match is_expression(id) {
                true => Some(id.clone().into()),
                false => self.person_name(id, cx),
            };
            let said = said.unwrap_or_else(|| cx.text("flows.drive.reference"));
            let label = cx.text("flows.panel.removeItem");
            let button = SharedString::from(format!("remove {name}"));
            rows = rows.child(
                row()
                    .gap(px(8.))
                    .child(div().flex_1().min_w_0().child(who::chip(
                        SharedString::from(format!("asked {name}")),
                        Card::person(id, said),
                        24.,
                        cx,
                    )))
                    .when(self.is_editable(), |row| {
                        row.child(
                            round(button.clone(), "close", label, cx)
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    remove(this, window, cx);
                                }))
                                .named(button),
                        )
                    }),
            );
        }
        let most = schema["maxItems"].as_u64().unwrap_or(u64::MAX);
        if !self.is_editable() || ids.len() as u64 >= most {
            return rows;
        }
        let add = |place: String| {
            move |this: &mut Self, id: Value, cx: &mut Context<Self>| {
                let mut next = listed(&this.at(&place)).unwrap_or_default();
                if !next.contains(&id) {
                    next.push(id);
                }
                this.put(&place, Some(next.into()), cx);
            }
        };
        let picked = add(at.to_owned());
        let find = self.find_person(
            at,
            cx.text("flows.panel.findApprover"),
            ids,
            window,
            cx,
            move |this, someone, cx| picked(this, someone.id.into(), cx),
        );
        let find = div().relative().w_full().child(find);
        // By their ids, or by the variables that say who it is.
        let name = format!("technical {at}");
        let (head, open) = self.disclosure(&name, cx.text("flows.panel.technicalDetails"), cx);
        let plain = open.then(|| self.list(at, items, schema, window, cx));
        rows.child(find.named(at.to_owned()))
            .child(column().w_full().gap(px(4.)).child(head).children(plain))
    }

    /// The skills an AI step applies, by name among those its owner turned on. One the step names that cannot be used
    /// any more stays here to be taken out.
    pub(super) fn skills(&mut self, at: &str, cx: &mut Context<Self>) -> Div {
        let list = self.fact(ows_api::copilot::SkillList::ID, json!({}), cx);
        let failed = matches!(list, super::Fact::Failed);
        let known = list.ready();
        let known = known.as_ref().and_then(|known| known.as_array());
        let known = known.cloned().unwrap_or_default();
        let chosen = listed(&self.at(at)).unwrap_or_default();
        let named = |skill: &Value| skill["name"].as_str().unwrap_or_default().to_owned();
        let usable: Vec<_> = known
            .iter()
            .filter(|skill| skill["active"] == true)
            .collect();
        let mut lines: Vec<(Value, SharedString)> = usable
            .iter()
            .map(|skill| (skill["id"].clone(), named(skill).into()))
            .collect();
        for (index, id) in chosen.iter().enumerate() {
            if usable.iter().any(|skill| skill["id"] == *id) {
                continue;
            }
            let skill = known.iter().find(|skill| skill["id"] == *id);
            let label = match skill {
                Some(skill) => {
                    cx.text_with("flows.skills.unusable", &[("name", named(skill).into())])
                }
                None => cx.text_with("flows.skills.missing", &[("number", (index + 1).into())]),
            };
            lines.push((id.clone(), label));
        }
        let said = if failed {
            Some("flows.skills.unavailable")
        } else {
            usable.is_empty().then_some("flows.skills.none")
        };
        let boxes = lines.into_iter().map(|(id, label)| {
            let name = SharedString::from(format!("skill {label}"));
            let (place, chosen) = (at.to_owned(), chosen.clone());
            let check = Checkbox::new(name.clone())
                .checked(chosen.contains(&id))
                .child(div().font_weight(ows_ui::MEDIUM).says(label.clone()))
                .accessibility_label(label)
                .disabled(!self.is_editable())
                .on_click(cx.listener(move |this, on: &bool, _, cx| {
                    let others = chosen.iter().filter(|one| **one != id);
                    let mut next: Vec<_> = others.cloned().collect();
                    next.extend(on.then(|| id.clone()));
                    this.put(&place, (!next.is_empty()).then(|| next.into()), cx);
                }));
            row().relative().min_h(px(32.)).child(check).named(name)
        });
        let boxes: Vec<_> = boxes.collect();
        let form = column()
            .gap(px(4.))
            .child(hint(cx.text("flows.skills.hint"), cx))
            .children(said.map(|id| hint(cx.text(id), cx)))
            .child(column().children(boxes));
        labeled(cx.text("flows.skills.label"), form).children(self.problem_at(at, cx))
    }
}
