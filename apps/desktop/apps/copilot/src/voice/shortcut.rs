//! The key that one holds to talk to one's agent, and whether it makes a sound (`AssistantSettings.tsx` of the page).
//! What the key does here and not there is said under it.

use super::{Voice, chosen, one, set, toggle};
use crate::{
    said::chip,
    setting::{setting, under},
};
use gpui::{
    AnyElement, App, Context, IntoElement, ParentElement, Role, SharedString, Styled, Window, div,
    prelude::*, px,
};
use gpui_component::ActiveTheme;
use ows_api::models::{VoiceGetOutput, VoiceSetInput};
use ows_ui::{
    Named, Paints, Sides, Words,
    board::Board,
    cards::{Tone, note},
    fields::hint,
    parts::{column, field, row},
    voice::{
        cues::{Channel, Cue, Cues, play},
        shortcut::{DEFAULT, OFF, PRESETS, Recorded, Shortcut},
        summon::Summon,
    },
};

/// The next key that is pressed is the new one. Whoever leaves the settings presses none.
pub struct Records(Summon);
impl Drop for Records {
    fn drop(&mut self) {
        self.0.record_no_more();
    }
}

fn name(shortcut: &str, cx: &App) -> SharedString {
    match Shortcut::of(shortcut) {
        Some(shortcut) => shortcut.label(cfg!(target_os = "macos")).into(),
        None => cx.text("copilot.settings.voice.shortcutOff"),
    }
}
fn chooses(shortcut: Option<String>) -> VoiceSetInput {
    VoiceSetInput {
        shortcut: Some(shortcut),
        ..chosen()
    }
}

fn record(board: &mut Board<Voice>, window: &mut Window, cx: &mut Context<Board<Voice>>) {
    board.sheet.refused = false;
    if board.sheet.records.take().is_some() {
        return cx.notify();
    }
    let summon = Summon::of(cx);
    let (this, place) = (cx.weak_entity(), window.window_handle());
    summon.record(
        move |recorded, cx| {
            let _ = place.update(cx, |_, window, cx| {
                this.update(cx, |board, cx| {
                    board.sheet.refused = recorded == Recorded::Refused;
                    if !board.sheet.refused {
                        board.sheet.records = None;
                    }
                    if let Recorded::Is(shortcut) = recorded {
                        set(board, chooses(Some(shortcut)), window, cx);
                    }
                    cx.notify();
                })
            });
        },
        cx,
    );
    board.sheet.records = Some(Records(summon));
    cx.notify();
}

pub fn draw(
    board: &Board<Voice>,
    voice: &VoiceGetOutput,
    cx: &mut Context<Board<Voice>>,
) -> AnyElement {
    let paint = cx.paint();
    let ready = voice.state == "ready" && voice.engine.as_deref() == Some("server");
    let missing = (!ready).then(|| {
        let words = cx.text("copilot.settings.voice.summonNeedsModel");
        under(note("info", words, Tone::Plain, cx))
    });
    let now = voice.shortcut.as_deref().unwrap_or(DEFAULT).to_owned();
    let records = board.sheet.records.is_some();
    let own = (!PRESETS.contains(&now.as_str())).then_some(now.as_str());
    // One of the person's own stands before "Off".
    let before = PRESETS.into_iter().filter(|one| *one != OFF);
    let choices = before.chain(own).chain([OFF]);
    let choices = choices.map(|one| {
        let words = match one {
            DEFAULT => {
                let given = [("key", name(one, cx).into())];
                cx.text_with("copilot.settings.voice.shortcutDefault", &given)
            }
            _ => name(one, cx),
        };
        (one.to_owned(), words)
    });
    let may = !board.busy && !records;
    let choice = one("shortcut", &now, choices.collect(), may, cx, |shortcut| {
        chooses(Some(shortcut))
    });
    let key = div()
        .along()
        .items_center()
        .min_h(px(28.))
        .px(px(10.))
        .py(px(2.))
        .rounded(px(8.))
        .border_1()
        .border_color(paint.outline_variant)
        .bg(paint.surface_container_low)
        .font_family(cx.theme().mono_font_family.clone())
        .text_size(px(12.))
        .line_height(px(16.))
        .child(name(&now, cx));
    let words = match records {
        true => "copilot.settings.voice.shortcutListening",
        false => "copilot.settings.voice.shortcutRecord",
    };
    // The page's chip, as wide as the field.
    let busy = board.busy;
    let wide = |name: &'static str, words: &str, cx: &App| {
        let words = cx.text(words);
        let chip = chip(name, cx).w_full().aria_label(words.clone());
        let chip = chip.when(busy, |chip| chip.opacity(0.48));
        chip.says(words).named(name)
    };
    let record = wide("record-shortcut", words, cx)
        .aria_toggled(records.into())
        .on_click(cx.listener(move |board, _, window, cx| {
            if !busy {
                record(board, window, cx);
            }
        }));
    let reset = (now != DEFAULT && !records).then(|| {
        let words = "copilot.settings.voice.shortcutReset";
        wide("reset-shortcut", words, cx).on_click(cx.listener(move |board, _, window, cx| {
            if !busy {
                board.sheet.refused = false;
                set(board, chooses(None), window, cx);
            }
        }))
    });
    let keys = row().flex_wrap().gap(px(8.)).pt(px(6.));
    let keys = keys.child(key).child(record).children(reset);
    // What the page says of its key, and what does not hold on this computer.
    let knows = Summon::of(cx).knows(cx);
    let holds = [
        ("copilot.settings.voice.shortcutHint", true),
        ("copilot.shortcut.window", true),
        ("copilot.shortcut.sides", !knows.sides),
        ("copilot.shortcut.pages", !knows.pages),
    ];
    let holds = holds.into_iter().filter(|(_, says)| *says);
    let holds = holds.map(|(id, _)| hint(cx.text(id), cx));
    let refused = board.sheet.refused.then(|| {
        let words = cx.text("copilot.settings.voice.shortcutInvalid");
        div()
            .id("refused")
            .role(Role::Alert)
            .mx(px(16.))
            .px(px(12.))
            .py(px(8.))
            .rounded(px(8.))
            .bg(paint.error_container)
            .text_color(paint.on_error_container)
            .text_size(px(13.))
            .line_height(px(20.))
            .says(words)
    });
    let label = cx.text("copilot.settings.voice.shortcutLabel");
    let shortcut = field(label, choice, cx)
        .child(keys)
        .children(holds)
        .children(refused);

    let sounds = Cues::of(cx).read(cx).is_on(Channel::Voice);
    let sounds = toggle(
        "voice-sounds",
        "copilot.settings.voice.soundCue",
        Some("copilot.settings.voice.soundCueHint"),
        sounds,
        false,
        cx.listener(|_, on: &bool, _, cx| {
            Cues::of(cx).update(cx, |cues, cx| cues.turn(Channel::Voice, *on, cx));
            if *on {
                play(Cue::VoiceStart, cx);
            }
            cx.notify();
        }),
        cx,
    );
    let fields = column().pt(px(10.)).gap(px(16.)).max_w(px(440.));
    let fields = fields.child(shortcut).child(sounds);
    let title = cx.text("copilot.settings.voice.summonTitle");
    let lead = cx.text("copilot.settings.voice.summonIntro");
    setting("keyboard", title, Some(lead), vec![], cx)
        .children(missing)
        .child(under(fields))
        .relative()
        .named("voice-shortcut")
        .into_any_element()
}
