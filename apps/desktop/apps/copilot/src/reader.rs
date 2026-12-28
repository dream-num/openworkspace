//! Who reads an answer aloud: a model of the workspace, or this computer's own voice where the organization allows it
//! and there is no such model. The page's is `speech.ts`, where a browser has such a voice. With the computer's own
//! voice the text goes to nobody.

use crate::answer::{Piece, pieces};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use gpui::App;
use ows_api::{
    copilot::{RunRead, RunReadInput, RunSpeak, RunSpeakInput},
    models::{SpeechGet, SpeechGetInput, SpeechGetOutput},
};
use ows_client::Api;
use ows_ui::{
    Answer, Language, Words,
    voice::{Clip, Sound, sound},
};
use regex::Regex;
use std::sync::{Arc, LazyLock};

/// `COPILOT_SPEECH_USE` of platform/core/src/voice.ts.
pub const USE: &str = concat!("copilot.", "speech");

/// The voice of this computer, for work off the main thread.
#[derive(Clone)]
pub struct Own {
    sound: Arc<dyn Sound>,
    language: Language,
}
impl Own {
    pub fn of(cx: &App) -> Option<Self> {
        let sound = sound(cx).filter(|sound| sound.has_voice())?;
        let language = cx.language();
        Some(Self { sound, language })
    }
    /// What it says of a text, in base64 and with its media type. Where the voice fails there is nothing that can be
    /// played, and the player says so.
    fn says(&self, text: &str) -> (String, String) {
        let said = self.sound.say(text, self.language.tag());
        (STANDARD.encode(said.unwrap_or_default()), Clip::KIND.into())
    }
}

/// Who reads answers here.
#[derive(Clone)]
pub enum Reader {
    Model,
    /// This computer, and how much it reads of one answer.
    Own(Own, usize),
}
impl Reader {
    /// What the workspace says of reading aloud, and who does it here.
    pub fn ask(api: &Api, own: Option<Own>) -> Answer<(SpeechGetOutput, Option<Self>)> {
        let said = api.call::<SpeechGet>(&SpeechGetInput {
            r#use: USE.into(),
            voices: own.is_some().then(|| vec!["device".into()]),
        })?;
        let reader = match said.engine.as_deref().filter(|_| said.state == "ready") {
            Some("server") => Some(Self::Model),
            Some("device") => own.map(|own| Self::Own(own, said.max_characters as usize)),
            _ => None,
        };
        Ok((said, reader))
    }

    /// Reads the answer of a run: the recording, its media type, and whether that is all of it.
    pub fn read(&self, api: &Api, run: &str) -> Answer<(String, String, bool)> {
        match self {
            Self::Model => {
                let said = api.call::<RunSpeak>(&RunSpeakInput { id: run.into() })?;
                Ok((said.audio, said.media_type, said.complete))
            }
            Self::Own(own, most) => {
                // As it is now: what it was drawn from may be out of the person's reach since.
                let input = RunReadInput {
                    id: run.into(),
                    ..Default::default()
                };
                let answer = api.call::<RunRead>(&input)?.run.answer;
                let (text, is_all) = beginning(&spoken(&answer), *most);
                let (audio, kind) = own.says(&text);
                Ok((audio, kind, is_all))
            }
        }
    }
    /// Says a sentence of the client's own, where no model has said it for the workspace.
    pub fn says(&self, text: &str) -> Option<(String, String)> {
        match self {
            Self::Model => None,
            Self::Own(own, _) => Some(own.says(text)),
        }
    }
}

/// An answer as a voice reads it: `spokenText` of modules/copilot/contracts/speech.ts. No voice reads code or a page.
fn spoken(answer: &str) -> String {
    let texts = pieces(answer, true).into_iter().map(|piece| match piece {
        Piece::Text(text) => unmarked(&text),
        Piece::Draft(text) => unmarked(&text),
        Piece::Choices(choices) => choices.join("\n"),
        Piece::Checklist(items) => {
            let items = items.iter().map(|(_, text)| unmarked(text));
            items.collect::<Vec<_>>().join("\n")
        }
        Piece::View(view) => view.text(),
        Piece::Code { .. } | Piece::Page(_) | Piece::Source(_) => String::new(),
    });
    let texts: Vec<_> = texts.filter(|text| !text.is_empty()).collect();
    texts.join("\n")
}

/// The marks of Markdown, each with what is left of it, in the order they go.
static MARKS: LazyLock<Vec<(Regex, &'static str)>> = LazyLock::new(|| {
    let marks = [
        (r"(?s)<!--.*?-->", ""),
        (r"!\[([^\]]*)\]\([^)]*\)", "$1"),
        (r"\[([^\]]+)\]\([^)]*\)", "$1"),
        (r"<(https?:[^>\s]+)>", "$1"),
        (r"</?[a-zA-Z][^>]*>", ""),
        (r"`([^`]*)`", "$1"),
        // The rule under a table's head, and one between two parts.
        (
            r"(?m)^[ \t]*\|?[ \t]*:?-{2,}:?[ \t]*(\|[ \t]*:?-{2,}:?[ \t]*)*\|?[ \t]*$",
            "",
        ),
        (
            r"(?m)^[ \t]*(?:(?:-[ \t]*){3,}|(?:\*[ \t]*){3,}|(?:_[ \t]*){3,})$",
            "",
        ),
        (r"(?m)^[ \t]*#{1,6}[ \t]+", ""),
        (r"(?m)^[ \t]*(>[ \t]?)+", ""),
        (r"(?m)^[ \t]*[-*+][ \t]+(\[[ xX]\][ \t]+)?", ""),
        (r"(?s)\*\*(\S(?:.*?\S)?)\*\*", "$1"),
        (r"(?s)__(\S(?:.*?\S)?)__", "$1"),
        (r"(?s)~~(\S(?:.*?\S)?)~~", "$1"),
        (
            r"(^|[^\p{L}\p{N}*_])\*(\S(?:[^*_\n]*?\S)?)\*($|[^\p{L}\p{N}])",
            "$1$2$3",
        ),
        (
            r"(^|[^\p{L}\p{N}*_])_(\S(?:[^*_\n]*?\S)?)_($|[^\p{L}\p{N}])",
            "$1$2$3",
        ),
        (r"(?m)^[ \t]*\|[ \t]*", ""),
        (r"(?m)[ \t]*\|[ \t]*$", ""),
        (r"[ \t]*\|[ \t]*", ", "),
        (r"[ \t]+", " "),
        (r" ?\n ?", "\n"),
        (r"\n{2,}", "\n"),
    ];
    let marks = marks.into_iter();
    marks
        .map(|(mark, left)| (Regex::new(mark).expect("a pattern"), left))
        .collect()
});
fn unmarked(text: &str) -> String {
    let mut text = text.to_owned();
    for (mark, left) in MARKS.iter() {
        text = mark.replace_all(&text, *left).into_owned();
    }
    text.trim().to_owned()
}

/// The part of a text that is read at once, and whether that is all of it: `speechExcerpt` of
/// platform/core/src/voice.ts. It ends with a sentence or a word where one ends in the last fifth.
fn beginning(text: &str, most: usize) -> (String, bool) {
    let letters: Vec<char> = text.chars().collect();
    if letters.len() <= most {
        return (text.to_owned(), true);
    }
    let head = &letters[..most];
    let late = |at: &usize| *at * 5 >= most * 4;
    let ends = |letter: &char| {
        matches!(
            letter,
            '.' | '!' | '?' | '\u{3002}' | '\u{ff01}' | '\u{ff1f}' | '\n'
        )
    };
    let sentence = head.iter().rposition(ends).map(|at| at + 1).filter(late);
    let word = head.iter().rposition(|letter| *letter == ' ').filter(late);
    let end = sentence.or(word).unwrap_or(most);
    let head: String = head[..end].iter().collect();
    (head.trim().to_owned(), false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_voice_reads_the_words_without_the_marks() {
        let answer = "# Line 4\n\nThe **hinge** broke _twice_ in [December](#/file/a), see `L4-2`.\n\n\
            - It is _fixed_\n- Order *1042* leaves\n\n> Measure for a week\n\n---\n\n\
            | Item | Cost |\n| --- | ---: |\n| Hinges | 600 |\n\n```sql\nselect 1\n```\nsnake_case_name stays.";
        assert_eq!(
            spoken(answer),
            "Line 4\nThe hinge broke twice in December, see L4-2.\nIt is fixed\nOrder 1042 leaves\n\
             Measure for a week\nItem, Cost\nHinges, 600\nsnake_case_name stays."
        );
        let answer = "Pick one:\n```workspace-choices\nYes\nNo\n```\n```workspace-html\n<p>Hello</p>\n```\n\
            - [x] Call Bo\n- [ ] Write";
        assert_eq!(spoken(answer), "Pick one:\nYes\nNo\nCall Bo\nWrite");
    }

    #[test]
    fn a_long_answer_ends_with_a_sentence_or_a_word() {
        assert_eq!(beginning("All of it.", 10), ("All of it.".into(), true));
        assert_eq!(
            beginning("It is done. We go", 13),
            ("It is done.".into(), false)
        );
        assert_eq!(
            beginning("one two three four", 16),
            ("one two three".into(), false)
        );
        assert_eq!(beginning("abcdefghijkl", 5), ("abcde".into(), false));
    }
}
