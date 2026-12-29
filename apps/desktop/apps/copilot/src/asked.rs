//! What the person said, on their side of the conversation, with the files they gave (`cp-prompt` and
//! `TurnAttachments` in `modules/copilot/client`).

use crate::{attach, talk::Talk};
use gpui::{
    AnyElement, App, Context, IntoElement, ObjectFit, ParentElement, Role, SharedString, Styled,
    Window, div, prelude::*, px, relative,
};
use ows_api::copilot::{run_read::Attachment, session_read::Turn as Run};
use ows_ui::{
    MEDIUM, Named, Paints, Route, Sides, Words,
    cut::cut,
    kind,
    look::over,
    open,
    parts::{column, row, symbol},
    picture::picture,
};
use std::ops::Range;

/// How much of the line the person's side takes at most, so that it is seen at a glance.
const SHARE: f32 = 0.85;

/// A file that was given with the question. One that is not there any more, or not the person's to read, says so.
fn given(file: &Attachment, window: &mut Window, cx: &mut App) -> AnyElement {
    let paint = cx.paint();
    let named = format!("asked-with {}", file.name);
    let state = file.state.as_deref().filter(|state| *state != "ok");
    let id = file.id.clone();
    let look = move |_: &gpui::ClickEvent, window: &mut Window, cx: &mut App| {
        open(Route::of(["file", &id]), window, cx);
    };
    let label = [("name", (&file.name).into())];
    let label = cx.text_with("copilot.attachments.openFile", &label);
    let of = kind::of(&file.kind, &file.name);
    let is_image = file.kind == "upload" && matches!(of, "file-image" | "file-svg");
    if is_image && state.is_none() {
        let path = format!("/workspace-api/files/{}/content", file.id);
        if let Some(shown) = picture(&path, window, cx) {
            return div()
                .id(SharedString::from(named.clone()))
                .relative()
                .role(Role::Link)
                .aria_label(label)
                .tab_index(0)
                .overflow_hidden()
                .rounded(px(12.))
                .border_1()
                .border_color(paint.outline_variant)
                .cursor_pointer()
                .hover(|part| part.border_color(paint.outline))
                .child(
                    shown
                        .min_w(px(72.))
                        .min_h(px(54.))
                        .max_w(px(220.))
                        .max_h(px(156.))
                        .object_fit(ObjectFit::Cover)
                        .rounded(px(11.)),
                )
                .on_click(look)
                .named(named)
                .into_any_element();
        }
    }
    let icon = match state {
        Some("restricted") => symbol("lock").size(px(16.)).into_any_element(),
        Some(_) => symbol("error").size(px(16.)).into_any_element(),
        None => attach::sign(&file.name, &file.kind, 20., cx),
    };
    let lead = match state {
        Some(state) => cx.text(&format!("copilot.attachments.state.{state}")),
        None => attach::meta(
            &file.name,
            &file.kind,
            file.size.map(|size| size as i64),
            cx,
        ),
    };
    let card = row()
        .id(SharedString::from(named.clone()))
        .relative()
        .max_w(px(260.))
        .gap(px(10.))
        .py(px(8.))
        .ps(px(10.))
        .pe(px(14.))
        .rounded(px(12.))
        .border_1()
        .border_color(paint.outline_variant)
        .bg(paint.surface_container_low)
        .child(row().flex_none().size(px(24.)).justify_center().child(icon))
        .child(
            column()
                .min_w_0()
                .child(
                    div()
                        .truncate()
                        .text_size(px(13.))
                        .line_height(px(18.))
                        .font_weight(MEDIUM)
                        .child(cut(file.name.clone())),
                )
                .child(
                    div()
                        .truncate()
                        .text_size(px(11.))
                        .line_height(px(16.))
                        .text_color(paint.on_surface_variant)
                        .child(cut(lead)),
                ),
        );
    match state {
        Some(_) => card
            .border_dashed()
            .text_color(paint.on_surface_variant)
            .opacity(0.82)
            .named(named)
            .into_any_element(),
        None => card
            .role(Role::Link)
            .aria_label(label)
            .tab_index(0)
            .cursor_pointer()
            .hover(|card| card.bg(paint.surface_container).border_color(paint.outline))
            .on_click(look)
            .named(named)
            .into_any_element(),
    }
}

/// The files of a question, above its words.
fn files(files: &[Attachment], window: &mut Window, cx: &mut App) -> Option<gpui::Div> {
    let files: Vec<_> = files.iter().map(|file| given(file, window, cx)).collect();
    (!files.is_empty()).then(|| {
        let files = row()
            .justify_to_end()
            .flex_wrap()
            .gap(px(8.))
            .children(files);
        row()
            .w_full()
            .justify_to_end()
            .child(files.max_w(relative(SHARE)))
    })
}

/// A name in a question that stands for something.
#[derive(Clone, Debug, PartialEq)]
enum Of {
    Skill,
    /// By its id. One without a name is still looked for, or not the person's to read.
    Project(String, Option<SharedString>),
}

/// Where a question names a skill the run was given, by its bytes.
fn named(prompt: &str, skills: &[String]) -> Vec<Range<usize>> {
    let mut names: Vec<_> = skills.iter().map(|name| format!("@{name}")).collect();
    names.sort_by_key(|name| std::cmp::Reverse(name.len()));
    let mut found: Vec<Range<usize>> = vec![];
    for (at, _) in prompt.match_indices('@') {
        let begins = prompt[..at]
            .chars()
            .next_back()
            .is_none_or(char::is_whitespace);
        if !begins || found.last().is_some_and(|last| at < last.end) {
            continue;
        }
        let ends = |name: &&String| {
            let after = prompt[at..].strip_prefix(name.as_str());
            after.is_some_and(|after| {
                let next = after.chars().next();
                next.is_none_or(|next| !next.is_alphanumeric() && next != '_')
            })
        };
        if let Some(name) = names.iter().find(ends) {
            found.push(at..at + name.len());
        }
    }
    found
}

/// The place in the bytes of a text that is so many units of UTF-16 from its beginning, as the workspace counts.
fn byte(text: &str, units: i64) -> Option<usize> {
    let mut left = usize::try_from(units).ok()?;
    for (at, letter) in text.char_indices() {
        if left == 0 {
            return Some(at);
        }
        left = left.checked_sub(letter.len_utf16())?;
    }
    (left == 0).then_some(text.len())
}

/// Every name in a question, in order. A project was chosen, so that it goes before a skill of the same name.
fn names(run: &Run, cx: &App) -> Vec<(Range<usize>, Of)> {
    let prompt = &run.prompt;
    let mut found: Vec<(Range<usize>, Of)> = vec![];
    let ended = !matches!(run.state.as_str(), "running" | "waiting" | "queued");
    for chosen in run.source_selection.iter().flatten() {
        let Some(id) = chosen
            .project_id
            .as_ref()
            .filter(|_| chosen.kind == "project")
        else {
            continue;
        };
        let mut cited = run.source_citations.iter().flatten();
        let known = cited.any(|one| one.kind == "project" && one.project_id.as_ref() == Some(id));
        let state = (!known).then(|| match ended {
            true => cx.text("copilot.project.unavailable"),
            false => cx.text("copilot.project.checking"),
        });
        for one in chosen.mentions.iter().flatten() {
            let (Some(start), Some(end)) = (byte(prompt, one.start), byte(prompt, one.end)) else {
                continue;
            };
            if start < end {
                found.push((start..end, Of::Project(id.clone(), state.clone())));
            }
        }
    }
    found.sort_by_key(|(at, _)| at.start);
    let skills = run.skills.iter().flatten();
    let skills = skills.filter(|skill| skill.how == "named");
    let skills: Vec<_> = skills.map(|skill| skill.name.clone()).collect();
    let free = |at: &Range<usize>, found: &[(Range<usize>, Of)]| {
        (found.iter()).all(|(other, _)| at.end <= other.start || other.end <= at.start)
    };
    for at in named(prompt, &skills) {
        if free(&at, &found) {
            found.push((at, Of::Skill));
        }
    }
    found.sort_by_key(|(at, _)| at.start);
    found
}

/// A text in parts that a line may break between: words, and each letter of a script without spaces.
pub fn broken(text: &str) -> Vec<&str> {
    let mut parts = vec![];
    let mut from = 0;
    let mut before: Option<char> = None;
    let sign = |letter: char| {
        ('\u{3001}'..='\u{3002}').contains(&letter)
            || matches!(letter, '\u{ff0c}' | '\u{ff1a}' | '\u{ff1f}' | '\u{ff01}')
    };
    for (at, letter) in text.char_indices() {
        let breaks = before.is_some_and(|before| {
            (before == ' ' && letter != ' ') || before as u32 >= 0x2e80 || letter as u32 >= 0x2e80
        });
        // A sign that ends something stays with it, and with what follows: at the end of a part the system draws a
        // wide one half as wide.
        let stays = letter == ' '
            || (letter.is_ascii_punctuation() && before != Some(' '))
            || sign(letter)
            || before.is_some_and(sign);
        if breaks && !stays {
            parts.push(&text[from..at]);
            from = at;
        }
        before = Some(letter);
    }
    if from < text.len() {
        parts.push(&text[from..]);
    }
    parts
}

/// A name in the words, as the page's `SkillChip` and `ProjectChip`.
fn token(name: &str, of: &Of, cx: &App) -> AnyElement {
    let paint = cx.paint();
    let (icon, ink) = match of {
        Of::Project(_, Some(state)) => return div().says(state.clone()).into_any_element(),
        Of::Project(..) => ("folder_special", paint.primary),
        Of::Skill => ("menu_book", paint.tertiary),
    };
    let name = name.trim_start_matches('@').to_owned();
    let token = row()
        .relative()
        .max_w_full()
        .gap(px(4.))
        .px(px(7.))
        .rounded(px(8.))
        .bg(over(ink, 0.06, paint.surface))
        .text_color(ink)
        .font_weight(MEDIUM)
        .child(symbol(icon).size(px(16.)).flex_none())
        .child(div().min_w_0().truncate().child(cut(name.clone())));
    match of {
        Of::Project(id, _) => {
            let to = Route::of(["projects", "p", id]);
            token
                .id(SharedString::from(format!("asked-about {name}")))
                .role(Role::Link)
                .aria_label(name.clone())
                .tab_index(0)
                .cursor_pointer()
                .on_click(move |_, window, cx| open(to.clone(), window, cx))
                .named(format!("asked-about {name}"))
                .into_any_element()
        }
        Of::Skill => token.into_any_element(),
    }
}

/// Words with names in them. A name is no text, so that each line is put together from words and names.
fn told(prompt: &str, names: &[(Range<usize>, Of)], cx: &App) -> gpui::Div {
    let mut lines: Vec<Vec<AnyElement>> = vec![vec![]];
    let mut from = 0;
    let write = |text: &str, lines: &mut Vec<Vec<AnyElement>>| {
        for (at, line) in text.split('\n').enumerate() {
            if at > 0 {
                lines.push(vec![]);
            }
            for part in broken(line) {
                let part = div().says(part.to_owned()).into_any_element();
                lines.last_mut().unwrap().push(part);
            }
        }
    };
    for (at, of) in names {
        if at.start < from {
            continue;
        }
        write(&prompt[from..at.start], &mut lines);
        lines
            .last_mut()
            .unwrap()
            .push(token(&prompt[at.clone()], of, cx));
        from = at.end;
    }
    write(&prompt[from..], &mut lines);
    let lines = lines.into_iter();
    column().children(lines.map(|parts| row().flex_wrap().min_h(px(20.)).children(parts)))
}

/// The words themselves. One that was said has a microphone before it.
pub fn words(prompt: &str, run: Option<&Run>, cx: &App) -> AnyElement {
    let paint = cx.paint();
    let names = run.map_or(vec![], |run| names(run, cx));
    let text = match names.is_empty() {
        true => div().child(prompt.to_owned()),
        false => told(prompt, &names, cx),
    };
    let spoken = run.is_some_and(|run| run.input.as_deref() == Some("voice"));
    let spoken = spoken.then(|| {
        div()
            .id("spoken")
            .flex_none()
            .role(Role::Image)
            .aria_label(cx.text("copilot.spoken"))
            .pt(px(2.))
            .opacity(0.78)
            .child(symbol("mic").size(px(16.)))
    });
    row()
        .relative()
        .items_start()
        .min_w_0()
        .gap(px(6.))
        .px(px(16.))
        .py(px(10.))
        .rounded(px(20.))
        .rounded_be(px(4.))
        .line_height(px(20.))
        .bg(paint.primary_container)
        .text_color(paint.on_primary_container)
        .children(spoken)
        .child(text.min_w_0())
        .named("asked")
        .into_any_element()
}

/// A question before its run is there.
pub fn pending(
    prompt: &str,
    files_of: &[Attachment],
    window: &mut Window,
    cx: &mut App,
) -> gpui::Div {
    let files = files(files_of, window, cx);
    let line = row().w_full().justify_to_end();
    let words = div().max_w(relative(SHARE)).child(words(prompt, None, cx));
    column()
        .gap(px(12.))
        .children(files)
        .child(line.child(words))
}

impl Talk {
    /// The question of a turn. What can be done with it stands beside it under the pointer.
    pub fn asked(&self, at: usize, window: &mut Window, cx: &mut Context<Self>) -> gpui::Div {
        let run = self.rows[at].turn.run.clone();
        let given = run.attachments.clone().unwrap_or_default();
        let files = files(&given, window, cx);
        let over = div()
            .flex_none()
            .opacity(0.)
            .group_hover("asked", |over| over.opacity(1.))
            .child(self.over_question(at, cx));
        // The left of the line stays free, so that the person's side is seen at a glance.
        let line = row()
            .group("asked")
            .w_full()
            .justify_to_end()
            .items_end()
            .gap(px(4.))
            .child(over)
            .child(div().min_w_0().max_w(relative(SHARE)).child(words(
                &run.prompt,
                Some(&run),
                cx,
            )));
        column().gap(px(12.)).children(files).child(line)
    }
}

#[cfg(test)]
mod tests {
    use super::{broken, byte, named};

    #[test]
    fn a_question_names_the_skills_it_was_given() {
        let skills = ["Review".to_owned(), "Review of terms".to_owned()];
        let prompt = "Use @Review of terms, then @Review. Not x@Review or @Reviewer";
        let found = named(prompt, &skills);
        let found: Vec<_> = found.into_iter().map(|at| &prompt[at]).collect();
        assert_eq!(found, ["@Review of terms", "@Review"]);
    }

    #[test]
    fn a_line_breaks_between_words_and_between_letters_without_spaces() {
        assert_eq!(broken("Ask it,  please."), ["Ask ", "it,  ", "please."]);
        let text = "\u{95ee} AI\u{5427}\u{3002}\u{597d}";
        assert_eq!(
            broken(text),
            ["\u{95ee} ", "AI", "\u{5427}\u{3002}\u{597d}"]
        );
        assert_eq!(broken("One (or two)"), ["One ", "(or ", "two)"]);
        assert!(broken("").is_empty());
    }

    #[test]
    fn a_place_counts_in_units_of_utf_16() {
        let text = "a\u{1f600}\u{95ee}b";
        assert_eq!(
            [0, 1, 3, 4, 5].map(|at| byte(text, at)),
            [0, 1, 5, 8, 9].map(Some)
        );
        assert_eq!([2, 6, -1].map(|at| byte(text, at)), [None; 3]);
    }
}
