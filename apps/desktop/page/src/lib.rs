//! Reads what the client takes from the page's sources, its words above all, when it is built and in its tests. It goes
//! by what is written there and not by how the lines are broken, which quotes stand around a text or whether a comma
//! ends a list: the page's formatter decides that, and may decide it anew.

use serde_json::{Map, Value};
use std::{env, fmt::Write, fs, path::Path};

/// The languages that the client brings along, by the name of their files.
pub const LANGUAGES: [&str; 2] = ["en", "zh-CN"];

/// A file of the repository, seen from the crate that is built, in the form [`flat`] gives it. The crate is built anew
/// when the file changes.
pub fn read(root: &str, file: &str) -> String {
    let path = format!("{root}/{file}");
    println!("cargo::rerun-if-changed={path}");
    let source = std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{path}: {error}"));
    flat(&source)
}

/// The words of the page that a crate has under ids of its own, so that both say the same and nothing is written twice.
/// The crate's `page.json` names them, by what the result is called:
///
/// - `catalogs`: the folders of the page's catalogs, in the order they are read.
/// - `families`: how the ids begin that are taken, and how they begin here. The first that fits holds.
/// - `without`: how those begin here that are left out.
/// - `texts`: single ones, each with its id here.
/// - `names`: what the page says in its code alone in English, by the id here: the English, and the catalog and the id
///   that have the other languages.
///
/// `scripts/desktop-texts.ts` goes by the same file: the languages that the client does not bring along come from the
/// workspace.
pub fn taken(root: &str, name: &str, language: &str) -> Map<String, Value> {
    println!("cargo::rerun-if-changed=page.json");
    let all: Value = serde_json::from_str(&fs::read_to_string("page.json").unwrap()).unwrap();
    let all = &all[name];
    let catalog = |folder: &str| -> Option<Vec<(String, String)>> {
        let names: &[&str] = if language == LANGUAGES[0] {
            &["messages.ts"]
        } else {
            &["messages.zh-CN.ts", "zh-CN.ts"]
        };
        let files = names.iter().map(|name| format!("{folder}/{name}"));
        let file = files
            .into_iter()
            .find(|file| Path::new(root).join(file).exists())?;
        let words: Vec<_> = entries(&read(root, &file)).collect();
        assert!(!words.is_empty(), "{file} has no texts");
        Some(words)
    };
    let word = |value: &Value| value.as_str().expect("a word").to_owned();
    let list = |key: &str| all[key].as_array().cloned().unwrap_or_default();
    let families: Vec<_> = list("families");
    let families = families.iter().map(|pair| (word(&pair[0]), word(&pair[1])));
    let families: Vec<_> = families.collect();
    let without: Vec<_> = list("without").iter().map(word).collect();
    let none = Map::new();
    let single = all["texts"].as_object().unwrap_or(&none);
    let mut words = Map::new();
    // The client says the familiar "you" everywhere.
    let mut say = |id: String, text: &str| {
        words.insert(id, text.replace('\u{60a8}', "\u{4f60}").into());
    };
    let mut asked: Vec<_> = single.keys().collect();
    for folder in list("catalogs") {
        // What the server says in English, such as what a step does, has no English catalog.
        for (id, text) in catalog(&word(&folder)).into_iter().flatten() {
            if let Some(own) = single.get(&id) {
                asked.retain(|asked| **asked != id);
                say(word(own), &text);
                continue;
            }
            let own = families.iter().find_map(|(begins, own)| {
                let rest = id.strip_prefix(begins.as_str())?;
                Some(format!("{own}{rest}"))
            });
            let own = own.filter(|own| !without.iter().any(|begins| own.starts_with(begins)));
            if let Some(own) = own {
                say(own, &text);
            }
        }
    }
    assert!(asked.is_empty(), "{language} has no {asked:?}");
    for (own, named) in all["names"].as_object().unwrap_or(&none) {
        if language == LANGUAGES[0] {
            say(own.clone(), &word(&named[0]));
            continue;
        }
        let words = catalog(&word(&named[1])).expect("a catalog");
        let id = word(&named[2]);
        let found = words.iter().find(|(own, _)| *own == id);
        let (_, text) = found.unwrap_or_else(|| panic!("no {named}"));
        say(own.clone(), text);
    }
    words
}

/// Writes texts for the crate that is built, as `<name>.json` in its `OUT_DIR`.
pub fn write(name: &str, words: Map<String, Value>) {
    let out = env::var("OUT_DIR").unwrap();
    let out = Path::new(&out).join(format!("{name}.json"));
    fs::write(out, Value::Object(words).to_string()).unwrap();
}

/// The source on one line, however it is laid out: one space where there was any, `{ a: 1 }` and `[1, 2]`, no comma
/// before an end, every text in double quotes with JSON's escapes, and no comments.
pub fn flat(source: &str) -> String {
    let mut out = String::with_capacity(source.len());
    let mut rest = source;
    let mut space = false;
    while let Some(next) = rest.chars().next() {
        if next.is_whitespace() {
            space = true;
            rest = &rest[next.len_utf8()..];
            continue;
        }
        if rest.starts_with("//") {
            space = true;
            rest = rest.find('\n').map_or("", |end| &rest[end..]);
            continue;
        }
        if rest.starts_with("/*") {
            space = true;
            rest = rest.find("*/").map_or("", |end| &rest[end + 2..]);
            continue;
        }
        let ends = matches!(next, '}' | ']' | ')');
        if ends && out.ends_with(',') {
            out.pop();
        }
        let tight = matches!(next, ']' | ')') || out.ends_with(['[', '(']);
        if std::mem::take(&mut space) && !out.is_empty() && !tight {
            out.push(' ');
        }
        if let Some((text, after)) = quoted(rest) {
            write!(out, "{}", serde_json::Value::from(text)).unwrap();
            rest = after;
        } else if let Some(end) = (next == '`').then(|| template(rest)).flatten() {
            out.push_str(&rest[..end]);
            rest = &rest[end..];
        } else {
            out.push(next);
            rest = &rest[next.len_utf8()..];
        }
    }
    out
}

/// Every `"id": "text"` of a catalog that [`flat`] gave, in its order.
pub fn entries(flat: &str) -> impl Iterator<Item = (String, String)> {
    let mut rest = flat;
    std::iter::from_fn(move || {
        while let Some(at) = rest.find(['"', '`']) {
            rest = &rest[at..];
            let Some((id, after)) = quoted(rest) else {
                let end = template(rest).unwrap_or(1);
                rest = &rest[end..];
                continue;
            };
            rest = after;
            if let Some((text, after)) = after.strip_prefix(": ").and_then(quoted) {
                rest = after;
                return Some((id, text));
            }
        }
        None
    })
}

/// The text in quotes that stands behind `lead`.
pub fn text_after(flat: &str, lead: &str) -> Option<String> {
    let at = flat.find(lead)? + lead.len();
    Some(quoted(&flat[at..])?.0)
}

/// What stands between two marks, the first that come.
pub fn between<'a>(flat: &'a str, begins: &str, ends: &str) -> &'a str {
    let (_, rest) = flat
        .split_once(begins)
        .unwrap_or_else(|| panic!("no {begins}"));
    rest.split_once(ends)
        .unwrap_or_else(|| panic!("no {ends}"))
        .0
}

/// The text in single or double quotes that `source` begins with, and what follows it. A mark that nothing closes on its
/// line is an apostrophe.
fn quoted(source: &str) -> Option<(String, &str)> {
    let mark = source.chars().next().filter(|mark| "\"'".contains(*mark))?;
    let mut text = String::new();
    // Marks above the first 65,536 are written as two.
    let mut high = None;
    let mut chars = source.char_indices().skip(1);
    while let Some((at, next)) = chars.next() {
        let code = match next {
            _ if next == mark => return Some((text, &source[at + 1..])),
            '\n' => return None,
            '\\' => {
                let (at, kind) = chars.next()?;
                let mut hex = |from: usize, count: usize| {
                    let code = u32::from_str_radix(source.get(from..from + count)?, 16).ok();
                    chars.by_ref().take(count).for_each(drop);
                    code
                };
                match kind {
                    'n' => 0xa,
                    't' => 0x9,
                    'r' => 0xd,
                    'x' => hex(at + 1, 2)?,
                    'u' if source[at + 1..].starts_with('{') => {
                        let digits = source[at + 2..].find('}')?;
                        let code = u32::from_str_radix(&source[at + 2..at + 2 + digits], 16).ok();
                        chars.by_ref().take(digits + 2).for_each(drop);
                        code?
                    }
                    'u' => hex(at + 1, 4)?,
                    // A line that goes on in the next.
                    '\n' => continue,
                    other => other as u32,
                }
            }
            other => other as u32,
        };
        match (high.take(), code) {
            (_, 0xd800..0xdc00) => high = Some(code),
            (Some(high), 0xdc00..0xe000) => {
                text.extend(char::from_u32(
                    0x10000 + ((high - 0xd800) << 10) + (code - 0xdc00),
                ));
            }
            (_, code) => text.extend(char::from_u32(code)),
        }
    }
    None
}

/// Where the text between backticks ends that `source` begins with. What is computed in it is left as it is written.
fn template(source: &str) -> Option<usize> {
    let mut chars = source.char_indices().skip(1);
    while let Some((at, next)) = chars.next() {
        match next {
            '`' => return Some(at + 1),
            '\\' => drop(chars.next()),
            _ => {}
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_layout_says_nothing() {
        let tight = r#"const all: One[] = [{ id: "a", words: ["it's", "two"], n: 1 }]; // the end"#;
        let wide = "const all: One[] = [\n  {\n    id: 'a',\n    /* two\n words */\n    words: [\n      \"it's\",\n      'two',\n    ],\n    n: 1,\n  },\n];\r\n";
        assert_eq!(flat(tight), flat(wide));
        assert_eq!(
            flat(wide),
            r#"const all: One[] = [{ id: "a", words: ["it's", "two"], n: 1 }];"#
        );
    }

    #[test]
    fn texts_are_read_in_either_quotes() {
        let catalog = r#"export default {
  "one.delete": 'Delete "{name}"?',
  "one.address": "https://example.test/a, // no comment",
  "one.long":
    "It is\nin two lines — \u2014 \ud83d\ude00 \u{1f600} \x41",
  "one.other": 'It\'s',
  "one.computed": `not ${a ? "b" : "c"} taken`,
  "one.last": "last"
};"#;
        let flat = flat(catalog);
        let all: Vec<_> = entries(&flat).collect();
        let said = |id: &str| all.iter().find(|one| one.0 == id).map(|one| one.1.as_str());
        assert_eq!(said("one.delete"), Some("Delete \"{name}\"?"));
        assert_eq!(
            said("one.address"),
            Some("https://example.test/a, // no comment")
        );
        assert_eq!(
            said("one.long"),
            Some("It is\nin two lines \u{2014} \u{2014} \u{1f600} \u{1f600} A")
        );
        assert_eq!(said("one.other"), Some("It's"));
        assert_eq!(said("one.computed"), None);
        assert_eq!(said("one.last"), Some("last"));
        assert_eq!(all.len(), 5);
    }

    #[test]
    fn a_choice_between_two_texts_is_no_entry() {
        let flat = flat("const a = b ? \"c\" : \"d\";\n// don't\nconst e = { f: \"g\" };");
        assert_eq!(entries(&flat).count(), 0);
        assert_eq!(text_after(&flat, "f: "), Some("g".to_owned()));
        assert_eq!(between(&flat, "e = { ", " }"), "f: \"g\"");
    }
}
