//! One line of the list: something that was found or is offered, how it looks, and what choosing it does.

use crate::Appearance;
use gpui::SharedString;
use ows_ui::Route;
use serde::{Deserialize, Serialize};

/// Someone in a conversation, or whose line it is.
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
pub struct Someone {
    pub id: String,
    pub name: String,
    pub picture: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Face {
    /// An app, by its id.
    App(&'static str),
    /// A thing of an app: the sign, and the app whose color it has.
    Icon(&'static str, &'static str),
    /// A bare sign, for what is no thing of the workspace.
    Sign(&'static str),
    Person(Someone),
    /// A space or a group: its picture, or the people in it.
    Room(Option<String>, Vec<Someone>),
    /// A file, by the mark of its kind.
    File(String),
    /// Whoever wrote a mail: a name is all there is.
    Name(String),
    /// The person's agent.
    Star,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    Go(Route),
    /// Opens in the browser, since the client has no such place.
    Browse(Route),
    Look(Appearance),
    /// Searches for these words again.
    Words(String),
    /// Takes the words to the person's agent.
    Ask(Route),
}

/// How a person is reached.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Reach {
    /// The id of a member. A mere contact has none, and is neither in Chat nor in Meet.
    pub member: Option<String>,
    pub email: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    /// What it is. The same thing stands in the list once.
    pub key: String,
    pub face: Face,
    pub title: SharedString,
    /// Its names in the other languages.
    pub also: Vec<String>,
    /// What it is found by, and is no name of it: the people in a conversation, what someone does.
    pub about: Vec<String>,
    /// Who and where.
    pub lead: SharedString,
    /// The text that was found in it.
    pub snippet: SharedString,
    pub when: SharedString,
    pub act: Act,
    pub reach: Option<Reach>,
}

impl Line {
    pub fn new(
        key: impl Into<String>,
        face: Face,
        title: impl Into<SharedString>,
        act: Act,
    ) -> Self {
        Self {
            key: key.into(),
            face,
            title: title.into(),
            also: vec![],
            about: vec![],
            lead: SharedString::default(),
            snippet: SharedString::default(),
            when: SharedString::default(),
            act,
            reach: None,
        }
    }
    /// A thing at a place of the workspace.
    pub fn at(
        key: impl Into<String>,
        face: Face,
        title: impl Into<SharedString>,
        route: Route,
    ) -> Self {
        Self::new(key, face, title, Act::Go(route))
    }
    /// Who and where, of which either may not be known. A folder may be called as the Drive that holds it.
    pub fn lead(mut self, parts: impl IntoIterator<Item = String>) -> Self {
        let mut parts: Vec<_> = parts.into_iter().filter(|part| !part.is_empty()).collect();
        parts.dedup();
        self.lead = parts.join(" \u{b7} ").into();
        self
    }
    pub fn snippet(mut self, text: impl Into<SharedString>) -> Self {
        self.snippet = text.into();
        self
    }
    pub fn when(mut self, when: impl Into<SharedString>) -> Self {
        self.when = when.into();
        self
    }
    pub fn also(mut self, names: impl IntoIterator<Item = String>) -> Self {
        self.also = names.into_iter().collect();
        self
    }
    pub fn about(mut self, texts: impl IntoIterator<Item = String>) -> Self {
        self.about = texts.into_iter().collect();
        self
    }
    pub fn reach(mut self, reach: Reach) -> Self {
        self.reach = Some(reach);
        self
    }
    pub fn is_ask(&self) -> bool {
        matches!(self.act, Act::Ask(_))
    }
}

/// A text as one line, without the marks it is written with.
pub fn plain(text: &str) -> String {
    let words: Vec<_> = text.split_whitespace().collect();
    words.join(" ").replace(['*', '`', '~'], "")
}

/// How much of a text stands before the first word that was found, where it is cut.
const BEFORE: usize = 24;
/// How much of a text a line shows for certain, in Latin letters. A Chinese one takes the room of two.
const IN_SIGHT: usize = 60;

fn width(text: &str) -> usize {
    let wide = |letter: char| if letter < '\u{2e80}' { 1 } else { 2 };
    text.chars().map(wide).sum()
}
/// A text as one line, which begins a little before the first of `words` in it where that would else be out of sight.
pub fn around(text: &str, words: &str) -> String {
    let text = plain(text);
    let marks = ows_ui::passage::marks(&text, words);
    let Some(first) = marks.first() else {
        return text;
    };
    let before = text[..first.start].chars().count();
    if before <= BEFORE || width(&text[..first.end]) <= IN_SIGHT {
        return text;
    }
    let rest: String = text.chars().skip(before - BEFORE).collect();
    // A word that is cut in two says nothing. Chinese has no spaces, and is cut anywhere.
    let whole = rest
        .char_indices()
        .find(|(at, letter)| *at < BEFORE && letter.is_whitespace())
        .map_or(0, |(at, letter)| at + letter.len_utf8());
    format!("\u{2026}{}", &rest[whole..])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_message_is_found_as_one_line() {
        let message = "*Decided:*\n1. freeze at 18:00\n\n2. ship `3.0`";
        assert_eq!(plain(message), "Decided: 1. freeze at 18:00 2. ship 3.0");
    }

    #[test]
    fn what_was_found_is_in_sight() {
        let text =
            "Hold the invoice until Legal confirms the start date of the renewal in writing.";
        assert_eq!(around(text, "hold"), text);
        assert_eq!(around(text, "start date"), text);
        assert_eq!(
            around(text, "Renewal"),
            "\u{2026}the start date of the renewal in writing."
        );
        assert_eq!(around("short", "nowhere"), "short");
    }

    #[test]
    fn a_text_without_spaces_is_cut_between_two_letters() {
        let long = "\u{6d4b}".repeat(40);
        let found = around(&format!("{long}\u{9884}\u{7b97}"), "\u{9884}\u{7b97}");
        assert_eq!(found.chars().count(), 1 + BEFORE + 2);
    }

    #[test]
    fn a_line_says_what_is_known() {
        let line = Line::at("a", Face::Star, "A", Route::of(["a"]));
        let told = line.lead([String::new(), "Ada".into(), "Drive".into()]);
        assert_eq!(told.lead, "Ada \u{b7} Drive");
        let told = told.lead(["Policies".into(), "Policies".into()]);
        assert_eq!(told.lead, "Policies");
    }
}
