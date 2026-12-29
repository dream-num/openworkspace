//! What requests would go through if a suggested approval route were taken: who decides under which conditions, tried
//! on an example of each. The page's is `modules/models/client/ApprovalPreview.tsx`.

use crate::rows::{caption, more, way};
use gpui::{AnyElement, App, Div, IntoElement, SharedString, Window, div, prelude::*, px};
use ows_ui::{
    MEDIUM, Paints, Sides, Words,
    parts::{column, row, symbol},
    texts::grouped,
    who::{self, Card},
};
use serde_json::Value;

/// The number a band has that ends nowhere, as the page writes it.
const NO_END: f64 = 9_007_199_254_740_991.;

/// The names of the fields that a route asks about, by their ids.
pub type Names = Vec<(String, String)>;

/// The template and the version whose fields name what the route asks about.
pub fn template(draft: &Value) -> Option<(String, i64)> {
    let id = draft["approvalRoute"]["templateId"].as_str()?;
    let version = draft["preview"]["templateVersion"].as_i64()?;
    Some((id.to_owned(), version))
}
/// The names in that version. Newer drafts of the template may mean something else by the same field.
pub fn names(versions: &[Value], (id, version): &(String, i64)) -> Names {
    let mine = versions.iter().find(|one| {
        one["versionNumber"].as_i64() == Some(*version) && one["templateId"] == id.as_str()
    });
    let fields = mine.and_then(|one| one["formSchema"]["fields"].as_array());
    let named = |field: &Value| {
        let label = field["label"].as_str().filter(|label| !label.is_empty())?;
        Some((field["id"].as_str()?.to_owned(), label.to_owned()))
    };
    fields.into_iter().flatten().filter_map(named).collect()
}
fn name<'a>(names: &'a Names, field: &'a str) -> &'a str {
    let known = names.iter().find(|(id, _)| id == field);
    known.map_or(field, |(_, label)| label)
}

fn number(value: f64) -> String {
    if value.fract() == 0. && value.abs() < NO_END {
        return grouped(value as i64);
    }
    // What stands after the point is not grouped.
    let whole = grouped(value.trunc() as i64);
    let text = value.abs().to_string();
    match text.split_once('.') {
        Some((_, rest)) => format!("{whole}.{rest}"),
        None => whole,
    }
}
/// When this part of the route holds: what the form says, and between which amounts.
fn conditions(route: &Value, at: usize, names: &Names) -> Vec<String> {
    let band = &route["bands"][at];
    let when = band["when"].as_object().into_iter().flatten();
    let mut rows: Vec<_> = when
        .map(|(field, value)| format!("{} = {}", name(names, field), plain(value)))
        .collect();
    let field = name(names, route["field"].as_str().unwrap_or_default());
    let end = |band: &Value| band["upper"].as_f64().filter(|upper| *upper < NO_END);
    if let Some(lower) = at.checked_sub(1).and_then(|at| end(&route["bands"][at])) {
        rows.push(format!("{field} > {}", number(lower)));
    }
    if let Some(upper) = end(band) {
        rows.push(format!("{field} \u{2264} {}", number(upper)));
    }
    rows
}
fn plain(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        other => other.to_string(),
    }
}

/// The press that turns what unfolds.
pub type Turn = Box<dyn Fn(&mut Window, &mut App)>;

/// What unfolds in it, by name: whether it is open, and the press that turns it.
pub trait Folds {
    fn is_open(&self, name: &str) -> bool;
    fn turn(&self, name: String) -> Turn;
}

pub fn draw(draft: &Value, names: &Names, folds: &impl Folds, cx: &App) -> Div {
    let paint = cx.paint();
    let preview = &draft["preview"];
    let cases = preview["cases"].as_array().map(Vec::as_slice);
    let cases = cases.unwrap_or_default();
    if cases.is_empty() {
        return column().child(caution(cx.text("agents.assets.review"), cx));
    }
    let head = row()
        .items_baseline()
        .gap(px(8.))
        .mt(px(2.))
        .mb(px(10.))
        .child(
            div()
                .font_weight(MEDIUM)
                .says(cx.text("agents.assets.preview")),
        )
        .children(
            preview["templateVersion"]
                .as_i64()
                .map(|version| caption(format!("v{version}"), cx)),
        );
    let routes = cases.iter().enumerate().map(|(at, case)| {
        let words = conditions(&draft["approvalRoute"], at, names);
        let called = words.join(", ");
        let words = row()
            .flex_1()
            .min_w_0()
            .flex_wrap()
            .gap_x(px(8.))
            .children(words.into_iter().map(|line| div().says(line)));
        let fold = format!("route {at}");
        let example = folds.is_open(&fold).then(|| {
            let values = case["formValues"].as_object().into_iter().flatten();
            let values =
                values.map(|(field, value)| format!("{} = {}", name(names, field), plain(value)));
            column()
                .ps(px(24.))
                .child(caption(cx.text("agents.assets.example"), cx))
                .children(values.map(|line| div().says(line)))
        });
        column()
            .w_full()
            .gap(px(6.))
            .py(px(10.))
            .when(at > 0, |route| {
                route.border_t_1().border_color(paint.outline_variant)
            })
            .child(more(
                fold.clone(),
                called,
                words,
                example,
                folds.turn(fold),
                cx,
            ))
            .child(path(case, at, cx))
    });
    let checked = preview["policyCheck"]["beforeEverySubmission"] == true;
    let guard = row()
        .items_start()
        .gap(px(10.))
        .my(px(12.))
        .child(
            symbol("admin_panel_settings")
                .flex_none()
                .size(px(20.))
                .text_color(paint.success),
        )
        .child(
            column()
                .flex_1()
                .min_w_0()
                .child(caption(cx.text("agents.assets.effects"), cx))
                .children(checked.then(|| caption(cx.text("agents.assets.guard"), cx))),
        );
    column()
        .child(head)
        .child(column().w_full().children(routes))
        .child(guard)
        .children(evidence(draft, folds, cx))
}

/// Something to look at before the rest is believed.
fn caution(words: impl Into<SharedString>, cx: &App) -> AnyElement {
    let paint = cx.paint();
    div()
        .px(px(12.))
        .py(px(8.))
        .rounded(px(8.))
        .bg(paint.warning_container)
        .text_color(paint.on_warning_container)
        .says(words.into())
        .into_any_element()
}

/// Who decides, one step after the other, who gets a copy, and what the workspace warns of.
fn path(case: &Value, route: usize, cx: &App) -> Div {
    let paint = cx.paint();
    let several = |people: Div| {
        people
            .px(px(8.))
            .py(px(4.))
            .rounded(px(8.))
            .bg(paint.surface_container_low)
    };
    let chips = |people: &Value, group: String| -> Vec<AnyElement> {
        let people = people.as_array().into_iter().flatten().enumerate();
        people
            .map(|(at, one)| {
                let text = |key: &str| one[key].as_str().unwrap_or_default().to_owned();
                let card = Card::person(text("userId"), text("name"));
                let id = SharedString::from(format!("{group} {at}"));
                who::chip(id, card, 24., cx).into_any_element()
            })
            .collect()
    };
    let group = || row().min_w_0().flex_wrap().gap(px(6.));
    let steps = case["steps"].as_array().into_iter().flatten().enumerate();
    let steps = steps.map(|(at, step)| {
        let people = chips(&step["reviewers"], format!("reviewer {route} {at}"));
        let count = people.len();
        let rule = (count > 1).then(|| {
            let rule = if step["mode"] == "all" {
                "agents.assets.all"
            } else {
                "agents.assets.any"
            };
            caption(cx.text(rule), cx)
        });
        let people = group().children(people).children(rule);
        let next = (at > 0).then(|| {
            symbol("arrow_right")
                .flex_none()
                .size(px(18.))
                .text_color(paint.on_surface_variant)
        });
        row()
            .min_w_0()
            .gap(px(6.))
            .children(next)
            .child(if count > 1 { several(people) } else { people })
    });
    let copies = chips(&case["copies"], format!("copy {route}"));
    let copies = (!copies.is_empty()).then(|| {
        // One person needs no ground to be seen as belonging to the word.
        let people = match copies.len() {
            1 => group(),
            _ => several(group()),
        };
        people.says(cx.text("agents.assets.cc")).children(copies)
    });
    let warnings = case["warnings"].as_array().into_iter().flatten();
    let warnings = warnings.filter_map(|text| Some(caution(text.as_str()?.to_owned(), cx)));
    group()
        .w_full()
        .children(steps)
        .children(copies)
        .children(warnings)
}

/// The requests that the route was learned from.
fn evidence(draft: &Value, folds: &impl Folds, cx: &App) -> Option<Div> {
    let from = draft["evidence"]
        .as_array()
        .filter(|from| !from.is_empty())?;
    let words = cx.text_with("agents.assets.evidence", &[("count", from.len().into())]);
    let fold = "evidence".to_owned();
    let held = folds.is_open(&fold).then(|| {
        let links = from.iter().enumerate().filter_map(|(at, request)| {
            let to = format!("#/approvals/{}", request.as_str()?);
            let words = cx.text_with("agents.assets.request", &[("number", (at + 1).into())]);
            let sign = symbol("open_in_new").flex_none().size(px(16.));
            let link = row()
                .min_h(px(32.))
                .gap(px(4.))
                .child(way(format!("request {at}"), words, to, cx))
                .child(sign.text_color(cx.paint().primary));
            Some(link)
        });
        row().flex_wrap().gap(px(8.)).children(links)
    });
    let more = more(
        fold.clone(),
        words.clone(),
        words,
        held,
        folds.turn(fold),
        cx,
    );
    Some(more.relative())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_route_says_between_which_amounts_it_holds() {
        let route = json!({
            "field": "amount",
            "bands": [
                { "upper": 5000, "when": { "kind": "Travel" } },
                { "upper": 20000.5 },
                { "upper": 9_007_199_254_740_991_i64 },
            ],
        });
        let names = vec![("amount".to_owned(), "Amount".to_owned())];
        let at = |at| conditions(&route, at, &names);
        assert_eq!(at(0), ["kind = Travel", "Amount \u{2264} 5,000"]);
        assert_eq!(at(1), ["Amount > 5,000", "Amount \u{2264} 20,000.5"]);
        assert_eq!(at(2), ["Amount > 20,000.5"]);
    }

    #[test]
    fn fields_are_named_by_the_version_that_was_tried() {
        let draft = json!({
            "approvalRoute": { "templateId": "t1" },
            "preview": { "templateVersion": 3 },
        });
        let which = template(&draft).unwrap();
        let version = |number: i64, label: &str| {
            json!({
                "templateId": "t1",
                "versionNumber": number,
                "formSchema": { "fields": [{ "id": "f", "label": label }] },
            })
        };
        let versions = [version(4, "Newer"), version(3, "Amount")];
        assert_eq!(name(&names(&versions, &which), "f"), "Amount");
        assert_eq!(name(&names(&versions[..1], &which), "f"), "f");
        assert_eq!(template(&json!({ "approvalRoute": {} })), None);
    }
}
