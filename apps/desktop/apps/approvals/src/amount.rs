//! What a step that decides by amount goes by, after the rules of `platform/core/src/approvals.ts`: which field holds
//! the amount, what a sample of it looks like, and what an amount is in another currency.

use crate::{
    designer::asks_for_money,
    edit::{self, list, text},
    model::{Schema, Template},
};
use ows_api::Value;
use serde_json::json;

const CHOSEN: &str = "/formSchema/amountFieldId";

/// The rule of a step that goes on until somebody's limit covers the amount.
pub fn rule(target: &Value) -> Option<Value> {
    let kind = text(target, "/kind");
    if !matches!(kind, "manager_chain" | "role") {
        return None;
    }
    if text(target, "/stopRule/kind") == "until_approval_limit" {
        return Some(target["stopRule"].clone());
    }
    // What templates of an earlier version say.
    (kind == "role" && edit::is_on(target, "/walkUntilLimit")).then(|| {
        json!({ "kind": "until_approval_limit", "source": "role_holders", "roleId": target["roleId"] })
    })
}
/// What such a step begins with.
pub fn target() -> Value {
    json!({ "kind": "manager_chain", "stopRule":
        { "kind": "until_approval_limit", "source": "manager_chain", "requireCoverage": true } })
}
pub fn by_role(rule: &Value) -> bool {
    text(rule, "/source") == "role_holders"
}
/// Whether several people may be asked at one step, so that it says how many of them have to agree.
pub fn asks_several(target: &Value) -> bool {
    rule(target).map_or_else(
        || {
            matches!(
                text(target, "/kind"),
                "users" | "department_heads" | "group" | "role"
            )
        },
        |rule| by_role(&rule),
    )
}

/// The fields an amount can come from. Lines that write their total into a field stand for it.
pub fn fields(form: &Value) -> Vec<Value> {
    let (all, chosen) = (list(form, "/fields"), text(form, "/amountFieldId"));
    let known = |id: &str| all.iter().any(|field| text(field, "/id") == id);
    all.iter()
        .filter_map(|field| match text(field, "/type") {
            "number" | "currency" => Some(field.clone()),
            "line_items" => {
                let total = text(field, "/totalFieldId");
                if total.is_empty() || text(field, "/id") == chosen {
                    return Some(field.clone());
                }
                (!known(total)).then(|| {
                    let mut field = field.clone();
                    field["id"] = total.into();
                    field
                })
            }
            _ => None,
        })
        .collect()
}
/// The one that is chosen, if it is still there.
pub fn field(form: &Value) -> Option<Value> {
    let chosen = text(form, "/amountFieldId");
    fields(form)
        .into_iter()
        .find(|field| text(field, "/id") == chosen)
}
/// The currency a limit on a template's requests starts in. Where people choose one it is the one new requests start in,
/// or the first they can choose without it. Where they cannot, it is the one every request is in, since a limit in
/// another would never hold.
pub fn currency_of(template: &Template) -> String {
    let form = &template.form_schema;
    let start = template.request_currency.as_deref().unwrap_or("USD");
    let (schema, asked) = (Schema::of(form), text(form, "/currencyFieldId"));
    let fields = schema.fields();
    let choice = fields.iter().find(|field| {
        let kind = field.r#type.as_str();
        field.id == asked && matches!(kind, "single_select" | "dropdown" | "multiple_choice")
    });
    if let Some(first) = choice.and_then(|field| field.options.first()) {
        let options = choice.iter().flat_map(|field| &field.options);
        let mut same = options.filter(|one| one.label.trim().eq_ignore_ascii_case(start));
        return same.next().unwrap_or(first).label.clone();
    }
    if !asked.is_empty() || !asks_for_money(form) {
        return start.to_owned();
    }
    let amount = fields
        .iter()
        .find(|field| Some(&field.id) == schema.amount_field_id.as_ref());
    let own = amount.and_then(|field| field.line_item_currency.clone());
    let own = own.or(schema.default_currency.clone());
    own.map(|code| code.trim().to_owned())
        .filter(|code| !code.is_empty())
        .unwrap_or_else(|| "USD".into())
}

/// Chooses the only field there is, for a step that needs one.
pub fn choose(design: &mut Value) {
    let form = &design["formSchema"];
    if let ([only], None) = (fields(form).as_slice(), field(form)) {
        edit::put(design, CHOSEN, Some(only["id"].clone()));
    }
}

/// The answers of a request over an amount, with everything else left out.
pub fn sample(form: &Value, amount: f64, currency: &str) -> Value {
    let id = text(form, "/amountFieldId");
    let mut values = json!({});
    let asked = text(form, "/currencyFieldId");
    if !currency.is_empty() && !asked.is_empty() {
        values[asked] = currency.into();
    }
    let lines = list(form, "/fields").iter().find(|field| {
        text(field, "/type") == "line_items"
            && (text(field, "/totalFieldId") == id || text(field, "/id") == id)
    });
    let Some(lines) = lines else {
        values[id] = json!(amount);
        return values;
    };
    let column = |names: &[&str], usual: &'static str| {
        let named = names
            .iter()
            .map(|name| text(lines, name))
            .find(|name| !name.is_empty());
        named.unwrap_or(usual).to_owned()
    };
    let mut line = json!({});
    line[column(&["/lineItemAmountColumn", "/sumColumnId"], "amount")] = json!(amount);
    line[column(&["/lineItemQuantityColumn"], "quantity")] = 1.into();
    line[column(&["/lineItemUnitPriceColumn"], "unitPrice")] = json!(amount);
    let columns = match list(lines, "/lineItemColumns") {
        [] => list(lines, "/columns"),
        columns => columns,
    };
    for one in columns {
        if edit::is_on(one, "/required") && text(one, "/type") == "text" {
            line[text(one, "/id")] = one["label"].clone();
        }
    }
    values[text(lines, "/id")] = json!({ "rows": [line] });
    values
}

/// An amount in another currency, by rates that say what one unit of each is worth. Nothing without them.
pub fn convert(amount: f64, from: &str, to: &str, rates: &Value) -> Option<f64> {
    if from == to {
        return Some(amount);
    }
    let rate = |code: &str| rates[code].as_f64().filter(|rate| *rate > 0.);
    Some(amount * rate(from)? / rate(to)?)
}

/// The amounts a route turns on: each limit, and one more than it. A limit is met in the currency of the rule.
pub fn thresholds<'a>(
    limits: impl Iterator<Item = &'a crate::model::Money>,
    rule: &Value,
    currency: &str,
) -> Vec<f64> {
    let rates = &rule["exchangeRates"];
    let unit = match text(rule, "/currency") {
        "" => currency,
        unit => unit,
    };
    let mut all: Vec<f64> = limits
        .filter_map(|limit| {
            let ceiling = convert(limit.amount, &limit.currency, unit, rates)?;
            convert(ceiling, unit, currency, rates)
        })
        .filter(|value| value.is_finite() && *value < 9_007_199_254_740_990.)
        .flat_map(|value| [value, value + 1.])
        .collect();
    all.sort_by(f64::total_cmp);
    all.dedup();
    all
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Money;

    #[test]
    fn a_step_by_amount_is_known_in_both_forms() {
        assert!(!by_role(&rule(&target()).unwrap()));
        let old = json!({ "kind": "role", "roleId": "lead", "walkUntilLimit": true });
        assert_eq!(rule(&old).unwrap()["roleId"], "lead");
        assert!(asks_several(&old) && !asks_several(&target()));
        assert!(rule(&json!({ "kind": "role", "roleId": "lead" })).is_none());
        let levels =
            json!({ "kind": "manager_chain", "stopRule": { "kind": "levels", "maxLevels": 2 } });
        assert!(rule(&levels).is_none());
    }

    #[test]
    fn lines_stand_for_the_total_they_write() {
        let form = json!({ "fields": [
            { "id": "title", "type": "short_text" },
            { "id": "items", "type": "line_items", "totalFieldId": "total" },
        ] });
        assert_eq!(fields(&form)[0]["id"], "total");
        let mut design = json!({ "formSchema": form });
        choose(&mut design);
        assert_eq!(design["formSchema"]["amountFieldId"], "total");
        // Where the total has a field of its own, that is the one.
        let list = design["formSchema"]["fields"].as_array_mut().unwrap();
        list.push(json!({ "id": "total", "type": "currency", "label": "Total" }));
        let all = fields(&design["formSchema"]);
        assert_eq!(all.len(), 1);
        assert_eq!(all[0]["label"], "Total");
        assert_eq!(field(&design["formSchema"]).unwrap()["label"], "Total");
        // Two of them are for the person to choose from.
        let mut two = json!({ "formSchema": { "fields": [
            { "id": "a", "type": "number" }, { "id": "b", "type": "currency" },
        ] } });
        choose(&mut two);
        assert!(two["formSchema"]["amountFieldId"].is_null());
    }

    #[test]
    fn a_sample_fills_in_the_line_that_makes_the_amount() {
        let plain = json!({ "amountFieldId": "cost", "currencyFieldId": "unit", "fields": [{ "id": "cost", "type": "currency" }] });
        assert_eq!(
            sample(&plain, 12., "EUR"),
            json!({ "cost": 12., "unit": "EUR" })
        );
        assert_eq!(sample(&plain, 12., ""), json!({ "cost": 12. }));
        let lines = json!({ "amountFieldId": "total", "fields": [{ "id": "items", "type": "line_items", "totalFieldId": "total",
            "sumColumnId": "subtotal", "columns": [
                { "id": "title", "label": "Item", "type": "text", "required": true }, { "id": "subtotal", "type": "currency", "required": true },
            ] }] });
        let line = json!({ "subtotal": 12., "quantity": 1, "unitPrice": 12., "title": "Item" });
        assert_eq!(
            sample(&lines, 12., ""),
            json!({ "items": { "rows": [line] } })
        );
    }

    #[test]
    fn a_route_turns_on_each_limit_and_one_more() {
        let limits = [
            Money {
                amount: 10_000.,
                currency: "USD".into(),
            },
            Money {
                amount: 7_000.,
                currency: "CNY".into(),
            },
        ];
        let rule = json!({ "currency": "USD", "exchangeRates": { "USD": 1, "CNY": 0.125 } });
        assert_eq!(
            thresholds(limits.iter(), &rule, "USD"),
            [875., 876., 10_000., 10_001.]
        );
        // Without a rate a limit in another currency says nothing.
        assert_eq!(
            thresholds(limits.iter(), &json!({}), "USD"),
            [10_000., 10_001.]
        );
    }
}
