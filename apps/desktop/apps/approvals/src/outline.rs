//! A route in words: who decides at each step, and under which condition another way is taken.

use crate::{
    amount,
    chain::who_is,
    edit::{is_on, list, text},
    tools::Names,
};
use gpui::{App, Div, FontWeight, SharedString, div, prelude::*, px};
use ows_api::Value;
use ows_ui::{
    Paints, Sides, Words,
    parts::{column, quiet, row},
};

/// A condition as a person says it.
pub fn condition_words(one: &Value, fields: &[Value], cx: &App) -> SharedString {
    let kind = text(one, "/kind");
    let inside = |all: Vec<SharedString>| {
        format!(
            "{} ({})",
            cx.text(&format!("approvals.routing.{kind}")),
            all.join(" \u{b7} ")
        )
    };
    match kind {
        "not" => inside(vec![condition_words(&one["condition"], fields, cx)]).into(),
        "and" | "or" => inside(
            list(one, "/conditions")
                .iter()
                .map(|one| condition_words(one, fields, cx))
                .collect(),
        )
        .into(),
        _ => {
            let id = text(one, "/field");
            let label = fields
                .iter()
                .find(|field| text(field, "/id") == id)
                .map_or(id, |field| text(field, "/label"));
            let how = cx.text(&format!("approvals.routing.{}", text(one, "/op")));
            let value = match &one["value"] {
                Value::Null => String::new(),
                Value::String(text) => text.clone(),
                Value::Array(all) => all
                    .iter()
                    .filter_map(Value::as_str)
                    .collect::<Vec<_>>()
                    .join(", "),
                other => other.to_string(),
            };
            cx.text_with(
                "approvals.author.match",
                &[
                    ("field", label.into()),
                    ("op", how.as_ref().into()),
                    ("value", value.as_str().into()),
                ],
            )
        }
    }
}

/// The whole route in words, a card for each step, set in where a condition leads another way.
pub fn draw(nodes: &[Value], form: &Value, names: &Names, cx: &App) -> Div {
    draw_steps(nodes, form, names, false, cx)
}
fn draw_steps(nodes: &[Value], form: &Value, names: &Names, inside: bool, cx: &App) -> Div {
    let paint = cx.paint();
    let steps = nodes.iter().enumerate().map(|(at, node)| {
        let number = div()
            .flex_none()
            .w(px(if inside { 30. } else { 24. }))
            .pe(px(4.))
            .py(px(12.))
            .text_end()
            .child(format!("{}.", at + 1));
        let card = column()
            .flex_1()
            .min_w_0()
            .p(px(12.))
            .rounded(px(8.))
            .bg(if inside {
                paint.surface_tonal
            } else {
                paint.surface
            });
        let card = if text(node, "/kind") == "branch" {
            draw_branch(card, node, form, names, cx)
        } else {
            draw_step(card, node, form, names, cx)
        };
        row().items_start().child(number).child(card)
    });
    column()
        .gap(px(8.))
        .text_size(px(16.))
        .line_height(px(20.))
        .when(inside, |list| {
            list.my(px(8.))
                .border_s(px(2.))
                .border_color(paint.primary_container)
        })
        .children(steps)
}
fn head(label: impl Into<SharedString>) -> Div {
    div()
        .mb(px(2.))
        .font_weight(FontWeight::BOLD)
        .says(label.into())
}
fn small(words: impl Into<SharedString>, cx: &App) -> Div {
    quiet(words, cx).text_size(px(13.)).line_height(px(17.))
}
fn draw_branch(card: Div, node: &Value, form: &Value, names: &Names, cx: &App) -> Div {
    let label = match text(node, "/label") {
        "" => cx.text("approvals.designer.branchTitle"),
        label => label.to_owned().into(),
    };
    let fields = list(form, "/fields");
    let branches = list(node, "/branches").iter().map(|branch| {
        let steps = list(branch, "/steps");
        column()
            .child(small(condition_words(&branch["when"], fields, cx), cx))
            .children((!steps.is_empty()).then(|| draw_steps(steps, form, names, true, cx)))
    });
    let rest = list(node, "/defaultSteps");
    let otherwise = cx.text("approvals.routing.otherwise");
    let otherwise = match rest.is_empty() {
        true => format!("{otherwise} \u{b7} {}", cx.text("approvals.routing.skip")),
        false => otherwise.to_string(),
    };
    card.child(head(label))
        .children(branches)
        .child(small(otherwise, cx))
        .children((!rest.is_empty()).then(|| draw_steps(rest, form, names, true, cx)))
}
fn draw_step(card: Div, node: &Value, form: &Value, names: &Names, cx: &App) -> Div {
    let target = &node["target"];
    let (kind, rule) = (text(target, "/kind"), amount::rule(target));
    let what = match rule {
        Some(_) => cx.text("approvals.target.amount"),
        None => cx.text(&format!("approvals.target.{kind}")),
    };
    let mode = cx.text(match text(node, "/mode") {
        "all" => "approvals.mode.all",
        _ => "approvals.mode.any_one",
    });
    let card = card
        .child(head(text(node, "/label").to_owned()))
        .child(small(format!("{what} \u{b7} {mode}"), cx));
    if let Some(rule) = rule {
        let words = amount_words(&rule, form, names, cx);
        return card.children(words.into_iter().map(|words| small(words, cx)));
    }
    if kind == "users" {
        let about = names.about.read(cx);
        let ids = list(target, "/userIds").iter().filter_map(Value::as_str);
        let people = ids.map(|id| {
            let name = about.person(id).map_or(id, String::as_str);
            who_is(id, name, 24., cx)
        });
        return card.child(row().flex_wrap().gap(px(10.)).children(people));
    }
    let stop = (kind == "manager_chain").then(|| stop_words(&target["stopRule"], names, cx));
    card.children(target_words(target, names, cx).map(|words| div().says(words)))
        .children(stop.map(|words| small(words, cx)))
}
/// What there is to say of whom a step goes to, besides the kind.
fn target_words(target: &Value, names: &Names, cx: &App) -> Option<String> {
    let department = |id: &str| {
        let known = names.departments.iter().find(|(known, _)| known == id);
        known.map_or_else(
            || cx.text("approvals.routing.fieldMissing").to_string(),
            |(_, name)| name.to_string(),
        )
    };
    match text(target, "/kind") {
        "department_heads" => {
            let all = list(target, "/departmentIds").iter();
            let all: Vec<_> = all.filter_map(Value::as_str).map(department).collect();
            (!all.is_empty()).then(|| all.join(" \u{b7} "))
        }
        "department_head" => Some(match text(target, "/departmentId") {
            "" => cx.text("approvals.author.requesterDept").to_string(),
            id => department(id),
        }),
        "role" => names.role(text(target, "/roleId")),
        "group" => {
            let id = text(target, "/groupId");
            let group = names.groups.iter().find(|group| group.id == id);
            group.map(|group| group.name.clone())
        }
        "manager" => {
            let level = target["level"].as_i64().unwrap_or(1).max(1);
            let words = cx.text_with("approvals.author.level", &[("level", level.into())]);
            Some(words.to_string())
        }
        _ => None,
    }
}
/// A step by amount: who comes after the managers, with whom it begins and which field it goes by.
fn amount_words(rule: &Value, form: &Value, names: &Names, cx: &App) -> Vec<String> {
    let by_role = amount::by_role(rule);
    let begins = cx.text(if by_role {
        "approvals.limits.byRole"
    } else {
        "approvals.target.manager"
    });
    let field = amount::field(form).map_or_else(
        || text(form, "/amountFieldId").to_owned(),
        |field| text(&field, "/label").to_owned(),
    );
    let after = (!by_role).then(|| {
        let who = match text(rule, "/fallbackRoleId") {
            "" if is_on(rule, "/requireCoverage") => cx.text("approvals.limits.stop").to_string(),
            "" => cx.text("approvals.limits.legacy").to_string(),
            id => names.role(id).unwrap_or_default(),
        };
        format!("{} \u{b7} {who}", cx.text("approvals.limits.fallback"))
    });
    let begins = format!("{begins} \u{b7} {field}");
    after.into_iter().chain([begins]).collect()
}
fn stop_words(rule: &Value, names: &Names, cx: &App) -> String {
    let kind = text(rule, "/kind");
    let detail = match kind {
        "levels" => rule["maxLevels"].to_string(),
        "until_department_level" => rule["targetDepth"].to_string(),
        _ => match text(rule, "/title") {
            "" => names.role(text(rule, "/roleId")).unwrap_or_default(),
            title => title.to_owned(),
        },
    };
    let words = cx.text(&format!("approvals.author.{kind}"));
    format!("{words} {detail}").trim().to_owned()
}
