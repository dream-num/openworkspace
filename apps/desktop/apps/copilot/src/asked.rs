//! What the person said, on their side of the conversation, with the files they gave (`cp-prompt` and
//! `TurnAttachments` in `modules/copilot/client`).

use crate::{attach, talk::Talk};
use gpui::{
    AnyElement, App, Context, FontWeight, HighlightStyle, IntoElement, ObjectFit, ParentElement,
    Role, SharedString, Styled, StyledText, Window, div, prelude::*, px, relative,
};
use ows_api::copilot::{run_read::Attachment, session_read::Turn as Run};
use ows_ui::{
    MEDIUM, Named, Paints, Route, Words, kind, open,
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
        .pl(px(10.))
        .pr(px(14.))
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
                        .child(ows_ui::cut::cut(file.name.clone())),
                )
                .child(
                    div()
                        .truncate()
                        .text_size(px(11.))
                        .line_height(px(16.))
                        .text_color(paint.on_surface_variant)
                        .child(ows_ui::cut::cut(lead)),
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
        let files = row().justify_end().flex_wrap().gap(px(8.)).children(files);
        row()
            .w_full()
            .justify_end()
            .child(files.max_w(relative(SHARE)))
    })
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

/// The words themselves. One that was said has a microphone before it.
pub fn words(prompt: &str, run: Option<&Run>, cx: &App) -> AnyElement {
    let paint = cx.paint();
    let skills = run.into_iter().flat_map(|run| run.skills.iter().flatten());
    let skills = skills.filter(|skill| skill.how == "named");
    let skills: Vec<_> = skills.map(|skill| skill.name.clone()).collect();
    let mark = HighlightStyle {
        background_color: Some(paint.on_primary_container.opacity(0.06)),
        font_weight: Some(FontWeight::SEMIBOLD),
        ..Default::default()
    };
    let marked = named(prompt, &skills).into_iter().map(|at| (at, mark));
    let text = StyledText::new(prompt.to_owned()).with_highlights(marked);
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
        .rounded_br(px(4.))
        .line_height(px(20.))
        .bg(paint.primary_container)
        .text_color(paint.on_primary_container)
        .children(spoken)
        .child(div().min_w_0().child(text))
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
    let line = row().w_full().justify_end();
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
            .justify_end()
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
    use super::named;

    #[test]
    fn a_question_names_the_skills_it_was_given() {
        let skills = ["Review".to_owned(), "Review of terms".to_owned()];
        let prompt = "Use @Review of terms, then @Review. Not x@Review or @Reviewer";
        let found = named(prompt, &skills);
        let found: Vec<_> = found.into_iter().map(|at| &prompt[at]).collect();
        assert_eq!(found, ["@Review of terms", "@Review"]);
    }
}
