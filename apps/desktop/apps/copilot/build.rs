//! Takes the words of the page's app from its catalogs, so that both say the same and nothing is written twice: the
//! assistant's own texts, and the names of the capabilities its steps call, which are thousands. What only this
//! client says is in `texts/`.

use serde_json::{Map, Value};
use std::{env, fs, path::Path};

const ROOT: &str = "../../../..";
const WORDS: [(&str, [&str; 3]); 2] = [
    (
        "en",
        [
            "modules/copilot/client/messages.ts",
            "platform/client-core/src/i18n/messages.ts",
            "platform/client-core/src/i18n/actions/messages.ts",
        ],
    ),
    (
        "zh-CN",
        [
            "modules/copilot/client/messages.zh-CN.ts",
            "platform/client-core/src/i18n/zh-CN.ts",
            "platform/client-core/src/i18n/actions/messages.zh-CN.ts",
        ],
    ),
];

/// The administration's words, and names the page's catalogs have in one language, since manifests hold the other.
const APART: [&str; 3] = ["copilot.admin.", "copilot.app.", "copilot.kind."];

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    for (language, files) in WORDS {
        let mut words = Map::new();
        for file in files {
            let catalog = ows_page::read(ROOT, file);
            let before = words.len();
            words.extend(ows_page::entries(&catalog).filter_map(said));
            assert!(words.len() > before, "{file} has no texts");
        }
        let out = Path::new(&env::var("OUT_DIR").unwrap()).join(format!("{language}.json"));
        fs::write(out, Value::Object(words).to_string()).unwrap();
    }
}

/// Some families of words are the whole page's: here they are said in the assistant alone.
fn said((id, text): (String, String)) -> Option<(String, Value)> {
    let id = id
        .replace("workspace.capability.", "copilot.capability.")
        .replace("workspace.feedback.", "copilot.rating.")
        .replace("workspace.attention.", "copilot.attention.")
        .replace("workspace.search.", "copilot.find.")
        .replace("workspace.voice.", "copilot.hear.")
        .replace("workspace.agentAvatar.", "copilot.whose.");
    let ours = id.starts_with("copilot.") && !APART.iter().any(|apart| id.starts_with(apart));
    // The client says the familiar "you" everywhere.
    ours.then(|| (id, text.replace('\u{60a8}', "\u{4f60}").into()))
}
