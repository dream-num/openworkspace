//! What a step says: whom it asks, under which condition, and how long it waits.

use super::{OPERATORS, blank_condition, is_numeric, stop};
use crate::{
    amount,
    departments::Asks,
    designer::{Designer, Kind, help, share, wrong},
    edit::{self, ids, is_on, list, text},
};
use gpui::{Context, Div, FontWeight, SharedString, Window, div, prelude::*, px};
use gpui_component::button::ButtonVariants;
use ows_api::Value;
use ows_ui::{
    Named, Paints, Sides, Words,
    parts::{Worded, column, field, quiet, row, small_button},
};
use serde_json::json;

impl Designer {
    /// A condition, or several that are joined, or one that is turned round.
    pub(super) fn draw_condition(
        &mut self,
        path: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let paint = cx.paint();
        let expression = self.design.pointer(path).cloned().unwrap_or_default();
        let first = self
            .fields()
            .first()
            .map(|field| text(field, "/id").to_owned())
            .unwrap_or_default();
        let act = |name: String, word: &str, next: Value, cx: &mut Context<Self>| {
            let to = path.to_owned();
            small_button(SharedString::from(name.clone()))
                .ghost()
                .worded(cx.text(word))
                .text_color(paint.primary)
                .on_click(cx.listener(move |this, _, _, cx| this.put(&to, next.clone(), cx)))
                .named(name)
        };
        // What it is stands in its line, as the page's field sets have it.
        let group = |title: SharedString| {
            column()
                .relative()
                .mt(px(8.))
                .gap(px(10.))
                .px(px(10.))
                .pt(px(16.))
                .pb(px(10.))
                .rounded(px(8.))
                .border_1()
                .border_color(paint.outline_variant)
                .child(
                    div()
                        .absolute()
                        .top(px(-10.))
                        .starts_at(px(8.))
                        .px(px(4.))
                        .bg(paint.surface_tonal)
                        .says(title),
                )
        };
        match text(&expression, "/kind") {
            "not" => {
                let inside = self.draw_condition(&format!("{path}/condition"), window, cx);
                let back = act(
                    format!("include {path}"),
                    "approvals.author.include",
                    expression["condition"].clone(),
                    cx,
                );
                group(cx.text("approvals.routing.not"))
                    .child(inside)
                    .child(row().child(back))
            }
            kind @ ("and" | "or") => {
                let words = [
                    ("and", "approvals.routing.and"),
                    ("or", "approvals.routing.or"),
                ];
                let join = self.word(&format!("{path}/kind"), kind, &words, cx);
                let count = list(&expression, "/conditions").len();
                let all = (0..count).map(|at| {
                    let mut rest = list(&expression, "/conditions").to_vec();
                    rest.remove(at);
                    // One that is left alone needs nothing around it.
                    let next = if rest.len() == 1 {
                        rest.remove(0)
                    } else {
                        json!({ "kind": kind, "conditions": rest })
                    };
                    let remove = act(
                        format!("remove {path} {at}"),
                        "approvals.action.remove",
                        next,
                        cx,
                    );
                    let place = format!("{path}/conditions/{at}");
                    column()
                        .pb(px(6.))
                        .border_b_1()
                        .border_color(paint.outline_variant)
                        .child(self.draw_condition(&place, window, cx))
                        .child(row().child(remove))
                });
                let all: Vec<_> = all.collect();
                let mut more = expression.clone();
                edit::list_mut(&mut more, "/conditions").push(blank_condition(&first));
                let more = act(
                    format!("add {path}"),
                    "approvals.author.addCondition",
                    more,
                    cx,
                );
                group(cx.text("approvals.author.group"))
                    .child(join)
                    .children(all)
                    .child(row().child(more))
            }
            _ => {
                let both = json!({ "kind": "and", "conditions": [expression.clone(), blank_condition(&first)] });
                let round = json!({ "kind": "not", "condition": expression.clone() });
                let both = act(
                    format!("add {path}"),
                    "approvals.author.addCondition",
                    both,
                    cx,
                );
                let round = act(format!("not {path}"), "approvals.routing.not", round, cx);
                let line = self.draw_comparison(path, &expression, window, cx);
                column()
                    .gap(px(10.))
                    .child(line)
                    .child(row().flex_wrap().gap(px(4.)).child(both).child(round))
            }
        }
    }
    fn draw_comparison(
        &mut self,
        path: &str,
        one: &Value,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let (id, operator) = (text(one, "/field").to_owned(), text(one, "/op").to_owned());
        let known = self
            .fields()
            .iter()
            .find(|field| text(field, "/id") == id)
            .cloned();
        let numeric = known.as_ref().is_some_and(is_numeric);
        let mut fields: Vec<_> = self
            .fields()
            .iter()
            .map(|field| {
                (
                    text(field, "/id").to_owned(),
                    SharedString::from(text(field, "/label").to_owned()),
                )
            })
            .collect();
        if known.is_none() {
            let word = if id.starts_with('$') {
                id.clone().into()
            } else {
                cx.text("approvals.routing.fieldMissing")
            };
            fields.insert(0, (id.clone(), word));
        }
        let to = path.to_owned();
        let what = self.choice(
            format!("at {path}/field"),
            &id,
            fields,
            move |this, field, cx| this.put(&to, blank_condition(&field), cx),
            cx,
        );
        let fits = |one: &&&str| match **one {
            now if now == operator => true,
            "gt" | "gte" | "lt" | "lte" => numeric || known.is_none(),
            "contains" => !numeric,
            _ => true,
        };
        let operators = OPERATORS
            .iter()
            .filter(fits)
            .map(|one| {
                (
                    one.to_string(),
                    cx.text(&format!("approvals.routing.{one}")),
                )
            })
            .collect();
        let to = path.to_owned();
        let how = self.choice(
            format!("at {path}/op"),
            &operator,
            operators,
            move |this, chosen, cx| {
                this.change(cx, |design| {
                    // A list is compared as one, and everything else is not.
                    let value = design
                        .pointer(&format!("{to}/value"))
                        .cloned()
                        .unwrap_or_default();
                    let value = match (chosen == "in", value) {
                        (true, Value::Array(all)) => all.into(),
                        (true, value) if value == "" => json!([]),
                        (true, value) => json!([value]),
                        (false, Value::Array(all)) => all.into_iter().next().unwrap_or("".into()),
                        (false, value) => value,
                    };
                    edit::put(design, &format!("{to}/op"), Some(chosen.into()));
                    edit::put(design, &format!("{to}/value"), Some(value));
                });
            },
            cx,
        );
        let options: Vec<_> = known
            .iter()
            .flat_map(|field| list(field, "/options"))
            .map(|one| {
                one["label"]
                    .as_str()
                    .or(one.as_str())
                    .unwrap_or_default()
                    .to_owned()
            })
            .collect();
        let place = format!("{path}/value");
        let value = if !options.is_empty() && matches!(operator.as_str(), "eq" | "neq") {
            let now = text(one, "/value").to_owned();
            let mut choices = vec![(String::new(), cx.text("approvals.designer.condValue"))];
            choices.extend(
                options
                    .into_iter()
                    .map(|label| (label.clone(), label.into())),
            );
            self.choice(
                format!("at {place}"),
                &now,
                choices,
                move |this, chosen, cx| this.put(&place, chosen, cx),
                cx,
            )
        } else {
            let kind = Kind::Compared {
                numeric,
                several: operator == "in",
            };
            let hint = cx.text("approvals.designer.condValue");
            self.line(&place, kind, hint, window, cx)
        };
        column()
            .gap(px(8.))
            .child(
                div()
                    .font_weight(FontWeight::BOLD)
                    .says(cx.text("approvals.routing.if")),
            )
            .child(what)
            .child(how)
            .child(value)
    }

    /// Who a step goes to, and how many of them have to agree.
    pub(super) fn draw_target(
        &mut self,
        place: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let path = format!("{place}/target");
        let target = self.design.pointer(&path).cloned().unwrap_or_default();
        let by_amount = amount::rule(&target).is_some();
        let kind = if by_amount {
            "amount".to_owned()
        } else {
            text(&target, "/kind").to_owned()
        };
        let several = amount::asks_several(&target);
        let label = self.advanced.then(|| {
            let line = self.line(&format!("{place}/label"), Kind::Text, "", window, cx);
            share(1., field(cx.text("approvals.detail.stepLabel"), line, cx))
        });
        let who = self.advanced.then(|| {
            let kinds = self.targets(&kind, cx);
            let to = place.to_owned();
            let act = move |this: &mut Self, kind: String, cx: &mut Context<Self>| {
                let target = this.target(&kind);
                this.change(cx, |design| {
                    edit::put(design, &format!("{to}/target"), Some(target));
                    if kind == "amount" {
                        amount::choose(design);
                    }
                    if kind == "department_heads" {
                        edit::put(design, &format!("{to}/mode"), Some("all".into()));
                    }
                });
            };
            let button = self.choice(format!("at {path}/kind"), &kind, kinds, act, cx);
            share(
                1.2,
                field(cx.text("approvals.designer.targetKind"), button, cx),
            )
        });
        let mode = several.then(|| {
            let words = [
                ("any_one", "approvals.mode.any_one"),
                ("all", "approvals.mode.all"),
            ];
            let now = text(&self.design, &format!("{place}/mode")).to_owned();
            let mode = self.word(&format!("{place}/mode"), &now, &words, cx);
            share(1., field(cx.text("approvals.designer.stepMode"), mode, cx))
        });
        let level = (self.advanced && kind == "manager").then(|| {
            let line = self.line(&format!("{path}/level"), Kind::Number, "1", window, cx);
            field(cx.text("approvals.routing.level"), line, cx)
                .flex_none()
                .w(px(140.))
        });
        let what = self.advanced.then(|| {
            let words = if by_amount {
                "approvals.author.until_approval_limit".to_owned()
            } else {
                format!("approvals.author.help.{kind}")
            };
            help(cx.text(&words), cx)
        });
        let rule = several.then(|| {
            let all = text(&self.design, &format!("{place}/mode")) == "all";
            let words = match all {
                true => "approvals.author.all",
                false => "approvals.author.any_one",
            };
            help(cx.text(words), cx)
        });
        let one_of = |this: &Self,
                      name: &str,
                      none: &str,
                      all: Vec<(String, SharedString)>,
                      cx: &Context<Self>| {
            let to = format!("{path}/{name}");
            let now = text(&target, &format!("/{name}")).to_owned();
            let choices = std::iter::once((String::new(), cx.text(none)))
                .chain(all)
                .collect();
            let act = move |this: &mut Self, chosen: String, cx: &mut Context<Self>| {
                this.change(cx, |design| {
                    edit::put(design, &to, (!chosen.is_empty()).then(|| chosen.into()))
                });
            };
            this.choice(format!("at {path}/{name}"), &now, choices, act, cx)
        };
        let settings = match kind.as_str() {
            "users" => {
                let place = format!("{path}/userIds");
                let hint = cx.text("approvals.detail.pickApproverPlaceholder");
                let people = self.people(&place, hint, window, cx);
                let nobody = list(&self.design, &place).is_empty();
                let nobody = nobody.then(|| wrong(cx.text("approvals.designer.chooseUser"), cx));
                Some(column().gap(px(8.)).child(people).children(nobody))
            }
            "department_heads" => {
                let place = format!("{path}/departmentIds");
                let asks = Asks {
                    label: cx.text("approvals.target.department_heads"),
                    several: true,
                    least_heads: 2,
                    ..Default::default()
                };
                let (chosen, to) = (ids(&self.design, &place), place.clone());
                let act = move |this: &mut Self, ids: Vec<String>, cx: &mut Context<Self>| {
                    this.put(&to, ids, cx)
                };
                Some(
                    column()
                        .gap(px(8.))
                        .child(self.department(&place, chosen, asks, act, cx))
                        .child(quiet(cx.text("approvals.setup.departments"), cx)),
                )
            }
            "department_head" => {
                let place = format!("{path}/departmentId");
                let asks = Asks {
                    label: cx.text("approvals.target.department_head"),
                    empty: Some(cx.text("approvals.author.requesterDept")),
                    least_heads: 1,
                    ..Default::default()
                };
                let chosen = Some(text(&target, "/departmentId").to_owned());
                let chosen = chosen.filter(|id| !id.is_empty()).into_iter().collect();
                let to = place.clone();
                let act = move |this: &mut Self, ids: Vec<String>, cx: &mut Context<Self>| {
                    let id = ids.into_iter().next().map(Value::from);
                    this.change(cx, |design| edit::put(design, &to, id));
                };
                Some(self.department(&place, chosen, asks, act, cx))
            }
            "group" => Some(one_of(
                self,
                "groupId",
                "approvals.designer.pickGroup",
                self.group_names(),
                cx,
            )),
            "role" => {
                let none = "approvals.author.noRole";
                let role = one_of(self, "roleId", none, self.role_names(), cx);
                Some(field(cx.text("approvals.designer.orgRole"), role, cx))
            }
            "manager_chain" => Some(self.draw_stop(&format!("{path}/stopRule"), window, cx)),
            "amount" => Some(self.draw_limits(place, window, cx)),
            _ => None,
        };
        let line = row()
            .flex_wrap()
            .items_start()
            .gap(px(10.))
            .children(label)
            .children(who)
            .children(mode)
            .children(level);
        column()
            .gap(px(10.))
            .children((self.advanced || several).then_some(line))
            .children(what)
            .children(rule)
            .children(settings)
    }
    fn draw_stop(&mut self, path: &str, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let rule = self.design.pointer(path).cloned().unwrap_or_default();
        let kind = text(&rule, "/kind").to_owned();
        let kinds = ["levels", "until_title_or_role", "until_department_level"];
        let kinds = kinds.map(|kind| {
            (
                kind.to_string(),
                cx.text(&format!("approvals.stopRule.{kind}")),
            )
        });
        let to = path.to_owned();
        let act = move |this: &mut Self, kind: String, cx: &mut Context<Self>| {
            this.put(&to, stop(&kind), cx);
        };
        let button = self.choice(format!("at {path}/kind"), &kind, kinds.into(), act, cx);
        let mut number = |name: &str, word: &str, hint: &'static str, cx: &mut Context<Self>| {
            let line = self.line(&format!("{path}/{name}"), Kind::Number, hint, window, cx);
            let line = field(cx.text(word), line, cx).flex_none().w(px(140.));
            row().child(line)
        };
        let detail = match kind.as_str() {
            "levels" => number("maxLevels", "approvals.designer.maxLevels", "2", cx),
            "until_department_level" => number("targetDepth", "approvals.author.depth", "1", cx),
            _ => {
                let title = self.line(&format!("{path}/title"), Kind::Text, "", window, cx);
                let role = text(&rule, "/roleId").to_owned();
                let none = (String::new(), cx.text("approvals.author.noRole"));
                let to = format!("{path}/roleId");
                let act = move |this: &mut Self, chosen: String, cx: &mut Context<Self>| {
                    this.change(cx, |design| {
                        edit::put(design, &to, (!chosen.is_empty()).then(|| chosen.into()))
                    });
                };
                let role = self.choice(
                    format!("at {path}/roleId"),
                    &role,
                    std::iter::once(none).chain(self.role_names()).collect(),
                    act,
                    cx,
                );
                let place = format!("{path}/untilDepartmentHead");
                let head = self.tick(
                    &place,
                    cx.text("approvals.author.headStop"),
                    is_on(&rule, "/untilDepartmentHead"),
                    cx,
                );
                column()
                    .gap(px(10.))
                    .child(
                        row()
                            .flex_wrap()
                            .items_start()
                            .gap(px(10.))
                            .child(share(
                                1.,
                                field(cx.text("approvals.author.title"), title, cx),
                            ))
                            .child(share(
                                1.,
                                field(cx.text("approvals.designer.orgRole"), role, cx),
                            )),
                    )
                    .child(head)
            }
        };
        column()
            .gap(px(10.))
            .child(field(cx.text("approvals.designer.stopRule"), button, cx))
            .child(help(cx.text(&format!("approvals.author.{kind}")), cx))
            .child(detail)
    }
}
