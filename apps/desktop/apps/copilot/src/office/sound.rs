//! A document read aloud, and the slides of a presentation told one by one. The page's are `SpokenDoc.tsx` and
//! `SlideNarration.tsx`.

use super::{Desk, Work, act, acts, notices, preview, run, small};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use gpui::{
    AppContext, Context, Entity, IntoElement, ParentElement, Role, SharedString, Styled, Task,
    Window, div, prelude::*, px,
};
use gpui_component::button::{Button, ButtonVariants};
use ows_api::{
    office::{
        DocSpeak, DocSpeakInput, DocSpokenGet, DocSpokenGetInput, DocSpokenGetOutput, SlideNarrate,
        SlideNarrateInput, SlideNarrateOutput, VersionCurrent, VersionCurrentInput,
    },
    workspace::{TaskGet, TaskGetInput},
};
use ows_ui::{
    Calls, Loaded, MEDIUM, Named, Paints, Route, Sides, Words,
    board::press_first,
    open,
    parts::{Parts, chip, column, row, waiting},
    voice::Player,
};
use std::time::{Duration, Instant};

/// How often it is asked whether the reading is done, and how long.
const OFTEN: Duration = Duration::from_secs(1);
const PATIENCE: Duration = Duration::from_secs(120);
/// How large a recording may be that is played here.
const MOST: u64 = 100 * 1024 * 1024;

pub struct Listen {
    file: String,
    /// What was read aloud before, with the version the document has now.
    kept: Loaded<(DocSpokenGetOutput, Option<i64>)>,
    player: Option<Entity<Player>>,
    asks: Task<()>,
}
impl Work for Listen {
    const TITLE: &'static str = "copilot.spokenDoc.title";

    fn new(file: &str, _: &mut Window, cx: &mut Context<Desk<Self>>) -> Self {
        read(file, cx);
        Self {
            file: file.to_owned(),
            kept: Loaded::Waiting,
            player: None,
            asks: Task::ready(()),
        }
    }
    fn waits(_: &str) -> &'static str {
        "copilot.spokenDoc.generating"
    }
    fn draw(&self, desk: &Desk<Self>, _: &mut Window, cx: &mut Context<Desk<Self>>) -> Parts {
        let intro = small(cx.text("copilot.spokenDoc.intro"), cx).into_any_element();
        let kept = match &self.kept {
            Loaded::Waiting => return vec![intro, waiting(cx).into_any_element()],
            Loaded::Failed(error) => {
                let problem = ows_ui::fields::problem(cx.problem(error), cx);
                return vec![intro, problem.into_any_element()];
            }
            Loaded::Ready(kept) => kept,
        };
        let now = kept.1.unwrap_or(kept.0.source.current_revision);
        let spoken = kept.0.spoken.as_ref().map(|spoken| {
            let paint = cx.paint();
            let file = spoken.file.id.clone();
            let link = Button::new("spoken-file")
                .link()
                .label(SharedString::from(&spoken.file.name))
                .on_click(move |_, window, cx| open(Route::of(["file", &file]), window, cx))
                .named("spoken-file");
            let reads = ("revision", spoken.source_revision.into());
            let count = ("count", spoken.sections.len().into());
            let meta = cx.text_with("copilot.spokenDoc.meta", &[reads.clone(), count]);
            let old = spoken.out_of_date || now != spoken.source_revision;
            let old = old.then(|| {
                div()
                    .id("out-of-date")
                    .role(Role::Status)
                    .relative()
                    .px(px(12.))
                    .py(px(8.))
                    .rounded(px(8.))
                    .bg(paint.error_container)
                    .text_color(paint.on_error_container)
                    .text_size(px(12.))
                    .line_height(px(16.))
                    .says(cx.text_with("copilot.spokenDoc.outOfDate", &[reads]))
                    .named("out-of-date")
            });
            let sections = spoken.sections.iter().map(|section| {
                let heading = match section.heading.is_empty() {
                    false => SharedString::from(&section.heading),
                    true => {
                        let number = [("index", section.index.into())];
                        cx.text_with("copilot.spokenDoc.untitledSection", &number)
                    }
                };
                small(format!("{}. {heading}", section.index), cx)
            });
            preview("spoken", "copilot.spokenDoc.audioCard", cx)
                .gap(px(12.))
                .child(column().child(row().child(link)).child(small(meta, cx)))
                .children(old)
                .children(self.player.clone())
                .child(column().gap(px(4.)).children(sections))
                .named("spoken")
                .into_any_element()
        });
        let words = match spoken {
            Some(_) => "copilot.spokenDoc.update",
            None => "copilot.spokenDoc.create",
        };
        let speak = press_first("speak", words, cx);
        let speak = act(desk, "speak", speak, true, speak_it, cx);
        [Some(intro), spoken, Some(acts([speak]))]
            .into_iter()
            .flatten()
            .collect()
    }
}
/// Reads what was read aloud of a document.
fn read(file: &str, cx: &mut Context<Desk<Listen>>) {
    let of = file.to_owned();
    let work = {
        let id = of.clone();
        move |api: ows_client::Api| {
            let kept = api.call::<DocSpokenGet>(&DocSpokenGetInput { id: id.clone() })?;
            let now = api.call::<VersionCurrent>(&VersionCurrentInput { id })?;
            Ok((kept, now.native_revision))
        }
    };
    cx.work(work, move |desk, kept, cx| {
        let player = match &kept {
            Ok((
                DocSpokenGetOutput {
                    spoken: Some(spoken),
                    ..
                },
                _,
            )) => {
                let (file, kind) = (spoken.file.id.clone(), spoken.media_type.clone());
                let path = format!("/workspace-api/files/{file}/content");
                let fetch = move |api: &ows_client::Api| {
                    let (_, bytes) = api.bytes(&path, MOST)?;
                    Ok((STANDARD.encode(bytes), kind.clone()))
                };
                let page = Route::of(["file", &file]);
                let player = cx.new(|cx| Player::new(None, vec![], fetch, cx).or_in_browser(page));
                Some(player)
            }
            _ => None,
        };
        desk.sheet.change(|work| {
            if work.file == of {
                work.kept.take(kept);
                work.player = player;
            }
        });
        cx.notify();
    });
}
fn speak_it(desk: &mut Desk<Listen>, window: &mut Window, cx: &mut Context<Desk<Listen>>) {
    let speak = |api: &ows_client::Api, id: String| {
        let input = DocSpeakInput {
            id,
            ..Default::default()
        };
        Ok(api.call::<DocSpeak>(&input)?)
    };
    run(desk, "speak", window, cx, speak, |desk, task, _, cx| {
        desk.busy = true;
        wait_for(task.id, Instant::now(), desk, cx);
    });
}
/// Asks what became of the reading until it is known. It goes on in the background when the person leaves.
fn wait_for(task: String, since: Instant, desk: &mut Desk<Listen>, cx: &mut Context<Desk<Listen>>) {
    let asks = cx.spawn(async move |desk, cx| {
        cx.background_executor().timer(OFTEN).await;
        let _ = desk.update(cx, |desk: &mut Desk<Listen>, cx| {
            let input = TaskGetInput { id: task.clone() };
            let of = desk.sheet.of.clone();
            cx.call::<TaskGet>(input, move |desk, answer, cx| {
                if desk.sheet.of != of {
                    return;
                }
                let failed = match answer {
                    Err(error) => Some(cx.problem(&error)),
                    Ok(known) => match known.state.as_str() {
                        "done" => None,
                        "failed" => {
                            let why = known.error.and_then(|error| error.message);
                            Some(
                                why.map_or_else(|| cx.text("copilot.spokenDoc.failed"), Into::into),
                            )
                        }
                        "cancelled" => Some(cx.text("copilot.spokenDoc.cancelled")),
                        _ if since.elapsed() > PATIENCE => {
                            Some(cx.text("copilot.spokenDoc.timeout"))
                        }
                        _ => return wait_for(task, since, desk, cx),
                    },
                };
                desk.busy = false;
                match failed {
                    Some(words) => desk.sheet.fails(words),
                    None => {
                        if let Some(of) = &of {
                            read(of, cx);
                        }
                    }
                }
                cx.notify();
            });
        });
    });
    desk.sheet.change(|work| work.asks = asks);
}

/// Every slide with what is said to it, and the sound of it.
pub struct Narrate {
    made: Option<(SlideNarrateOutput, Vec<Option<Entity<Player>>>)>,
}
impl Work for Narrate {
    const TITLE: &'static str = "copilot.slideNarration.title";

    fn new(_: &str, _: &mut Window, _: &mut Context<Desk<Self>>) -> Self {
        Self { made: None }
    }
    fn waits(_: &str) -> &'static str {
        "copilot.slideNarration.generating"
    }
    fn draw(&self, desk: &Desk<Self>, _: &mut Window, cx: &mut Context<Desk<Self>>) -> Parts {
        let paint = cx.paint();
        let intro = small(cx.text("copilot.slideNarration.intro"), cx).into_any_element();
        let mut parts = vec![intro];
        for (slide, player) in self
            .made
            .iter()
            .flat_map(|(made, players)| made.slides.iter().zip(players))
        {
            let given = [
                ("number", slide.number.into()),
                ("title", (&slide.title).into()),
            ];
            let from = match slide.source.as_str() {
                "notes" => "copilot.slideNarration.fromNotes",
                _ => "copilot.slideNarration.fromSlide",
            };
            let (ground, ink) = (paint.secondary_container, paint.on_secondary_container);
            let heading = cx.text_with("copilot.slideNarration.slideHeading", &given);
            let heading = row()
                .w_full()
                .flex_wrap()
                .gap(px(8.))
                .child(div().min_w_0().font_weight(MEDIUM).says(heading))
                .child(chip(cx.text(from), ground, ink));
            let told = preview("told", "copilot.slideNarration.list", cx)
                .id(("told", slide.number as usize))
                .gap(px(12.))
                .child(heading)
                .child(SharedString::from(&slide.script))
                .children(player.clone())
                .named(format!("told {}", slide.number));
            parts.push(told.into_any_element());
        }
        let noted = self
            .made
            .as_ref()
            .and_then(|(made, _)| made.notices.as_ref());
        parts.extend(
            notices(noted, cx)
                .into_iter()
                .map(IntoElement::into_any_element),
        );
        let words = match self.made {
            Some(_) => "copilot.slideNarration.again",
            None => "copilot.slideNarration.generate",
        };
        let tell = press_first("narrate", words, cx);
        parts.push(acts([act(desk, "narrate", tell, true, tell_it, cx)]));
        parts
    }
}
fn tell_it(desk: &mut Desk<Narrate>, window: &mut Window, cx: &mut Context<Desk<Narrate>>) {
    let tell = |api: &ows_client::Api, id: String| {
        let input = SlideNarrateInput {
            id,
            ..Default::default()
        };
        Ok(api.call::<SlideNarrate>(&input)?)
    };
    run(
        desk,
        "narrate",
        window,
        cx,
        tell,
        |desk, mut made, _, cx| {
            let players = made.slides.iter_mut().map(|slide| {
                let audio = slide.audio.take()?;
                let kind = slide
                    .media_type
                    .clone()
                    .unwrap_or_else(|| "audio/wav".into());
                let fetch = move |_: &ows_client::Api| Ok((audio.clone(), kind.clone()));
                Some(cx.new(|cx| Player::new(None, vec![], fetch, cx)))
            });
            let players = players.collect();
            desk.sheet.change(|work| work.made = Some((made, players)));
        },
    );
}
