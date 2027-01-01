//! How the transcript is drawn: its search, its revisions, its passages, or why there are none.

use super::{Shown, Speech};
use crate::{
    after::{being_made, source::How},
    page::{
        names::chip as person_chip,
        parts::{link, note, section, trouble},
    },
};
use gpui::{
    AnyElement, Context, Div, IntoElement, ParentElement, Render, SharedString, Styled, Window,
    div, list, px,
};
use gpui_component::{Disableable, button::ButtonVariants, menu::DropdownMenu};
use ows_api::transcription::transcript_get::Transcript;
use ows_ui::{
    Loaded, Named, Route, When, Words, Workspace, open,
    parts::{
        button, column, empty, failed, icon_button, menu_item, quiet, row, small_input, symbol,
        waiting_rows,
    },
    share::{Shared, manage},
};

impl Speech {
    /// What there is to say while there are no passages, or not all of them.
    fn status(&self, transcript: &Transcript, cx: &mut Context<Self>) -> SharedString {
        let task = self.task.as_ref();
        let state = task.map_or("", |task| task.state.as_str());
        if state == "queued"
            && let Some(position) = task.and_then(|task| task.position)
        {
            let count = [("count", position.into())];
            return cx.text_with("meet.transcript.queuePosition", &count);
        }
        if matches!(state, "waiting" | "retrying")
            && let Some(after) = task.and_then(|task| task.run_after)
        {
            let time = [("time", cx.long(after as i64).to_string().into())];
            return cx.text_with("meet.transcript.tryAgainAt", &time);
        }
        let state = if state == "running" {
            state
        } else {
            &transcript.state
        };
        cx.text(&format!("meet.transcript.state.{state}"))
    }

    fn draw_menu(&self, transcript: &Transcript, cx: &mut Context<Self>) -> Option<AnyElement> {
        let may = transcript.you.as_ref().is_some_and(|you| you.export);
        let filed = transcript.drive_file.clone();
        if transcript.state != "ready" || !(may || filed.is_some()) {
            return None;
        }
        let this = cx.entity();
        let button = icon_button("transcript-more", "more_vert", cx.text("meet.home.options"));
        let menu = button.dropdown_menu(move |mut menu, _, cx| {
            if may {
                let (exported, saved) = (this.clone(), this.clone());
                let save = if filed.is_some() {
                    "meet.transcript.updateDrive"
                } else {
                    "meet.transcript.saveToDrive"
                };
                menu = menu
                    .item(
                        menu_item("subtitles", "download", cx.text("meet.transcript.download"))
                            .on_click(move |_, window, cx| {
                                exported.update(cx, |this, cx| this.export(window, cx));
                            }),
                    )
                    .item(
                        menu_item("to-drive", "description", cx.text(save)).on_click(
                            move |_, window, cx| saved.update(cx, |this, cx| this.file(window, cx)),
                        ),
                    );
                // The document is a file of Drive like any other. Whoever is added may read it at first.
                if let Some(file) = &filed {
                    let shared = Shared::new(&file.file, "doc", &file.name).role("viewer");
                    let label = cx.text("meet.transcript.shareDocument");
                    menu = menu.item(
                        menu_item("share-document", "group", label)
                            .on_click(move |_, window, cx| manage(shared.clone(), window, cx)),
                    );
                }
            }
            if let Some(file) = &filed {
                let route = Route::of(["file", &file.file]);
                let name = [("name", (&file.name).into())];
                menu = menu.item(
                    menu_item(
                        "in-drive",
                        "open_in_new",
                        cx.text_with("meet.transcript.openInDrive", &name),
                    )
                    .on_click(move |_, window, cx| open(route.clone(), window, cx)),
                );
            }
            menu
        });
        let named = div().relative().child(menu).named("transcript-more");
        Some(named.into_any_element())
    }

    fn draw_revisions(&self, transcript: &Transcript, cx: &mut Context<Self>) -> Option<Div> {
        let (first, latest) = (transcript.original_revision?, transcript.latest_revision?);
        let now = transcript.revision;
        if first == latest {
            return None;
        }
        let text = if now == first {
            cx.text("meet.transcript.original")
        } else {
            cx.text_with("meet.transcript.version", &[("revision", now.into())])
        };
        let by = transcript.edited.as_ref().map(|edited| {
            row()
                .gap(px(4.))
                .child(quiet(cx.text("meet.transcript.editedBy"), cx))
                .child(person_chip(&self.names, "edited", &edited.by, cx))
        });
        let step = |id: &'static str, icon, label, to: i64, can: bool, cx: &mut Context<Self>| {
            icon_button(id, icon, cx.text(label))
                .disabled(!can)
                .on_click(cx.listener(move |this, _, _, cx| this.turn_to(to, cx)))
                .named(id)
        };
        Some(
            row()
                .gap(px(4.))
                .child(quiet(text, cx))
                .children(by)
                .child(div().flex_1())
                .child(step(
                    "revision-before",
                    "chevron_left",
                    "meet.transcript.previous",
                    now - 1,
                    now > first,
                    cx,
                ))
                .child(step(
                    "revision-after",
                    "chevron_right",
                    "meet.transcript.next",
                    now + 1,
                    now < latest,
                    cx,
                )),
        )
    }

    fn draw_notices(&self, transcript: &Transcript, cx: &mut Context<Self>) -> Vec<Div> {
        let mut notices = vec![];
        match self.how {
            Some(How::Moved) => notices.push("meet.transcript.passageMoved"),
            Some(How::Changed) => notices.push("meet.transcript.passageChanged"),
            _ => {}
        }
        if transcript
            .latest_revision
            .is_some_and(|it| it > transcript.revision)
        {
            notices.push("meet.transcript.older");
        }
        let notices = notices.into_iter();
        notices.map(|id| note("info", cx.text(id), cx)).collect()
    }

    fn draw_search(&self, cx: &mut Context<Self>) -> Div {
        let more = match &self.shown {
            Shown::Matching { next: Some(_), .. } => Some(
                link(
                    "more-matches",
                    cx.text("meet.transcript.moreMatches"),
                    cx.listener(|this, _, _, cx| this.find_more(cx)),
                    cx,
                )
                .named("more-matches"),
            ),
            _ => None,
        };
        let clears = matches!(self.shown, Shown::Matching { .. }).then(|| {
            icon_button(
                "clear-search",
                "close",
                cx.text("meet.transcript.clearSearch"),
            )
            .on_click(cx.listener(|this, _, window, cx| {
                this.search
                    .update(cx, |search, cx| search.set_value("", window, cx));
                this.show_all(cx);
            }))
            .named("clear-search")
        });
        column()
            .gap(px(8.))
            .child(
                row()
                    .gap(px(4.))
                    .child(
                        div()
                            .relative()
                            .flex_1()
                            .min_w_0()
                            .child(
                                small_input(&self.search, cx)
                                    .prefix(symbol("search").size(px(18.))),
                            )
                            .named("find"),
                    )
                    .children(clears),
            )
            .children(self.unsearched.clone().map(|why| trouble(why, cx)))
            .children(more)
    }

    /// Where there is no transcript: why, or a way to have one made.
    fn draw_none(&self, cx: &mut Context<Self>) -> AnyElement {
        let recording = self.recording.as_ref();
        if let Some(recording) = recording.filter(|recording| being_made(recording)) {
            let says = match recording.state.as_str() {
                "finalizing" => "meet.recording.saving",
                _ => "meet.detail.stillRecording",
            };
            return empty("screen_record", cx.text(says), None, cx).into_any_element();
        }
        if !self.looked {
            let comes = self.comes();
            let text =
                comes.then(|| note("schedule", cx.text("meet.recording.preparingNotes"), cx));
            return column()
                .p(px(16.))
                .children(text)
                .child(waiting_rows(5))
                .into_any_element();
        }
        let role = recording.and_then(|it| it.you.role.as_deref());
        let heard = recording.is_some_and(|recording| {
            let mut tracks = recording.tracks.iter();
            tracks.any(|it| it.source == "microphone")
        });
        let lost = recording.is_some_and(|recording| recording.state == "failed");
        let original = recording.is_some_and(|recording| {
            recording.tracks.iter().any(|track| {
                track.source == "microphone"
                    && (track.object.is_some()
                        || track.segments.iter().any(|part| part.object.is_some()))
            })
        });
        let may = (role == Some("owner")
            || (original && matches!(role, Some("manager" | "editor"))))
            && !lost
            && Workspace::of(cx).has("transcription");
        if !may || !heard {
            let text = match (heard, role) {
                (false, _) => "meet.recording.noMicrophone",
                (true, Some("owner")) => "meet.detail.noTranscript",
                // The workspace names only the transcript that the person asked for. There may be another one.
                (true, _) => "meet.detail.noTranscriptForYou",
            };
            return empty("audio_file", cx.text(text), None, cx)
                .relative()
                .named("no-transcript")
                .into_any_element();
        }
        let full = recording.and_then(|it| it.transcription.as_deref()) == Some("queue_full");
        let lead = if full {
            "meet.transcript.queueFull"
        } else {
            "meet.transcript.destination"
        };
        empty(
            "audio_file",
            cx.text("meet.detail.noTranscript"),
            Some(cx.text(lead)),
            cx,
        )
        .child(
            button("generate-transcript")
                .primary()
                .label(cx.text("meet.transcript.generate"))
                .loading(self.busy)
                .on_click(cx.listener(|this, _, window, cx| this.create(window, cx)))
                .named("generate-transcript"),
        )
        .into_any_element()
    }

    fn draw_body(&self, transcript: &Transcript, cx: &mut Context<Self>) -> AnyElement {
        if self.rows.is_empty() {
            let text = match (&self.shown, transcript.state.as_str()) {
                (Shown::Matching { .. }, _) => cx.text("meet.transcript.noMatches"),
                (_, "ready") => cx.text("meet.transcript.silence"),
                _ => self.status(transcript, cx),
            };
            return empty("audio_file", text, None, cx)
                .relative()
                .named("transcript-empty")
                .into_any_element();
        }
        let partial = (transcript.state != "ready").then(|| {
            div()
                .px(px(16.))
                .pb(px(8.))
                .child(trouble(self.status(transcript, cx), cx))
        });
        column()
            .size_full()
            .children(partial)
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .px(px(8.))
                    .child(list(self.list.clone(), cx.processor(Self::draw_row)).size_full()),
            )
            .into_any_element()
    }
}

impl Render for Speech {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let body = match &self.transcript {
            Loaded::Failed(error) => {
                let again = cx.listener(|this, _, _, cx| {
                    this.transcript = Loaded::Waiting;
                    match this.id {
                        Some(_) => this.read(cx),
                        None => this.look(cx),
                    }
                    cx.notify();
                });
                failed(error, again, cx).into_any_element()
            }
            _ if self.id.is_none() => self.draw_none(cx),
            Loaded::Waiting => waiting_rows(6).into_any_element(),
            Loaded::Ready(transcript) => self.draw_body(&transcript.clone(), cx),
        };
        let known = self.transcript.ready().cloned();
        let ready = known.as_ref().filter(|it| it.state == "ready");
        let searches = ready.is_some_and(|it| !it.segments.is_empty());
        let menu = ready.and_then(|it| self.draw_menu(it, cx));
        let revisions = ready.and_then(|it| self.draw_revisions(it, cx));
        let notices = ready
            .map(|it| self.draw_notices(it, cx))
            .unwrap_or_default();
        column()
            .size_full()
            .child(
                column()
                    .flex_none()
                    .px(px(16.))
                    .pb(px(8.))
                    .child(
                        row()
                            .h(px(44.))
                            .child(
                                div()
                                    .flex_1()
                                    .child(section(cx.text("meet.transcript.title"))),
                            )
                            .children(menu),
                    )
                    .children(revisions)
                    .children(notices)
                    .children(searches.then(|| self.draw_search(cx))),
            )
            .child(div().flex_1().min_h_0().child(body))
    }
}
