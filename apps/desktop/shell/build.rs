//! Takes the page's words of the help centre, of Drive's quick guide and of a person's first steps, so that both
//! clients say the same and nothing is written twice. What only this client says is in `texts/`, and stands before the
//! page's.

use serde_json::{Map, Value};
use std::{collections::BTreeMap, env, fs, path::Path};

const ROOT: &str = "../../..";
/// All texts whose ids begin so there, and how they begin here.
const WHOLE: [(&str, &str); 2] = [
    ("workspace.help.", "shell.help."),
    ("workspace.onboarding.", "shell.first."),
];
/// Single ones of other parts of the page.
const SOME: [(&str, &str); 21] = [
    ("drive.quickGuide", "shell.help.quick"),
    ("workspace.search", "shell.help.quick.search"),
    ("workspace.whereFilesAreSaved", "shell.help.quick.saved"),
    ("workspace.place.server.note", "shell.help.quick.savedLead"),
    ("workspace.editorDocumentation", "shell.help.quick.editors"),
    ("workspace.oK", "shell.help.quick.close"),
    ("workspace.setup.progress", "shell.help.progress"),
    ("workspace.setup.state.done", "shell.first.isDone"),
    ("workspace.setup.state.todo", "shell.first.isOpen"),
    ("workspace.setup.later", "shell.first.later"),
    ("workspace.account.enterWorkspace", "shell.first.enter"),
    (
        "workspace.account.organizationSkills",
        "shell.first.organizationSkills",
    ),
    ("copilot.agent.title", "shell.first.agent"),
    (
        "copilot.setup.preferences.proactiveTitle",
        "shell.first.ownWork",
    ),
    (
        "copilot.setup.preferences.proactiveDesc",
        "shell.first.ownWorkLead",
    ),
    ("copilot.setup.preferences.skills", "shell.first.skills"),
    (
        "copilot.setup.preferences.skillsDesc",
        "shell.first.skillsHint",
    ),
    ("copilot.setup.agent.title", "shell.first.agentTitle"),
    ("copilot.setup.agent.description", "shell.first.agentLead"),
    ("copilot.setup.workSkills.title", "shell.first.skillsTitle"),
    (
        "copilot.setup.workSkills.description",
        "shell.first.skillsLead",
    ),
];

fn read(path: &str) -> String {
    let path = format!("{ROOT}/{path}");
    println!("cargo:rerun-if-changed={path}");
    let text = fs::read_to_string(&path).unwrap_or_else(|error| panic!("{path}: {error}"));
    // A checkout on Windows ends its lines with two marks, and what follows looks for one.
    text.replace("\r\n", "\n")
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    const SHARED: &str = "platform/client-core/src/i18n";
    const MODULES: [&str; 2] = ["modules/copilot/client", "modules/drive/client"];
    let of = |shared: &str, own: &str| {
        let modules = MODULES.iter().map(|module| format!("{module}/{own}"));
        let all = [format!("{SHARED}/{shared}")].into_iter().chain(modules);
        all.collect::<Vec<_>>()
    };
    words("en", &of("messages.ts", "messages.ts"));
    words("zh-CN", &of("zh-CN.ts", "messages.zh-CN.ts"));
}

fn words(language: &str, catalogs: &[String]) {
    let page: BTreeMap<_, _> = catalogs
        .iter()
        .flat_map(|one| entries(&read(one)))
        .collect();
    let mut words = Map::new();
    // The client says the familiar "you" everywhere.
    let mut say = |id: String, text: &str| {
        words.insert(id, text.replace('\u{60a8}', "\u{4f60}").into());
    };
    for (id, text) in &page {
        for (begins, own) in WHOLE {
            if let Some(rest) = id.strip_prefix(begins) {
                say(format!("{own}{rest}"), text);
            }
        }
    }
    for (id, own) in SOME {
        let text = page.get(id);
        let text = text.unwrap_or_else(|| panic!("{language} has no {id}"));
        say(own.to_owned(), text);
    }
    println!("cargo:rerun-if-changed=texts/{language}.json");
    let own = fs::read_to_string(format!("texts/{language}.json")).unwrap();
    let own: Map<String, Value> = serde_json::from_str(&own).unwrap();
    words.extend(own);
    let out = Path::new(&env::var("OUT_DIR").unwrap()).join(format!("{language}.json"));
    fs::write(out, Value::Object(words).to_string()).unwrap();
}

/// `"id": "text",`, the text on the same line or the next, as every catalog is written.
fn entries(source: &str) -> Vec<(String, String)> {
    let mut words = vec![];
    let mut rest = source;
    while let Some(at) = rest.find("\n  \"") {
        rest = &rest[at + 3..];
        let mut id = serde_json::Deserializer::from_str(rest).into_iter::<String>();
        let Some(Ok(key)) = id.next() else {
            continue;
        };
        let after = rest[id.byte_offset()..].trim_start();
        let Some(after) = after.strip_prefix(':').map(str::trim_start) else {
            continue;
        };
        let mut text = serde_json::Deserializer::from_str(after).into_iter::<String>();
        if let Some(Ok(text)) = text.next() {
            words.push((key, text));
        }
    }
    words
}
