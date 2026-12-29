//! Takes the words of the page's app from its catalogs, as `page.json` names them, so that both say the same and
//! nothing is written twice: the app's own texts, who a message goes to and what the other apps are called, and the
//! names and descriptions of every capability, event and input of a step, which are thousands and apart. What only this
//! client says is in `texts/`.

use std::{env, fs, path::Path};

const ROOT: &str = "../../../..";

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    for part in ["words", "names"] {
        for language in ows_page::LANGUAGES {
            let words = ows_page::taken(ROOT, part, language);
            ows_page::write(&format!("{part}.{language}"), words);
        }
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
