//! One passage of a transcript: when it was said, by whom, how sure that is, and the form that corrects it.

use super::{clock_of, files::play, transcript::Speech};
use crate::page::names::chip as person_chip;
use gpui::{
    AnyElement, App, AppContext, Context, Div, Entity, IntoElement, ParentElement, Role,
    SharedString, Styled, Window, div, prelude::*, px,
};
use gpui_component::{button::ButtonVariants, input::TextareaState};
use ows_api::transcription::{TranscriptEdit, TranscriptEditInput, transcript_get::Segment};
use ows_ui::{
    Calls, Named, Paints, Sides, Words,
    parts::{
        Waits, Worded, chip, column, field, glyph, icon_button, quiet, row, small_button,
        toast_problem,
    },
    pick::{People, Someone},
};

/// A passage that is being corrected.
pub struct Correcting {
    segment: String,
    text: Entity<TextareaState>,
    speaker: Entity<People>,
    busy: bool,
}

type Voice<'a> = (&'a str, Option<&'a str>);

fn microphone_number<'a>(inputs: impl Iterator<Item = Voice<'a>>, current: Voice<'_>) -> usize {
    let mut seen = std::collections::HashSet::new();
    for input in inputs {
        seen.insert(input);
        if input == current {
            break;
        }
    }
    seen.len().max(1)
}

impl Speech {
    /// Who a passage is put down to: the person that was confirmed, or whose microphone it came through.
    fn speaker(&self, segment: &Segment, cx: &App) -> SharedString {
        if let Some(id) = &segment.speaker.confirmed_user_id {
            return self.names.read(cx).name(id, cx);
        }
        let endpoint = segment.speaker.endpoint_id.as_ref();
        let tracks = self
            .recording
            .iter()
            .flat_map(|recording| &recording.tracks);
        let mut heard = tracks.filter(|track| track.source == "microphone");
        let of = heard
            .find(|track| track.id == segment.source_track || Some(&track.endpoint) == endpoint);
        match of {
            Some(track) if segment.speaker.label.is_none() => track.user.name.clone().into(),
            _ => {
                fn source(item: &Segment) -> Voice<'_> {
                    let endpoint = item
                        .speaker
                        .endpoint_id
                        .as_deref()
                        .unwrap_or(&item.source_track);
                    (endpoint, item.speaker.label.as_deref())
                }
                let inputs = self
                    .transcript
                    .ready()
                    .into_iter()
                    .flat_map(|it| &it.segments);
                let number = microphone_number(inputs.map(source), source(segment));
                let endpoint = [("endpoint", number.to_string().into())];
                cx.text_with("meet.transcript.endpoint", &endpoint)
            }
        }
    }

    /// Whose picture stands beside it. Who is not in the workspace has only a name.
    pub(super) fn face(&self, segment: &Segment) -> Option<String> {
        if let Some(id) = &segment.speaker.confirmed_user_id {
            return (!id.starts_with("meet-visitor:")).then(|| id.clone());
        }
        if segment.speaker.label.is_some() {
            return None;
        }
        let tracks = &self.recording.as_ref()?.tracks;
        let track = tracks
            .iter()
            .find(|it| it.source == "microphone" && it.id == segment.source_track)?;
        if track.user.id.is_empty()
            || track.user.id.starts_with("meet-visitor:")
            || track.state == "failed"
            || segment
                .speaker
                .endpoint_id
                .as_ref()
                .is_some_and(|endpoint| endpoint != &track.endpoint)
        {
            return None;
        }
        Some(track.user.id.clone())
    }

    /// Whether the passages may be corrected: only in the latest revision.
    fn may_correct(&self) -> bool {
        self.transcript.ready().is_some_and(|transcript| {
            let latest = transcript.latest_revision.unwrap_or(transcript.revision);
            let you = transcript.you.as_ref();
            transcript.state == "ready"
                && transcript.revision == latest
                && you.is_some_and(|you| you.edit == Some(true))
        })
    }

    fn correct(&mut self, segment: &Segment, window: &mut Window, cx: &mut Context<Self>) {
        let words = segment.text.clone();
        let hint = cx.text("meet.transcript.chooseSpeaker");
        let speaker = segment.speaker.confirmed_user_id.clone();
        let speaker = speaker.map(|id| Someone::person(&id, self.names.read(cx).name(&id, cx)));
        let text = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(2, 10)
                .default_value(words)
        });
        let speaker = cx.new(|cx| {
            People::new(hint, window, cx)
                .one()
                .having(speaker.into_iter().collect())
        });
        text.update(cx, |text, cx| text.focus(window, cx));
        self.focused = Some(segment.segment_id.clone());
        self.correcting = Some(Correcting {
            segment: segment.segment_id.clone(),
            text,
            speaker,
            busy: false,
        });
        self.list.remeasure();
        cx.notify();
    }

    fn save_correction(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(correcting), Some(transcript)) = (&self.correcting, self.transcript.ready())
        else {
            return;
        };
        let Some(known) = self.segment(&correcting.segment) else {
            return;
        };
        let text = correcting.text.read(cx).value().trim().to_owned();
        let speaker = correcting.speaker.read(cx).ids().pop();
        let input = TranscriptEditInput {
            transcript: transcript.id.clone(),
            expected_revision: transcript.revision,
            segment_id: known.segment_id.clone(),
            text: (text != known.text.trim()).then_some(text.clone()),
            confirmed_user_id: (speaker != known.speaker.confirmed_user_id).then_some(speaker),
        };
        if input.text.is_none() && input.confirmed_user_id.is_none() {
            return self.leave_correction(cx);
        }
        if text.is_empty() {
            return;
        }
        if let Some(correcting) = &mut self.correcting {
            correcting.busy = true;
        }
        cx.call_in::<TranscriptEdit>(window, input, |this, answer, window, cx| match answer {
            Ok(_) => {
                this.leave_correction(cx);
                this.read_latest(cx);
            }
            Err(error) => {
                if let Some(correcting) = &mut this.correcting {
                    correcting.busy = false;
                }
                toast_problem(&error, window, cx);
            }
        });
        cx.notify();
    }

    fn leave_correction(&mut self, cx: &mut Context<Self>) {
        self.correcting = None;
        self.list.remeasure();
        cx.notify();
    }

    pub(super) fn draw_row(
        &mut self,
        at: usize,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(segment) = self.rows.get(at).cloned() else {
            return div().into_any_element();
        };
        let paint = cx.paint();
        let id = segment.segment_id.clone();
        let focused = self.focused.as_ref() == Some(&id);
        let correcting = self.correcting.as_ref().filter(|it| it.segment == id);
        let speaker = self.speaker(&segment, cx);
        let who = self.face(&segment);
        let byline = if let Some(user) = who {
            person_chip(&self.names, &id, &user, cx).into_any_element()
        } else {
            div()
                .font_weight(ows_ui::MEDIUM)
                .says(speaker)
                .into_any_element()
        };
        let marks = segment.evidence.as_ref().and_then(|it| it.marks.clone());
        let marks = marks.into_iter().flatten().map(|mark| {
            chip(
                cx.text(&format!("meet.transcript.mark.{mark}")),
                paint.warning_container,
                paint.on_warning_container,
            )
        });
        let marks: Vec<_> = marks.collect();
        let words = match correcting {
            Some(correcting) => self.draw_correcting(correcting, cx).into_any_element(),
            None => div().says(segment.text.clone()).into_any_element(),
        };
        let about = (focused && correcting.is_none()).then(|| self.draw_about(&segment, cx));
        div()
            .pb(px(4.))
            .child(
                row()
                    .id(SharedString::from(id.clone()))
                    .role(Role::Button)
                    .aria_label(segment.text.clone())
                    .relative()
                    .items_start()
                    .gap(px(8.))
                    .p(px(8.))
                    .rounded(px(6.))
                    .cursor_pointer()
                    .map(|row| {
                        if focused {
                            row.bg(paint.surface_container_high)
                        } else {
                            row.hover(|row| row.bg(paint.state_hover))
                        }
                    })
                    .child(
                        column()
                            .flex_1()
                            .min_w_0()
                            .child(
                                row()
                                    .flex_wrap()
                                    .gap(px(8.))
                                    .child(byline)
                                    .child(quiet(clock_of(segment.start_ms), cx))
                                    .children(marks),
                            )
                            .child(words)
                            .children(about),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if this.focused.as_ref() != Some(&id) {
                            this.focused = Some(id.clone());
                            this.list.remeasure();
                            cx.notify();
                        }
                    }))
                    .named(format!("passage {at}")),
            )
            .into_any_element()
    }

    /// What is known about a passage, and what can be done with it. Shown for the one that is chosen.
    fn draw_about(&self, segment: &Segment, cx: &mut Context<Self>) -> Div {
        let confirmed = segment.speaker.confirmed_user_id.as_ref().map(|id| {
            row()
                .gap(px(8.))
                .child(quiet(cx.text("meet.transcript.confirmedSpeaker"), cx))
                .child(person_chip(&self.names, "speaker", id, cx))
        });
        let plays = self.recording.as_ref().map(|recording| {
            let (recording, segment) = (recording.id.clone(), segment.clone());
            small_button("play-passage")
                .icon(glyph("play_arrow").size(px(16.)))
                .worded(cx.text("meet.detail.playFrom"))
                .on_click(cx.listener(move |this, _, window, cx| {
                    let Some(transcript) = this.transcript.ready().cloned() else {
                        return;
                    };
                    play(&recording, Some((&transcript, &segment)), window, cx);
                }))
                .named("play-passage")
        });
        let corrected = segment.clone();
        let corrects = self.may_correct().then(|| {
            small_button("correct")
                .icon(glyph("edit").size(px(16.)))
                .worded(cx.text("meet.transcript.correct"))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.correct(&corrected, window, cx);
                }))
                .named("correct")
        });
        column()
            .gap(px(4.))
            .pt(px(4.))
            .children(confirmed)
            .child(row().gap(px(8.)).children(plays).children(corrects))
    }

    fn draw_correcting(&self, correcting: &Correcting, cx: &mut Context<Self>) -> Div {
        let speaker = &correcting.speaker;
        let clears = (!speaker.read(cx).chosen().is_empty()).then(|| {
            let speaker = speaker.clone();
            icon_button(
                "clear-speaker",
                "person_remove",
                cx.text("meet.transcript.clearSpeaker"),
            )
            .on_click(move |_, window, cx| {
                speaker.update(cx, |speaker, cx| speaker.clear(window, cx));
            })
            .named("clear-speaker")
        });
        let unsaid = correcting.text.read(cx).value().trim().is_empty();
        column()
            .gap(px(8.))
            .child(
                div()
                    .relative()
                    .child(ows_ui::parts::area(&correcting.text, cx))
                    .named("words"),
            )
            .child(field(
                cx.text("meet.transcript.confirmedSpeaker"),
                row()
                    .items_start()
                    .gap(px(4.))
                    .child(
                        div()
                            .relative()
                            .flex_1()
                            .min_w_0()
                            .child(speaker.clone())
                            .named("speaker"),
                    )
                    .children(clears),
                cx,
            ))
            .child(
                row()
                    .gap(px(8.))
                    .child(
                        small_button("save-words")
                            .primary()
                            .icon(glyph("check").size(px(16.)))
                            .worded(cx.text("meet.minutes.save"))
                            .loading(correcting.busy)
                            .waits(unsaid, cx)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.save_correction(window, cx);
                            }))
                            .named("save-words"),
                    )
                    .child(
                        small_button("leave-words")
                            .worded(cx.text("ui.cancel"))
                            .on_click(cx.listener(|this, _, _, cx| this.leave_correction(cx)))
                            .named("leave-words"),
                    ),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::microphone_number;

    #[test]
    fn returning_speakers_keep_their_first_number() {
        let inputs = [
            ("room", Some("a")),
            ("room", Some("b")),
            ("room", Some("a")),
        ];
        assert_eq!(
            inputs.map(|id| microphone_number(inputs.into_iter(), id)),
            [1, 2, 1]
        );
    }
}
