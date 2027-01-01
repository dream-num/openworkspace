//! The part of the catalog supplied by a service, and the event templates shared with the page.
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::LazyLock;

#[derive(Deserialize)]
pub struct Preset {
    pub id: String,
    pub label: String,
    pub schema: Value,
}
pub static GITHUB: LazyLock<Vec<Preset>> = LazyLock::new(|| {
    serde_json::from_str(include_str!(
        "../../../../../../modules/automation/client/github-events.json"
    ))
    .expect("the page's GitHub event schemas")
});

impl Preset {
    pub fn start(&self, definition: &mut Value) {
        use crate::model::schedule::{Start, choose};
        choose(definition, Start::Webhook, None, "UTC");
        definition["document"]["metadata"]["incomingWebhook"]["preset"] = json!(self.id);
        definition["input"] = json!({"schema": {"format": "json", "document": self.schema}});
    }
}

pub fn operation_id(input: &Value) -> String {
    json!([input["connector"], input["connection"], input["operation"]]).to_string()
}

pub struct Operation {
    pub binding: Value,
    pub schema: Value,
}

impl Operation {
    pub fn of(item: &Value) -> Self {
        // A personal operation follows the runner. No authorization is part of the definition.
        let mut binding = json!({"connector": item["connector"], "operation": item["operation"]});
        if item["kind"] == "organization" {
            binding["connection"] = item["connection"].clone();
        }
        Self {
            binding,
            schema: item["input"].clone(),
        }
    }
}

pub struct Field {
    pub text: String,
    pub required: bool,
}

pub fn fields(schema: &Value) -> Vec<Field> {
    fn visit(node: &Value, prefix: &str, depth: usize, found: &mut Vec<Field>) {
        if depth > 3 || found.len() >= 100 {
            return;
        }
        if node["items"].is_object() {
            visit(&node["items"], &format!("{prefix}[]"), depth + 1, found);
        }
        let Some(properties) = node["properties"].as_object() else {
            return;
        };
        for (name, field) in properties {
            if found.len() >= 100 {
                break;
            }
            let path = if prefix.is_empty() {
                name.clone()
            } else {
                format!("{prefix}.{name}")
            };
            let required = node["required"]
                .as_array()
                .is_some_and(|items| items.iter().any(|v| v.as_str() == Some(name.as_str())));
            let mut parts = vec![path.clone()];
            for value in [
                &field["type"],
                &field["enum"],
                &field["const"],
                &field["description"],
            ] {
                match value {
                    Value::String(s) => parts.push(s.clone()),
                    Value::Array(items) => parts.extend(
                        items
                            .iter()
                            .filter(|item| !item.is_object() && !item.is_array())
                            .map(|item| {
                                item.as_str()
                                    .map_or_else(|| item.to_string(), str::to_owned)
                            }),
                    ),
                    Value::Bool(_) | Value::Number(_) => parts.push(value.to_string()),
                    _ => {}
                }
            }
            found.push(Field {
                text: parts.join(" · "),
                required,
            });
            visit(field, &path, depth + 1, found);
        }
    }
    let mut result = vec![];
    visit(schema, "", 0, &mut result);
    result
}

pub fn terms(schema: &Value) -> String {
    fields(schema)
        .into_iter()
        .map(|field| field.text)
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_a_shared_connection_is_pinned() {
        let mut item = json!({"connector":"one", "kind":"personal", "operation":"get", "connection":"private", "authorization":"fixture"});
        let own = Operation::of(&item);
        assert_eq!(own.binding, json!({"connector":"one","operation":"get"}));
        item["kind"] = json!("organization");
        item["connection"] = json!("account");
        assert_eq!(
            operation_id(&Operation::of(&item).binding),
            r#"["one","account","get"]"#
        );
    }
    #[test]
    fn event_fields_and_nested_parameters_are_searchable() {
        for preset in GITHUB.iter() {
            assert!(terms(&preset.schema).contains("repository.owner.login"));
        }
        let schema = json!({"properties":{"files":{"items":{"required":["path"],"properties":{"path":{"type":"string"}}}}}});
        assert!(
            fields(&schema)
                .iter()
                .any(|f| f.required && f.text.starts_with("files[].path"))
        );
    }
}
