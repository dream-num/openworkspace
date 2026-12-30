//! DeepSeek Harness names a step by its tool alone, says of each that it is of no kind, and asks with nothing but the
//! number of the step. This puts what it said into the places that the protocol has for it, so that a person sees the
//! command or the file before they say yes.

use serde_json::{Value, json};
use std::{collections::HashMap, path::Path};

/// The steps that did not end yet, as they are told here.
#[derive(Default)]
pub struct Steps(HashMap<String, Value>);

impl Steps {
    pub fn told(&mut self, update: &Value, folder: &Path) -> Value {
        let id = update["toolCallId"].as_str().unwrap_or_default();
        let mut told = update.clone();
        if update["sessionUpdate"] == "tool_call" {
            place(&mut told, folder);
            self.0.insert(id.into(), told.clone());
        } else if ["completed", "failed"]
            .map(Some)
            .contains(&update["status"].as_str())
            && let Some(began) = self.0.remove(id)
            && update["status"] == "completed"
        {
            let said = update["content"][0]["content"]["text"].as_str();
            match began["kind"].as_str() {
                Some("execute") if said.is_some_and(failed) => told["status"] = "failed".into(),
                // It answers with where the file is. What changed in it is known from the beginning.
                Some("edit") => told["content"] = began["content"].clone(),
                _ => {}
            }
        }
        told
    }

    /// A question with what its step said where it began.
    pub fn asked(&self, params: &Value) -> Value {
        let mut asked = params.clone();
        let call = &mut asked["toolCall"];
        let began = call["toolCallId"].as_str().and_then(|id| self.0.get(id));
        for name in ["title", "kind", "rawInput", "locations", "content"] {
            if let Some(began) = began
                && call[name].is_null()
                && !began[name].is_null()
            {
                call[name] = began[name].clone();
            }
        }
        asked
    }
}

/// What a step does, by the name of its tool. The tools of a server have the server's name before theirs, so that none
/// of them is taken for one of these.
fn place(step: &mut Value, folder: &Path) {
    let input = step["rawInput"].clone();
    let name = step["title"].as_str().unwrap_or_default().to_owned();
    let words = |of: &str| input[of].as_str();
    let (kind, title) = match &*name {
        "bash" | "pwsh" => ("execute", None),
        "write" | "edit" => ("edit", None),
        "read" | "read_image" => ("read", None),
        "glob" | "grep" => (
            "search",
            words("pattern").map(|what| format!("{name} {what}")),
        ),
        "web_fetch" => ("fetch", words("url").map(str::to_owned)),
        "web_search" => ("fetch", words("query").map(str::to_owned)),
        _ => return,
    };
    step["kind"] = kind.into();
    if let Some(title) = title {
        step["title"] = title.into();
    }
    if let Some(path) = words("file_path") {
        let path = folder.join(path);
        step["locations"] = json!([{ "path": path }]);
        let (before, after) = match &*name {
            "write" => (None, words("content")),
            _ => (words("old_string"), words("new_string")),
        };
        if kind == "edit" && (before.is_some() || after.is_some()) {
            step["content"] =
                json!([{ "type": "diff", "path": path, "oldText": before, "newText": after }]);
        }
    }
}

/// Whether a command ended with an error, which it says in its last line and counts as completed.
fn failed(said: &str) -> bool {
    let last = said.trim_end().lines().last().unwrap_or_default();
    let code = last.strip_prefix("[exit code: ");
    code.and_then(|code| code.strip_suffix(']'))
        .is_some_and(|code| code != "0")
}
