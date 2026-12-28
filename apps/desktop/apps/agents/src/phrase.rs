//! What a permission allows and what a step did, in words: its acts on the resource it names.

use gpui::{App, SharedString};
use ows_ui::{Language, Words, Workspace};

/// "One, two and three", as each language joins them.
pub fn joined(items: Vec<SharedString>, cx: &App) -> String {
    let chinese = Workspace::of(cx).clock.language == Language::Chinese;
    let (between, last) = match (chinese, items.len()) {
        (true, _) => ("\u{3001}", "\u{548c}"),
        (false, ..=2) => (", ", " and "),
        (false, _) => (", ", ", and "),
    };
    match items.split_last() {
        None => String::new(),
        Some((only, [])) => only.to_string(),
        Some((end, rest)) => {
            let rest: Vec<&str> = rest.iter().map(|item| &**item).collect();
            format!("{}{last}{end}", rest.join(between))
        }
    }
}

/// "Edit Quote A": an act on what it is done to.
pub fn act(act: &str, resource: &str, cx: &App) -> SharedString {
    let given = [("form", "row".into()), ("resource", resource.into())];
    let language = Workspace::of(cx).clock.language;
    let id = format!("agents.grantAct.{act}");
    match language.has(&id) {
        true => cx.text_with(&id, &given),
        false => cx.text_with("agents.grantAct.other", &given),
    }
}

pub fn acts<'a>(all: impl Iterator<Item = &'a str>, resource: &str, cx: &App) -> String {
    let mut said: Vec<SharedString> = vec![];
    for name in all {
        let words = act(name, resource, cx);
        if !said.contains(&words) {
            said.push(words);
        }
    }
    joined(said, cx)
}

/// A function of the workspace by its name, or by what its id says where it has none.
pub fn capability(id: &str, cx: &App) -> SharedString {
    let base = id.split(':').next().unwrap_or(id);
    let named = |id: &str| cx.language().text_if(&format!("agents.capability.{id}"));
    let named = named(id).or_else(|| named(base));
    named.unwrap_or_else(|| plain(base).into())
}
fn plain(id: &str) -> String {
    let mut words = String::new();
    let mut before = ' ';
    for next in id.chars() {
        let apart = matches!(next, '.' | '_' | '-');
        let begins = before.is_ascii_lowercase() && next.is_ascii_uppercase();
        if (apart || begins) && !words.ends_with(' ') {
            words.push(' ');
        }
        if !apart {
            words.push(next);
        }
        before = next;
    }
    words
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_function_without_a_name_is_said_by_its_id() {
        assert_eq!(
            super::plain("crm.deal_stage.set-now"),
            "crm deal stage set now"
        );
    }
}
