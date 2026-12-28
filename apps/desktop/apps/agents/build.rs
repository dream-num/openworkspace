//! Takes the words of the page's own pages from their catalogs, so that both say the same and nothing is written
//! twice. They come from five of them, and get this crate's prefix here. What only this client says is in `texts/`.

use serde_json::{Map, Value};
use std::{env, fs, path::Path};

const ROOT: &str = "../../../..";
const WORDS: [(&str, [&str; 5]); 2] = [
    (
        "en",
        [
            "modules/identity/client/messages.ts",
            "modules/models/client/messages.ts",
            "modules/copilot/client/messages.ts",
            "platform/client-core/src/i18n/messages.ts",
            "platform/client-core/src/i18n/actions/messages.ts",
        ],
    ),
    (
        "zh-CN",
        [
            "modules/identity/client/messages.zh-CN.ts",
            "modules/models/client/messages.zh-CN.ts",
            "modules/copilot/client/messages.zh-CN.ts",
            "platform/client-core/src/i18n/zh-CN.ts",
            "platform/client-core/src/i18n/actions/messages.zh-CN.ts",
        ],
    ),
];
/// The families of words these pages say, and what each is called here.
const TAKEN: [(&str, &str); 28] = [
    ("identity.agents.", "agents."),
    ("identity.shared.", "agents.shared."),
    ("identity.sa.", "agents.account."),
    ("identity.apps.rule", "agents.app.rule"),
    ("identity.connect.", "agents.connect."),
    ("identity.platformLink.", "agents.chats."),
    ("identity.platformName.", "agents.chats.platform."),
    ("copilot.rule.", "agents.policy."),
    ("copilot.rules.value.", "agents.policyValue."),
    ("copilot.adminControls.ruling.", "agents.policyValue."),
    ("models.mine.", "agents.learning."),
    ("models.learning.", "agents.learning."),
    ("models.disclosure.ownView", "agents.learning.ownView"),
    ("models.feedback.outputKind.", "agents.output."),
    ("models.feedback.verdict.", "agents.verdict."),
    ("models.assets.", "agents.assets."),
    ("models.state.draft", "agents.assets.draft"),
    ("models.state.unavailable", "agents.assets.unavailable"),
    ("models.features.details", "agents.assets.details"),
    ("models.releases.assetRetire", "agents.assets.retire"),
    ("models.feedback.dismissCandidate", "agents.assets.dismiss"),
    ("models.disclosure.auditColTime", "agents.learning.time"),
    ("models.actions", "agents.learning.actions"),
    ("workspace.feedback.reason.", "agents.reason."),
    ("workspace.learning.", "agents.learning."),
    ("workspace.grant", "agents.grant"),
    ("workspace.capability.", "agents.capability."),
    ("workspace.app", "agents.scope"),
];

/// What the workspace says of learning until the organization writes its own: this is told by its words.
const NOTICE: [&str; 2] = [
    "platform/core/src/learning.ts",
    "DEFAULT_LEARNING_EMPLOYEE_NOTICE = ",
];

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let [file, name] = NOTICE;
    let notice = ows_page::text_after(&ows_page::flat(&ows_page::read(ROOT, file)), name);
    let notice = notice.expect("the notice of learning");
    let out = Path::new(&env::var("OUT_DIR").unwrap()).join("notice.txt");
    fs::write(out, notice).unwrap();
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

fn said((id, text): (String, String)) -> Option<(String, Value)> {
    let id = TAKEN.iter().find_map(|(family, name)| {
        let rest = id.strip_prefix(family)?;
        Some(format!("{name}{rest}"))
    })?;
    // The client says the familiar "you" everywhere.
    Some((id, text.replace('\u{60a8}', "\u{4f60}").into()))
}
