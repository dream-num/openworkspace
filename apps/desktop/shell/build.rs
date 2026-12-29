//! Takes the page's words of the help centre, of Drive's quick guide and of a person's first steps, as `page.json` names
//! them, so that both clients say the same and nothing is written twice. What only this client says is in `texts/`, and
//! stands before the page's.

use serde_json::{Map, Value};
use std::fs;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    for language in ows_page::LANGUAGES {
        let mut words = ows_page::taken("../../..", "texts", language);
        println!("cargo:rerun-if-changed=texts/{language}.json");
        let own = fs::read_to_string(format!("texts/{language}.json")).unwrap();
        let own: Map<String, Value> = serde_json::from_str(&own).unwrap();
        words.extend(own);
        ows_page::write(language, words);
    }
}
