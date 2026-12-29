//! Takes the words of the page's own pages from their catalogs, as `page.json` names them, so that both say the same and
//! nothing is written twice. They come from five of them, and get this crate's prefix here. What only this client says
//! is in `texts/`.

use std::{env, fs, path::Path};

const ROOT: &str = "../../../..";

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
    for language in ows_page::LANGUAGES {
        ows_page::write(language, ows_page::taken(ROOT, "texts", language));
    }
}
