//! The files the assistant can make, named in a question by their editor, and the words an empty field proposes to
//! begin with. The page's are `composer-apps.ts` and `completion` in `Conversation.tsx`.

use crate::{
    composer::Composer,
    sources::{Kind, Source},
    turn::Turn,
};
use gpui::{App, Context, SharedString, Window};
use ows_ui::{Words, Workspace};
use std::ops::Range;

const EDITORS: [(&str, &str); 6] = [
    ("doc", "kind-doc"),
    ("sheet", "kind-sheet"),
    ("base", "kind-base"),
    ("slide", "kind-slide"),
    ("smartdoc", "kind-smartdoc"),
    ("board", "kind-board"),
];

#[derive(Clone, Debug, PartialEq)]
pub struct Editor {
    /// The kind of file it makes.
    pub id: &'static str,
    pub icon: &'static str,
    pub name: String,
}
impl Editor {
    /// The word it has in the question while that is written.
    pub fn mention(&self) -> String {
        format!("@{} ", self.name)
    }
    /// Where the question names it, with the sign and without the space after it.
    fn place(&self, text: &str) -> Option<Range<usize>> {
        let word = format!("@{}", self.name);
        let ends = |end: &usize| text[*end..].chars().next().is_none_or(char::is_whitespace);
        let mut found = text.match_indices(&word);
        found.find_map(|(at, _)| Some(at..Some(at + word.len()).filter(ends)?))
    }
    fn is_alone(&self, text: &str) -> bool {
        let place = self.place(text);
        place.is_some_and(|at| {
            text[..at.start].trim().is_empty() && text[at.end..].trim().is_empty()
        })
    }
    /// The question as it is sent. There the name is a word like the others: with the sign it would call a skill of
    /// the same name.
    pub fn without_sign(&self, text: &str) -> String {
        let Some(at) = self.place(text) else {
            return text.to_owned();
        };
        let before = &text[..at.start];
        let gap = match before.chars().next_back() {
            Some(last) if !last.is_whitespace() => " ",
            _ => "",
        };
        format!("{before}{gap}{}", &text[at.start + 1..])
    }
}

/// What came before the question that is written, as far as a proposal depends on it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Follows {
    /// It is the first one.
    #[default]
    Nothing,
    /// An answer that saved one file and nothing else.
    File,
    Other,
}
impl Follows {
    pub fn of(last: Option<&Turn>) -> Self {
        let Some(turn) = last else {
            return Self::Nothing;
        };
        let mut saved = turn
            .steps()
            .filter(|step| step.outcome == "done" && step.output_file.is_some())
            .peekable();
        let first = saved.peek().and_then(|step| step.output_file.clone());
        let one = first.is_some()
            && saved.all(|step| {
                step.output_file == first
                    && step.output_worktree.is_none()
                    && step.capability.starts_with("office.")
                    && step.capability != "office.document.export"
            });
        match turn.run.state == "done" && !turn.scoped() && one {
            true => Self::File,
            false => Self::Other,
        }
    }
}

/// What can be asked of an app that the question is limited to.
fn of_source(source: &Source) -> Option<&'static str> {
    let Kind::Workspace(kind) = &source.kind else {
        return None;
    };
    Some(match kind.as_str() {
        "calendar.event" => "copilot.suggest.todayEvents",
        "todos.item" => "copilot.suggest.openTasks",
        "drive.file" => "copilot.suggest.recentFiles",
        "chat.message" => "copilot.suggest.summarizeUnreadChat",
        "mail.message" => "copilot.composer.example.mail",
        _ => return None,
    })
}

impl Composer {
    /// Whether the field helps to begin: on the assistant's own page, for a question that the organization's model
    /// answers. A program on the person's computer has none of the editors and none of the sources.
    fn guides(&self, cx: &App) -> bool {
        let tidies = self.dictates.as_ref().is_some_and(|one| one.is_tidying());
        self.beside.is_none()
            && self.answerer.computer().is_some()
            && !self.busy
            && !self.sending
            && self.closed.is_none()
            && self.files.is_empty()
            && self.about.is_none()
            && !self.about_projects()
            && !tidies
            && !self.is_program_asked(cx)
    }

    /// The editor that the question names, as long as it does.
    pub fn editor(&self, cx: &App) -> Option<&Editor> {
        let editor = self.editor.as_ref()?;
        editor.place(&self.text(cx)).map(|_| editor)
    }
    /// Whether an editor stands there and nothing that it should make.
    pub fn is_editor_alone(&self, cx: &App) -> bool {
        let editor = self.editor.as_ref();
        editor.is_some_and(|editor| editor.is_alone(&self.text(cx)))
    }

    /// The editors that can be named now, as far as they fit what is looked for.
    pub fn editors(&self, query: &str, cx: &App) -> Vec<Editor> {
        let offers = self.guides(cx)
            && self.sources.is_empty()
            && self.editor(cx).is_none()
            && Workspace::of(cx).has("office");
        if !offers {
            return vec![];
        }
        let query = query.trim().to_lowercase();
        let editors = EDITORS.into_iter().filter_map(|(id, icon)| {
            let name = cx.text(&format!("copilot.fileKind.{id}")).to_string();
            let app = cx.text(&format!("copilot.editor.{id}"));
            let words = [&*name, &*app, id];
            let fits = words.iter().any(|one| one.to_lowercase().contains(&query));
            fits.then_some(Editor { id, icon, name })
        });
        editors.collect()
    }

    /// Words to begin with. The field shows them, and the right arrow key takes them over.
    pub fn example(&self, cx: &App) -> Option<SharedString> {
        if !self.guides(cx) {
            return None;
        }
        if self.sources.is_empty() && self.is_editor_alone(cx) {
            let id = self.editor.as_ref()?.id;
            return Some(cx.text(&format!("copilot.composer.example.{id}")));
        }
        if !self.text(cx).is_empty() {
            return None;
        }
        let id = match (&self.sources[..], self.follows) {
            ([source], _) => of_source(source)?,
            ([], Follows::File) => "copilot.composer.example.verify",
            ([], Follows::Nothing) if self.seen().is_none() => "copilot.composer.example.default",
            _ => return None,
        };
        Some(cx.text(id))
    }
    /// Takes the proposed words over where the cursor stands behind everything. Answers whether there were some.
    pub fn take_example(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let field = self.field.read(cx);
        let (end, at) = (field.value().len(), field.selected_range());
        let Some(example) = self.example(cx).filter(|_| at == (end..end)) else {
            return false;
        };
        self.field
            .update(cx, |field, cx| field.insert(example, window, cx));
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ows_api::copilot::{run_read::Step, session_read::Turn as Run};

    fn docs() -> Editor {
        Editor {
            id: "doc",
            icon: "kind-doc",
            name: "Document".into(),
        }
    }

    #[test]
    fn an_editor_is_sent_as_a_word_like_the_others() {
        let docs = docs();
        assert_eq!(docs.without_sign("@Document a plan"), "Document a plan");
        assert_eq!(
            docs.without_sign("Make a@Document now"),
            "Make a Document now"
        );
        // What only begins like it is something else.
        assert_eq!(docs.without_sign("@Documents"), "@Documents");
        assert_eq!(
            docs.without_sign("@Documents @Document"),
            "@Documents Document"
        );
    }

    #[test]
    fn an_editor_alone_asks_for_nothing() {
        let docs = docs();
        assert!(docs.is_alone(&docs.mention()) && docs.is_alone(" @Document"));
        assert!(!docs.is_alone("@Document plan") && !docs.is_alone("A @Document"));
        assert!(!docs.is_alone(""));
    }

    #[test]
    fn a_file_is_checked_where_the_answer_saved_that_one_alone() {
        let turn = |steps: &[(&str, &str)]| {
            let steps = steps.iter().map(|(capability, file)| Step {
                capability: (*capability).into(),
                outcome: "done".into(),
                output_file: (!file.is_empty()).then(|| (*file).to_owned()),
                ..Default::default()
            });
            Turn::kept(Run {
                state: "done".into(),
                steps: steps.collect(),
                ..Default::default()
            })
        };
        let of = |steps: &[(&str, &str)]| Follows::of(Some(&turn(steps)));
        assert_eq!(Follows::of(None), Follows::Nothing);
        let made = ("office.document.create", "one");
        let written = ("office.doc.write", "one");
        assert_eq!(
            of(&[made, ("chat.message.list", ""), written]),
            Follows::File
        );
        assert_eq!(of(&[made, ("office.doc.write", "two")]), Follows::Other);
        assert_eq!(
            of(&[made, ("office.document.export", "one")]),
            Follows::Other
        );
        assert_eq!(of(&[("drive.file.create", "one")]), Follows::Other);
        assert_eq!(of(&[]), Follows::Other);
        let mut failed = turn(&[made]);
        failed.run.state = "failed".into();
        assert_eq!(Follows::of(Some(&failed)), Follows::Other);
    }
}
