//! Takes the templates of the page, and the words that it says of each kind of file, so that both
//! have the same and nothing is written twice. What only this client says is in `texts/`.

use ows_page::{between, text_after as after};
use serde_json::{Map, Value};
use std::{collections::HashMap, env, fmt::Write, fs, path::Path};

const ROOT: &str = "../../../..";
const OFFICE: &str = "modules/office/client";
const SHARED: &str = "platform/client-core/src/i18n";
const KINDS: [&str; 7] = ["doc", "smartdoc", "sheet", "slide", "base", "board", "pdf"];
/// What the page says of a kind of file, with the name of the kind in it: the page's text, and what it is called here.
const OF_KIND: &[(&str, &str, Form)] = &[
    ("startANewKind", "startNew", Form::One),
    ("blankKind", "blank", Form::One),
    ("createNewKind", "create", Form::One),
    ("fileImport.create", "importNew", Form::One),
    ("recentKinds", "recent", Form::Many),
    ("noKindsYet", "none", Form::Many),
    ("noMatchingKinds", "noneFound", Form::Many),
];
/// What it says of all of them alike.
const OF_ALL: &[(&str, &str)] = &[
    ("actionsForName", "actions"),
    ("fileImport.action", "import"),
    ("fileImport.created", "imported"),
    ("fileImport.title", "importInto"),
    ("helpFeedback", "help"),
    ("importing", "importing"),
    ("mainMenu", "menu"),
    ("movedToTrash", "trashed"),
    ("nameSaved", "renamed"),
    ("openAFile", "openFile"),
    ("openFilePicker", "picker"),
    ("picker.formats", "formats"),
    ("picker.mine", "importFrom.files"),
    ("picker.upload", "importFrom.computer"),
    ("remove", "remove"),
    ("rename", "rename"),
    ("search", "search"),
    ("selectABlankFileOrChoose", "noneLead"),
    ("settings", "settings"),
];

#[derive(Clone, Copy, PartialEq)]
enum Form {
    One,
    Many,
}

fn read(path: &str) -> String {
    ows_page::read(ROOT, path)
}
fn entries(catalog: &str) -> HashMap<String, String> {
    ows_page::entries(catalog).collect()
}
fn write(name: &str, text: &str) {
    let out = Path::new(&env::var("OUT_DIR").unwrap()).join(name);
    fs::write(out, text).unwrap();
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let templates = read(&format!("{OFFICE}/templates.ts"));
    let starters = between(&templates, "officeStarters: Template[] = [", "}];");
    let starters: Vec<_> = starters.split("{ id: ").filter_map(starter).collect();
    assert!(starters.len() > 100, "templates.ts has no templates");
    table(&starters);
    let samples = samples(&templates);

    let manifest = read(&format!("{OFFICE}/manifest.tsx"));
    let chinese = entries(&read(&format!("{OFFICE}/messages.zh-CN.ts")));
    let kinds = KINDS.map(|kind| {
        let of = between(&manifest, &format!(" {kind}: {{"), "},");
        let said = |what: &str| after(of, &format!("{what}: ")).expect("a kind has its words");
        let own = |what: &str| chinese[&format!("office.kind.{kind}.{what}")].clone();
        let name = chinese[&format!("office.app.{kind}.name")].clone();
        (
            [said("name"), said("label"), said("plural"), said("title")],
            [name, own("label"), own("plural"), own("title")],
        )
    });
    let mut english: HashMap<String, String> = HashMap::new();
    for one in &starters {
        let of = format!("office.template.{}.{}", one.kind, one.id);
        english.insert(format!("{of}.name"), one.name.clone());
        english.insert(format!("{of}.subtitle"), one.subtitle.clone());
    }
    let kinds_in = |at: usize| kinds.each_ref().map(|(en, zh)| [en, zh][at].clone());
    words(
        "en",
        &read(&format!("{SHARED}/messages.ts")),
        &kinds_in(0),
        &english,
        &starters,
        &samples,
    );
    words(
        "zh-CN",
        &read(&format!("{SHARED}/zh-CN.ts")),
        &kinds_in(1),
        &chinese,
        &starters,
        &samples,
    );
}

struct Starter {
    kind: String,
    id: String,
    name: String,
    subtitle: String,
    category: String,
}
/// `"…", kind: "…", name: "…", subtitle: "…", category: "…", style: "…" },`, the first of them its id.
fn starter(one: &str) -> Option<Starter> {
    let own = |what: &str| after(one, &format!("{what}: "));
    Some(Starter {
        kind: own("kind")?,
        id: after(one, "")?,
        name: own("name")?,
        subtitle: own("subtitle")?,
        category: own("category")?,
    })
}

/// Writes the table of the templates. Their pictures stay with the workspace, which says where they are.
fn table(starters: &[Starter]) {
    let mut table = String::from("&[\n");
    for Starter {
        kind, id, category, ..
    } in starters
    {
        writeln!(table, "({kind:?}, {id:?}, {category:?}),").unwrap();
    }
    table.push(']');
    write("starters.rs", &table);
}

/// Writes the texts of a language: what the page says, with the kinds' names where it puts them.
fn words(
    language: &str,
    catalog: &str,
    kinds: &[[String; 4]; 7],
    templates: &HashMap<String, String>,
    starters: &[Starter],
    samples: &[Sample],
) {
    let shared = entries(catalog);
    let of = |id: &str| {
        let text = shared.get(&format!("workspace.{id}"));
        text.unwrap_or_else(|| panic!("{language} has no {id}"))
    };
    let mut words = Map::new();
    let mut say = |id: String, text: &str| {
        // The client says the familiar "you" everywhere.
        words.insert(id, text.replace('\u{60a8}', "\u{4f60}").into());
    };
    for (page, own) in OF_ALL {
        say(format!("office.{own}"), of(page));
    }
    for (kind, [name, one, many, title]) in KINDS.iter().zip(kinds) {
        say(format!("office.{kind}.name"), name);
        say(format!("office.{kind}.untitled"), title);
        for (page, own, form) in OF_KIND {
            let noun = if *form == Form::One { one } else { many };
            // As the page's `nounParams`: a word such as PDF stays as it is.
            let is_short = noun.chars().take(2).all(|one| one.is_ascii_uppercase());
            let lower = if is_short {
                noun.clone()
            } else {
                noun.to_lowercase()
            };
            let text = of(page)
                .replace("{noun}", noun)
                .replace("{lowerNoun}", &lower);
            say(format!("office.{kind}.{own}"), &text);
        }
    }
    for Starter { kind, id, .. } in starters {
        for (page, own) in [("name", "template"), ("subtitle", "subtitle")] {
            let text = &templates[&format!("office.template.{kind}.{id}.{page}")];
            say(format!("office.{kind}.{own}.{id}"), text);
        }
    }
    for sample in samples {
        let page = format!("office.template.{}.{}.", sample.kind, sample.id);
        let said = |key: &str, english: &str| {
            let text = templates.get(&format!("{page}{key}"));
            text.map_or(english, |text| text.as_str()).to_owned()
        };
        say(format!("office.sample.{}", sample.id), &sample.text(&said));
    }
    println!("cargo:rerun-if-changed=texts/{language}.json");
    let own = fs::read_to_string(format!("texts/{language}.json")).unwrap();
    let own: Map<String, Value> = serde_json::from_str(&own).unwrap();
    for (id, text) in own {
        assert!(
            words.insert(id.clone(), text).is_none(),
            "{id} is the page's"
        );
    }
    write(
        &format!("{language}.json"),
        &Value::Object(words).to_string(),
    );
}

/// A template that is not offered any more, but that files nobody has opened yet are still made from. It has words of
/// its own and no picture.
struct Sample {
    kind: String,
    id: String,
    /// The words by the names that the page's catalogs have for them: in lines, or in rows and columns.
    rows: Vec<Vec<(String, Value)>>,
}
fn samples(source: &str) -> Vec<Sample> {
    let all = between(source, "legacyTemplates: Template[] = [", "}];");
    let styles = between(source, "templateStyles = {", " } as const");
    let mut table = String::from("&[\n");
    let samples = all.split("{ id: ").skip(1).map(|one| {
        let own = |what: &str| after(one, what).expect("a sample has it");
        let id = own("");
        let style = between(styles, &format!("{}: {{", own("style: ")), "}");
        let color = |what: &str| after(style, what).unwrap().replace('#', "0x") + "ff";
        writeln!(
            table,
            "({id:?}, {}, {}),",
            color("accent: "),
            color("tint: ")
        )
        .unwrap();
        let list = |lead: &str| -> Option<Value> {
            let rest = &one[one.find(lead)? + lead.len()..];
            let mut list = serde_json::Deserializer::from_str(rest).into_iter::<Value>();
            list.next()?.ok()
        };
        let rows = if let Some(lines) = list("lines: ") {
            let lines = lines.as_array().unwrap().iter().enumerate();
            lines
                .map(|(at, line)| vec![(format!("line.{at}"), line.clone())])
                .collect()
        } else if let Some(rows) = list("rows: ") {
            let rows = rows.as_array().unwrap().iter().enumerate();
            let row = |(at, row): (usize, &Value)| {
                let cells = row.as_array().unwrap().iter().enumerate();
                let named =
                    |(column, cell): (usize, &Value)| (format!("cell.{at}.{column}"), cell.clone());
                cells.map(named).collect()
            };
            rows.map(row).collect()
        } else {
            let first = &one[one.find("slides: [").expect("a sample shows something")..];
            let of = |what: &str| {
                let text = after(first, &format!("{what}: ")).unwrap();
                vec![(format!("slide.0.{what}"), text.into())]
            };
            vec![of("title"), of("subtitle")]
        };
        Sample {
            kind: own("kind: "),
            id,
            rows,
        }
    });
    let samples = samples.collect();
    table.push(']');
    write("samples.rs", &table);
    samples
}
impl Sample {
    /// Its words in a language, with what a sheet has calculated.
    fn text(&self, said: &impl Fn(&str, &str) -> String) -> String {
        let cell = |(key, cell): &(String, Value)| match cell {
            Value::String(text) => said(key, text),
            other => other.to_string(),
        };
        let row = |row: &Vec<_>| row.iter().map(cell).collect::<Vec<_>>();
        let rows: Vec<_> = self.rows.iter().map(row).collect();
        let shown = |row: &Vec<String>| {
            let cells = row.iter().map(|cell| calculated(&rows, cell));
            cells.collect::<Vec<_>>().join("\t")
        };
        rows.iter().map(shown).collect::<Vec<_>>().join("\n")
    }
}
/// What a cell shows, for the few formulas that the samples have: `=B2-C2`, `=MAX(0,C2-B2)`, `=SUM(B2:B4)` and
/// `=COUNTIF(D2:D4,"No")`.
fn calculated(rows: &[Vec<String>], cell: &str) -> String {
    let Some(formula) = cell.strip_prefix('=') else {
        return cell.to_owned();
    };
    let place = |name: &str| {
        (
            name.as_bytes()[0] - b'A',
            name[1..].parse::<usize>().unwrap() - 1,
        )
    };
    let at = |column: u8, row: usize| calculated(rows, &rows[row][column as usize]);
    let number = |name: &str| {
        let (column, row) = place(name);
        at(column, row).parse::<i64>().unwrap()
    };
    let less = |both: &str| {
        let (one, other) = both.split_once('-').expect("a difference");
        number(one) - number(other)
    };
    let cells = |range: &str| {
        let (first, last) = range.split_once(':').expect("a range");
        let ((column, from), (_, to)) = (place(first), place(last));
        (from..=to)
            .map(move |row| at(column, row))
            .collect::<Vec<_>>()
    };
    let inside = |name: &str| formula.strip_prefix(name)?.strip_suffix(')');
    if let Some(both) = inside("MAX(0,") {
        less(both).max(0).to_string()
    } else if let Some(range) = inside("SUM(") {
        let all = cells(range);
        let sum: i64 = all.iter().map(|cell| cell.parse::<i64>().unwrap()).sum();
        sum.to_string()
    } else if let Some(of) = inside("COUNTIF(") {
        let (range, word) = of.split_once(',').expect("what is counted");
        let word = word.trim_matches('"');
        cells(range)
            .iter()
            .filter(|cell| *cell == word)
            .count()
            .to_string()
    } else {
        less(formula).to_string()
    }
}
