//! Both languages say the same, and every text the code names is there.

use std::{fs, path::Path};

const PREFIX: &[&str] = &["copilot."];

/// The words of the page's catalogs, which the build takes, and those of this client alone.
fn words(language: &str) -> String {
    let own = fs::read_to_string(format!("texts/{language}.json")).unwrap();
    let taken = match language {
        "en" => include_str!(concat!(env!("OUT_DIR"), "/en.json")),
        _ => include_str!(concat!(env!("OUT_DIR"), "/zh-CN.json")),
    };
    let mut all: serde_json::Map<_, _> = serde_json::from_str(taken).unwrap();
    all.extend(serde_json::from_str::<serde_json::Map<_, _>>(&own).unwrap());
    serde_json::Value::Object(all).to_string()
}

/// What is written in a folder and in those in it.
fn code(folder: &Path) -> Vec<String> {
    let files = fs::read_dir(folder).unwrap();
    let files = files.flat_map(|file| {
        let path = file.unwrap().path();
        if path.is_dir() {
            code(&path)
        } else {
            vec![fs::read_to_string(path).unwrap()]
        }
    });
    files.collect()
}

#[test]
fn texts() {
    // Kinds of events and names of fields are no texts: they are written with their dot at the end. The widget's id is
    // what the server calls it, and so are a capability and an event that the code knows by their names.
    let capabilities = include_str!("../../../api/used/copilot.txt");
    let code = code(Path::new("src")).into_iter();
    let code: Vec<_> = code
        .map(|code| {
            let named = capabilities.lines().chain([
                "copilot.secretary",
                "copilot.agent.project.stage",
                "copilot.device.act",
                "copilot.device.ask",
                "copilot.device.asked",
                "copilot.device.changed",
            ]);
            named.fold(code, |code, id| code.replace(&format!("\"{id}\""), ""))
        })
        .collect();
    let code: Vec<_> = code.iter().map(String::as_str).collect();
    ows_ui::texts::check(&words("en"), &words("zh-CN"), &code, PREFIX);
}
