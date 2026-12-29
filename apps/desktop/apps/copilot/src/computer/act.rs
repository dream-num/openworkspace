//! What a program asks to do on the person's computer. The page's `ComputerAsk.tsx`.

use gpui::{
    App, Corners, ParentElement, Role, ScrollHandle, SharedString, Styled, Window, canvas, div,
    fill, linear_color_stop, linear_gradient, prelude::*, px,
};
use gpui_component::ActiveTheme;
use ows_api::copilot::device_work_list::Ask;
use ows_ui::{
    Named, Paints, Sides, Words,
    cards::{Tone, note},
    parts::column,
    program::Work,
};
use serde_json::Value;

/// What it does there, and that the organization's assistant hands it a piece of work.
pub const ACTS: [&str; 2] = ["copilot.device.act", "copilot.device.ask"];

/// The kinds that have a sentence of their own.
const KINDS: [&str; 5] = ["command", "edit", "read", "fetch", "hand"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Act {
    kind: &'static str,
    /// The command or the file, as the program wrote it, or a sentence about it where `detail` has it.
    title: String,
    detail: Option<String>,
    /// A command that leaves the program's sandbox: with the network and the person's sign-ins on that computer.
    outside: bool,
    /// A yes may count for the very same command again, as long as the conversation goes on.
    pub holds: bool,
    /// The program, and the computer it runs on: the person may be looking at another one.
    name: String,
    computer: String,
}

impl Act {
    pub fn of(input: &Value) -> Option<Self> {
        let said = |name: &str| Some(input.get(name)?.as_str()?.to_owned());
        let kind = said("kind").unwrap_or_default();
        Some(Self {
            kind: KINDS
                .into_iter()
                .find(|one| *one == kind)
                .unwrap_or("other"),
            title: said("title")?,
            detail: said("detail").filter(|detail| !detail.is_empty()),
            outside: input.get("outside") == Some(&Value::Bool(true)),
            holds: input.get("holds") == Some(&Value::Bool(true)),
            name: said("name")?,
            computer: said("deviceName")?,
        })
    }

    /// The question of a piece of work that is shown where it was asked for.
    pub fn of_work(ask: &Ask, work: &Work) -> Self {
        let kind = KINDS.into_iter().find(|one| *one == ask.kind);
        Self {
            kind: kind.unwrap_or("other"),
            title: ask.title.clone(),
            detail: ask.detail.clone().filter(|detail| !detail.is_empty()),
            outside: ask.outside == Some(true),
            holds: ask.holds == Some(true),
            name: work.name.clone(),
            computer: work.device_name.clone().unwrap_or_default(),
        }
    }

    /// Who wants what.
    pub fn asks(&self, cx: &App) -> SharedString {
        let given = [("name", (&self.name).into())];
        cx.text_with(&format!("copilot.device.act.{}", self.kind), &given)
    }

    /// The command or the change itself, and where it happens.
    pub fn draw(&self, cx: &App) -> gpui::Div {
        let paint = cx.paint();
        let given = [("computer", (&self.computer).into())];
        let place = if self.outside {
            let words = cx.text_with("copilot.device.act.outside", &given);
            note("warning", words, Tone::Look, cx).named("ask-outside")
        } else {
            div()
                .text_color(paint.on_surface_variant)
                .says(cx.text_with("copilot.device.act.where", &given))
        };
        let itself = self.detail.as_ref().unwrap_or(&self.title);
        let about = (!holds(itself, &self.title)).then(|| self.title.clone());
        // A sentence stays a sentence. What the program wrote down is a command or a file.
        let about = about.map(|about| {
            let line = div().min_w_0().says(about);
            if matches!(self.kind, "other" | "hand") {
                return line;
            }
            line.font_family(cx.theme().mono_font_family.clone())
                .text_size(px(12.))
        });
        let itself = Whole {
            words: itself.clone().into(),
            is_code: true,
        };
        column()
            .gap(px(12.))
            .children(about)
            .child(itself)
            .child(place)
            .children(self.holds.then(|| {
                div()
                    .text_color(paint.on_surface_variant)
                    .says(cx.text("copilot.device.act.holds"))
            }))
    }
}

/// A command that is too long for a title is the title's own words and the rest of them. It is shown once.
fn holds(detail: &str, title: &str) -> bool {
    let in_line = |words: &str| words.split_whitespace().collect::<Vec<_>>().join(" ");
    let title = in_line(title);
    in_line(detail).starts_with(title.trim_end_matches('\u{2026}').trim_end())
}

/// All of what it wants to do. Where that is higher than its place, it scrolls, and a shade at the edge says so.
#[derive(IntoElement)]
pub struct Whole {
    words: SharedString,
    /// A command or a file, as the program wrote it.
    is_code: bool,
}
impl Whole {
    /// What it would write to people, which reads as they would read it.
    pub fn written(words: impl Into<SharedString>) -> Self {
        Self {
            words: words.into(),
            is_code: false,
        }
    }
}
impl RenderOnce for Whole {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self { words, is_code } = self;
        let (name, role) = match is_code {
            true => ("ask-command", Role::Code),
            false => ("ask-written", Role::Group),
        };
        let scroll = window.use_keyed_state("ask-scroll", cx, |_, _| ScrollHandle::new());
        let scroll = scroll.read(cx).clone();
        let paint = cx.paint();
        let (ground, ring) = (paint.surface_container, paint.focus_ring);
        let shade = paint.on_surface.opacity(0.22);
        let more = scroll.clone();
        let more = canvas(
            |_, _, _| {},
            move |bounds, (), window, _| {
                if more.max_offset().y + more.offset().y > px(1.) {
                    let from = linear_color_stop(shade, 0.);
                    let to = linear_color_stop(shade.opacity(0.), 1.);
                    let round = Corners {
                        bottom_left: px(8.),
                        bottom_right: px(8.),
                        ..Default::default()
                    };
                    let shade = fill(bounds, linear_gradient(0., from, to));
                    window.paint_quad(shade.corner_radii(round));
                }
            },
        );
        div()
            .relative()
            .min_w_0()
            .child(
                div()
                    .id(name)
                    .relative()
                    .role(role)
                    .aria_label(words.clone())
                    .tab_index(0)
                    .max_h(px(180.))
                    .overflow_y_scroll()
                    .track_scroll(&scroll)
                    .px(px(12.))
                    .py(px(10.))
                    .rounded(px(8.))
                    .border_1()
                    .border_color(gpui::transparent_black())
                    .focus_visible(move |block| block.border_color(ring))
                    .bg(ground)
                    .when(is_code, |block| {
                        block.font_family(cx.theme().mono_font_family.clone())
                    })
                    .text_size(px(13.))
                    .line_height(px(20.))
                    .says(words),
            )
            .child(more.absolute().at_start().at_end().bottom_0().h(px(14.)))
            .named(name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// Under a mention the program is who asks, also about something in the workspace.
    #[test]
    fn a_question_about_the_workspace_names_the_program() {
        let ask = json!({
            "id": "a", "kind": "workspace", "title": "Send a chat message", "capability": "chat.message.send",
        });
        let work = json!({
            "item": "m", "name": "Codex", "deviceName": "Study", "state": "waiting", "steps": [], "stepCount": 1,
            "startedAt": 1,
        });
        let ask: Ask = serde_json::from_value(ask).unwrap();
        let act = Act::of_work(&ask, &serde_json::from_value(work).unwrap());
        assert_eq!((act.kind, act.name.as_str()), ("other", "Codex"));
    }

    #[test]
    fn a_long_command_is_shown_once() {
        let whole = "gh pr close 7 &&\n  gh issue close 8";
        assert!(holds(whole, "gh pr close 7 && gh is\u{2026}"));
        assert!(holds(whole, "gh pr close 7 && gh issue close 8"));
        assert!(holds("git status", "git status"));
        // What says something else stays: the file of a change, or a sentence about it.
        assert!(!holds("- old\n+ new", "notes/garden.md"));
        assert!(!holds(whole, "Close both\u{2026}"));
    }

    #[test]
    fn what_is_asked_is_read_as_the_program_wrote_it() {
        let input = json!({
            "kind": "command", "title": "git add notes.md", "name": "Codex", "deviceName": "Study",
        });
        let act = Act::of(&input).unwrap();
        assert_eq!(
            (act.kind, act.outside, act.detail),
            ("command", false, None)
        );
        let mut leaves = input.clone();
        leaves["outside"] = true.into();
        assert!(Act::of(&leaves).unwrap().outside);
        let mut unknown = input.clone();
        unknown["kind"] = "launch".into();
        unknown["detail"] = "a\nb".into();
        let act = Act::of(&unknown).unwrap();
        assert_eq!((act.kind, act.detail.as_deref()), ("other", Some("a\nb")));
        // The assistant hands it work: what is read is that work in words.
        unknown["kind"] = "hand".into();
        assert_eq!(Act::of(&unknown).unwrap().kind, "hand");
        assert!(
            ACTS.iter()
                .all(|id| super::super::act_of(id, &unknown).is_some())
        );
        assert!(super::super::act_of("drive.file.trash", &unknown).is_none());
        // Without the computer's name nobody could say where it happens.
        unknown["deviceName"] = json!(null);
        assert_eq!(Act::of(&unknown), None);
    }
}
