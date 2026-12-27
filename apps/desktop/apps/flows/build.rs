//! Takes the words of the page's app from its catalogs, so that both say the same and nothing is written twice: the
//! app's own texts, and the names and descriptions of every capability, event and input of a step, which are thousands.
//! What only this client says is in `texts/`.

use serde_json::{Map, Value};
use std::{env, fs, path::Path};

const ROOT: &str = "../../../..";
const WORDS: [(&str, &[&str]); 4] = [
    ("words.en", &["modules/automation/client/messages.ts"]),
    (
        "words.zh-CN",
        &["modules/automation/client/messages.zh-CN.ts"],
    ),
    (
        "names.en",
        &[
            "modules/automation/client/events/messages.ts",
            "platform/client-core/src/i18n/actions/messages.ts",
        ],
    ),
    (
        "names.zh-CN",
        &[
            "modules/automation/client/events/messages.zh-CN.ts",
            "modules/automation/client/actions/messages.zh-CN.ts",
            "modules/automation/client/inputs/messages.zh-CN.ts",
            "platform/client-core/src/i18n/actions/messages.zh-CN.ts",
        ],
    ),
];

/// What the page says with the texts of every app: who a message goes to, and the names of what is done most.
const SHARED: [(&str, &str); 2] = [
    ("words.en", "platform/client-core/src/i18n/messages.ts"),
    ("words.zh-CN", "platform/client-core/src/i18n/zh-CN.ts"),
];
/// A module that is an app has the app's name on the page: its English one is in the app's manifest, `flows.module` has
/// the others. The module, the name, and where the Chinese one stands.
const APPS: [(&str, &str, &str, &str); 11] = [
    ("admin", "Admin", "admin", "admin.app.admin.name"),
    (
        "approvals",
        "Approval Center",
        "approvals",
        "approvals.app.approvals.name",
    ),
    ("automation", "Studio", "automation", "flows.app.flows.name"),
    ("files", "Drive", "drive", "drive.app.drive.name"),
    (
        "identity",
        "Permissions & approvals",
        "identity",
        "identity.app.agents.name",
    ),
    (
        "localization",
        "Settings",
        "localization",
        "localization.app.settings.name",
    ),
    ("media", "Images", "media", "images.app.media.name"),
    ("meet", "Meet", "meet", "meet.app.meet.name"),
    (
        "models",
        "What of my work was used for learning",
        "models",
        "models.app.my-learning.name",
    ),
    (
        "projects",
        "Projects",
        "projects",
        "projects.app.projects.name",
    ),
    (
        "workbench",
        "Workbench",
        "workbench",
        "workbench.app.workbench.name",
    ),
];
/// The apps of the office module, by the kind of file each opens.
const OFFICE: [(&str, &str); 6] = [
    ("doc", "Docs"),
    ("sheet", "Sheets"),
    ("base", "Smart Tables"),
    ("slide", "Slides"),
    ("board", "Whiteboard"),
    ("smartdoc", "Smart Docs"),
];
const RECIPIENTS: &str = "workspace.recipients.";
const PEOPLE: &str = "workspace.people.";
const CAPABILITY: &str = "flows.capability.";

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    for (name, files) in WORDS {
        let mut words = Map::new();
        for file in files {
            words.extend(texts(file));
        }
        for (_, file) in SHARED.iter().filter(|(of, _)| *of == name) {
            let shared = texts(file).into_iter();
            let shared = shared.filter_map(|(id, text)| {
                if id.starts_with(CAPABILITY) {
                    return Some((id, text));
                }
                if let Some(id) = id.strip_prefix(PEOPLE) {
                    return Some((format!("flows.people.{id}"), text));
                }
                let id = id.strip_prefix(RECIPIENTS)?;
                Some((format!("flows.recipients.{id}"), text))
            });
            words.extend(shared);
        }
        let named = |english: &str, folder: &str, id: &str| {
            if name == "words.en" {
                return Value::from(english);
            }
            let mut texts = texts(&format!("modules/{folder}/client/messages.zh-CN.ts"));
            texts.remove(id).unwrap_or_else(|| panic!("no {id}"))
        };
        if name.starts_with("words") {
            for (module, english, folder, id) in APPS {
                words.insert(format!("flows.module.{module}"), named(english, folder, id));
            }
            for (kind, english) in OFFICE {
                let id = format!("office.app.{kind}.name");
                words.insert(
                    format!("flows.office.{kind}"),
                    named(english, "office", &id),
                );
            }
        }
        let out = Path::new(&env::var("OUT_DIR").unwrap()).join(format!("{name}.json"));
        fs::write(out, Value::Object(words).to_string()).unwrap();
    }
    fs::write(
        Path::new(&env::var("OUT_DIR").unwrap()).join("providers.rs"),
        providers(),
    )
    .unwrap();
}

/// The marks of the services one can connect, each as a picture of its own.
fn providers() -> String {
    let file = format!("{ROOT}/modules/automation/client/provider-marks.svg");
    println!("cargo:rerun-if-changed={file}");
    let sprite = fs::read_to_string(&file).unwrap_or_else(|error| panic!("{file}: {error}"));
    let marks: String = (sprite.split("<symbol id=\"mcp-").skip(1))
        .map(|mark| {
            let (id, mark) = mark.split_once('"').expect("a name");
            let mark = mark.split_once("</symbol>").expect("a mark").0;
            let mark = format!("<svg xmlns=\"http://www.w3.org/2000/svg\"{mark}</svg>");
            format!("({id:?}, {mark:?}),\n")
        })
        .collect();
    assert!(!marks.is_empty(), "{file} has no marks");
    format!("&[{marks}]")
}

fn texts(file: &str) -> Map<String, Value> {
    let file = format!("{ROOT}/{file}");
    println!("cargo:rerun-if-changed={file}");
    let source = fs::read_to_string(&file).unwrap_or_else(|error| panic!("{file}: {error}"));
    let mut words = Map::new();
    entries(&source, &mut words);
    assert!(!words.is_empty(), "{file} has no texts");
    words
}

/// `"id": "text",`, the text on the same line or the next, as every catalog is written.
fn entries(source: &str, words: &mut Map<String, Value>) {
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
        if !after.starts_with('"') {
            continue;
        }
        let mut text = serde_json::Deserializer::from_str(after).into_iter::<String>();
        if let Some(Ok(text)) = text.next() {
            let key = key.replace("workspace.capability.", CAPABILITY);
            words.insert(key, Value::String(text));
        }
    }
}
