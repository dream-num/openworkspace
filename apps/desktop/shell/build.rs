//! Takes the page's words of the help centre, of Drive's quick guide and of a person's first steps, as `page.json` names
//! them, so that both clients say the same and nothing is written twice. What only this client says is in `texts/`, and
//! stands before the page's.

use serde_json::{Map, Value};
use std::io::Write;
use std::{env, fs, path::PathBuf};

fn main() {
    pack_demo();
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

// Each language is a separate stream. Nothing is inflated while the first window is open.
fn pack_demo() {
    println!("cargo:rerun-if-changed=demo");
    println!("cargo:rerun-if-changed=demo-labels.json");
    let labels: std::collections::BTreeMap<String, std::collections::BTreeMap<String, String>> =
        serde_json::from_str(include_str!("demo-labels.json")).unwrap();
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let mut files = Vec::new();
    for entry in fs::read_dir("demo").unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|ext| ext == "json") {
            files.push(path);
        }
    }
    files.sort();
    let mut cases = String::from("match tag {\n");
    for path in files {
        let tag = path.file_stem().unwrap().to_str().unwrap();
        let mut story: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        // The signed-in client gets these labels from the workspace. Read just the
        // ones used on the tour from the very same desktop and page catalogs.
        if !matches!(tag, "en-US" | "zh-CN") {
            for (folder, wanted) in &labels {
                let catalog: std::collections::HashMap<String, String> = if folder == "desktop" {
                    let path = format!("../texts/{tag}.json");
                    println!("cargo:rerun-if-changed={path}");
                    serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
                } else {
                    let file = format!("{folder}/locales/{tag}.ts");
                    let flat = ows_page::read("../../..", &file);
                    ows_page::entries(&flat).collect()
                };
                for (id, source) in wanted {
                    let text = catalog
                        .get(source)
                        .unwrap_or_else(|| panic!("{tag}: missing {source}"));
                    story["labels"][id] = text.replace("''", "'").into();
                }
            }
        }
        let mut stream = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::best());
        stream
            .write_all(&serde_json::to_vec(&story).unwrap())
            .unwrap();
        fs::write(out.join(format!("{tag}.gz")), stream.finish().unwrap()).unwrap();
        cases.push_str(&format!("{tag:?} => include_bytes!(\"{tag}.gz\"),\n"));
    }
    cases.push_str("_ => panic!(\"missing demo for {tag}\"),\n}");
    fs::write(out.join("demo.rs"), cases).unwrap();
}
