//! What was wrong with something the assistant wrote, for a person who wants to say it (`.ow-fb-panel` of the page).

use crate::rating::{Look, round};
use gpui::{
    AppContext, Context, Entity, EventEmitter, FontWeight, IntoElement, ParentElement, Render,
    Role, Styled, Window, div, prelude::*, px,
};
use gpui_component::input::{InputEvent, InputState};
use ows_ui::{
    MEDIUM, Named, Off, Paints, Sides, Words,
    parts::{column, input, row},
};

const REASONS: [&str; 7] = [
    "inaccurate",
    "out_of_date",
    "missing_sources",
    "not_what_i_asked",
    "unsafe_or_inappropriate",
    "tone_or_style",
    "other",
];
/// `FEEDBACK_NOTE_MAX_LENGTH` of platform/core/src/ai-feedback.ts.
const NOTE_MOST: usize = 2000;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Details {
    pub reasons: Option<Vec<String>>,
    pub note: Option<String>,
}

pub enum Said {
    Told(Details),
    Skipped,
}

pub struct Wrong {
    reasons: Vec<&'static str>,
    note: Entity<InputState>,
    pub busy: bool,
}
impl EventEmitter<Said> for Wrong {}

impl Wrong {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let hint = cx.text("copilot.rating.notePlaceholder");
        let note = cx.new(|cx| InputState::new(window, cx).placeholder(hint));
        cx.subscribe(&note, |this, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::PressEnter { .. }) {
                this.tell(cx);
            }
        })
        .detach();
        Self {
            reasons: vec![],
            note,
            busy: false,
        }
    }

    fn tell(&mut self, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let reasons: Vec<_> = self.reasons.iter().map(|one| (*one).to_owned()).collect();
        let note: String = self.note.read(cx).value().trim().into();
        let note: String = note.chars().take(NOTE_MOST).collect();
        cx.emit(Said::Told(Details {
            reasons: (!reasons.is_empty()).then_some(reasons),
            note: (!note.is_empty()).then_some(note),
        }));
    }
}

impl Render for Wrong {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let paint = cx.paint();
        let title = cx.text("copilot.rating.reasonsTitle");
        let chips = REASONS.iter().map(|reason| {
            let chosen = self.reasons.contains(reason);
            let words = cx.text(&format!("copilot.rating.reason.{reason}"));
            let look = if chosen { Look::Chosen } else { Look::Edged };
            round(*reason, look, self.busy, cx)
                .aria_label(words.clone())
                .aria_selected(chosen)
                .when(!chosen, |chip| chip.font_weight(FontWeight::NORMAL))
                .says(words)
                .on_click(cx.listener(move |this, _, _, cx| {
                    match this.reasons.contains(reason) {
                        _ if this.busy => {}
                        true => this.reasons.retain(|one| one != reason),
                        false => this.reasons.push(reason),
                    }
                    cx.notify();
                }))
                .named(format!("reason {reason}"))
        });
        let chips: Vec<_> = chips.collect();
        let note = input(&self.note, cx)
            .text_size(px(13.))
            .aria_label(cx.text("copilot.rating.noteLabel"))
            .off(self.busy, cx);
        let send = cx.text("copilot.rating.submitDetails");
        let send = round("rate", Look::First, self.busy, cx)
            .min_h(px(32.))
            .px(px(12.))
            .aria_label(send.clone())
            .child(send)
            .on_click(cx.listener(|this, _, _, cx| this.tell(cx)));
        let skip = cx.text("copilot.rating.skip");
        let skip = round("rate-skip", Look::Edged, self.busy, cx)
            .min_h(px(32.))
            .text_color(paint.on_surface_variant)
            .aria_label(skip.clone())
            .child(skip)
            .on_click(cx.listener(|this, _, _, cx| {
                if !this.busy {
                    cx.emit(Said::Skipped);
                }
            }));
        column()
            .id(("wrong", cx.entity_id()))
            .role(Role::Group)
            .aria_label(title.clone())
            .w_full()
            .max_w(px(560.))
            .gap(px(8.))
            .px(px(12.))
            .py(px(10.))
            .rounded(px(12.))
            .border_1()
            .border_color(paint.outline_variant)
            .bg(paint.surface_container_low)
            .child(
                div()
                    .text_size(px(12.))
                    .line_height(px(16.))
                    .font_weight(MEDIUM)
                    .text_color(paint.on_surface_variant)
                    .says(title),
            )
            .child(row().flex_wrap().gap(px(6.)).children(chips))
            .child(
                row()
                    .flex_wrap()
                    .gap(px(8.))
                    .child(
                        div()
                            .relative()
                            .flex_1()
                            .min_w(px(200.))
                            .child(note)
                            .named("rate-note"),
                    )
                    .child(send.named("rate"))
                    .child(skip.named("rate-skip")),
            )
    }
}
