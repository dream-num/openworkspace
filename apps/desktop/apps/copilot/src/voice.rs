//! How the person speaks to Copilot and how it answers aloud. Dictation is in the browser. What is set here holds
//! there as well.

mod shortcut;

use crate::setting::{WIDE, setting, settings, under};
use gpui::{
    AnyElement, App, AppContext, Context, Div, Entity, FontWeight, IntoElement, ParentElement,
    Role, SharedString, Styled, Window, div, prelude::*, px,
};
use gpui_component::{
    Disableable,
    input::{InputEvent, InputState},
};
use ows_api::{
    copilot::{SpeechGet, SpeechGetInput, SpeechGetOutput, SpeechSet, SpeechSetInput},
    models::{VoiceGet, VoiceGetInput, VoiceGetOutput, VoiceSet, VoiceSetInput},
};
use ows_client::Api;
use ows_ui::{
    MEDIUM, Named, Paints, Route, Sides, Words,
    board::{Board, Body, Reading, Sheet, press, reading},
    cards::{Tone, note},
    checkbox::Checkbox,
    cut::cut,
    fields::hint,
    parts::{Off, column, field, input, row, symbol, toast},
    pick::choice_field,
    workspace::open_in_browser,
};

/// `COPILOT_VOICE_USE` of platform/core/src/voice.ts.
pub const USE: &str = concat!("copilot.", "voice");
/// The longest silence that ends what is said, in seconds.
const LONGEST: i64 = 10;

pub struct Voice {
    language: Entity<InputState>,
    /// The language that is kept, once it is read.
    kept: Option<String>,
    /// The shortcut is being pressed, and what was pressed last can be none.
    records: Option<shortcut::Records>,
    refused: bool,
}

impl Voice {
    pub fn new(window: &mut Window, cx: &mut Context<Board<Self>>) -> Self {
        let hint = cx.text("copilot.settings.voice.languagePlaceholder");
        let language = cx.new(|cx| InputState::new(window, cx).placeholder(hint));
        // It is kept when the person is done with it, without a button.
        cx.subscribe_in(&language, window, |board, language, event, window, cx| {
            if !matches!(event, InputEvent::Blur | InputEvent::PressEnter { .. }) {
                return;
            }
            let written = language.read(cx).value().trim().to_owned();
            let kept = board.sheet.kept.as_ref();
            if kept.is_none_or(|kept| *kept == written) {
                return;
            }
            board.sheet.kept = Some(written.clone());
            let language = Some((!written.is_empty()).then_some(written));
            let input = VoiceSetInput {
                language,
                ..chosen()
            };
            set(board, input, window, cx);
        })
        .detach();
        Self {
            language,
            kept: None,
            records: None,
            refused: false,
        }
    }
}

/// Nothing set yet, for what is dictated to the assistant.
fn chosen() -> VoiceSetInput {
    VoiceSetInput {
        r#use: USE.into(),
        ..Default::default()
    }
}
fn set(
    board: &mut Board<Voice>,
    input: VoiceSetInput,
    window: &mut Window,
    cx: &mut Context<Board<Voice>>,
) {
    let work = move |api: &Api| api.call::<VoiceSet>(&input);
    board.act_then(window, cx, work, |_, _, window, cx| {
        toast(cx.text("copilot.settings.voice.saved"), window, cx);
        // The workspace has no event for it, and the star would still name the key of before.
        crate::summon::again(cx);
    });
}

pub struct Heard {
    voice: VoiceGetOutput,
    speech: SpeechGetOutput,
}

impl Sheet for Voice {
    type Read = Heard;
    const FOLLOWS: &'static [&'static str] = &["models."];

    fn read(&self, _: &Route, _: &App) -> Reading<Heard> {
        reading(|api| {
            let input = VoiceGetInput {
                r#use: USE.into(),
                ..Default::default()
            };
            Ok(Heard {
                voice: api.call::<VoiceGet>(&input)?,
                speech: api.call::<SpeechGet>(&SpeechGetInput::default())?,
            })
        })
    }
    fn title(&self, _: Option<&Heard>, cx: &App) -> SharedString {
        cx.text("copilot.settings.tab.voice")
    }
    fn width(&self) -> f32 {
        WIDE
    }

    fn draw(
        board: &Board<Self>,
        read: &Heard,
        window: &mut Window,
        cx: &mut Context<Board<Self>>,
    ) -> Body {
        if board.sheet.kept.is_none() {
            let language = read.voice.language.clone().unwrap_or_default();
            cx.defer_in(window, move |board, window, cx| {
                board.sheet.kept = Some(language.clone());
                let field = board.sheet.language.clone();
                field.update(cx, |field, cx| field.set_value(language, window, cx));
            });
        }
        let parts = vec![
            dictation(board, &read.voice, cx),
            shortcut::draw(board, &read.voice, cx),
            reading_aloud(board, &read.speech, cx),
        ];
        Body::Parts(vec![settings(parts, cx)])
    }
}

fn dictation(
    board: &Board<Voice>,
    voice: &VoiceGetOutput,
    cx: &mut Context<Board<Voice>>,
) -> AnyElement {
    let missing = (voice.state != "ready").then(|| {
        let reason = voice.reason.as_ref().map(SharedString::from);
        let reason = reason.unwrap_or_else(|| cx.text("copilot.hear.unavailable"));
        under(note("info", reason, Tone::Look, cx))
    });
    // Without a speech model of the workspace there is the one of the browser.
    let native = voice.state == "ready" && voice.engine.as_deref() == Some("server");
    let speak = (!native).then(|| {
        press("speak", "copilot.own.speak", cx)
            .on_click(|_, _, cx| open_in_browser(&Route::of(["copilot"]), cx))
            .into_any_element()
    });
    // What the organization decides is told and cannot be chosen.
    let locked = |may: bool| (!may).then(|| hint(cx.text("copilot.read.locked"), cx));
    let label = cx.text("copilot.hear.language");
    let language = input(&board.sheet.language, cx)
        .aria_label(label.clone())
        .off(board.busy, cx);
    let language = div().relative().child(language).named("language");
    let language =
        field(label, language, cx).child(hint(cx.text("copilot.settings.voice.languageHint"), cx));
    let ways = ["review", "send"];
    let ways = ways.map(|way| (way.to_owned(), cx.text(&format!("copilot.hear.{way}"))));
    let ending = one(
        "ending",
        &voice.ending,
        ways.into(),
        voice.may.ending,
        cx,
        {
            |ending| VoiceSetInput {
                ending: Some(Some(ending)),
                ..chosen()
            }
        },
    );
    let ending = field(cx.text("copilot.hear.ending"), ending, cx);
    let seconds = (0..=LONGEST).map(|count| {
        let given = [("count", count.into())];
        let name = match count {
            0 => cx.text("copilot.hear.never"),
            _ => cx.text_with("copilot.settings.voice.seconds", &given),
        };
        (count, name)
    });
    let silence = voice.silence_seconds as i64;
    let silence = one(
        "silence",
        &silence,
        seconds.collect(),
        voice.may.silence,
        cx,
        {
            |seconds| VoiceSetInput {
                silence_seconds: Some(Some(seconds)),
                ..chosen()
            }
        },
    );
    let silence = field(cx.text("copilot.hear.silence"), silence, cx);
    let fields = column()
        .pt(px(10.))
        .gap(px(16.))
        .max_w(px(440.))
        .child(language)
        .child(ending.children(locked(voice.may.ending)))
        .child(silence.children(locked(voice.may.silence)));
    let title = cx.text("copilot.settings.voice.dictationTitle");
    let lead = cx.text("copilot.settings.voice.dictationIntro");
    setting("mic", title, Some(lead), speak.into_iter().collect(), cx)
        .children(missing)
        .child(under(fields))
        .into_any_element()
}

/// One of several values, kept as soon as it is chosen.
fn one<T: Clone + PartialEq + 'static>(
    name: &'static str,
    value: &T,
    choices: Vec<(T, SharedString)>,
    may: bool,
    cx: &Context<Board<Voice>>,
    input: impl Fn(T) -> VoiceSetInput + Clone + 'static,
) -> AnyElement {
    if !may {
        let set = choices.iter().find(|(one, _)| one == value);
        let set = set.map(|(_, name)| name.clone()).unwrap_or_default();
        return settled(name, set, cx);
    }
    let board = cx.entity();
    choice_field(name, value, choices, move |value, window, cx| {
        let input = input(value);
        board.update(cx, |board, cx| set(board, input, window, cx));
    })
    .into_any_element()
}
/// The same where nothing can be chosen now, as the page draws it.
fn settled(name: &'static str, words: SharedString, cx: &App) -> AnyElement {
    let paint = cx.paint();
    row()
        .id(name)
        .role(Role::ComboBox)
        .aria_label(words.clone())
        .w_full()
        .h(px(36.))
        .ps(px(12.))
        .pe(px(10.))
        .gap(px(8.))
        .rounded(px(4.))
        .border_1()
        .border_color(paint.outline)
        .bg(paint.surface_container)
        .text_color(paint.on_surface_disabled)
        .child(div().flex_1().min_w_0().child(cut(words)))
        .child(symbol("arrow_drop_down").size(px(16.)).flex_none())
        .into_any_element()
}

fn reading_aloud(
    board: &Board<Voice>,
    speech: &SpeechGetOutput,
    cx: &mut Context<Board<Voice>>,
) -> AnyElement {
    let choose = cx.listener(|board: &mut Board<Voice>, on: &bool, window, cx| {
        let input = SpeechSetInput {
            read_aloud: Some(*on),
        };
        board.act("copilot.settings.voice.saved", window, cx, move |api| {
            api.call::<SpeechSet>(&input)
        });
    });
    let may = speech.may.read_aloud;
    let words = "copilot.read.always";
    let off = board.busy || !may;
    let locked = (!may).then_some("copilot.read.locked");
    let always = toggle(
        "read-aloud",
        words,
        locked,
        speech.read_aloud,
        off,
        choose,
        cx,
    );
    let title = cx.text("copilot.settings.voice.readingTitle");
    let lead = cx.text("copilot.settings.voice.readingIntro");
    setting("volume_up", title, Some(lead), vec![], cx)
        .child(under(always.max_w(px(440.)).mt(px(10.))))
        .into_any_element()
}

/// Something that is on or off in a line of its own, with what it does under its name.
fn toggle(
    name: &'static str,
    text: &str,
    lead: Option<&str>,
    on: bool,
    off: bool,
    set: impl Fn(&bool, &mut Window, &mut App) + 'static,
    cx: &App,
) -> Div {
    let paint = cx.paint();
    let lead = lead.map(|lead| {
        div()
            .font_weight(FontWeight::NORMAL)
            .text_size(px(12.))
            .line_height(px(16.))
            .text_color(paint.on_surface_variant)
            .says(cx.text(lead))
    });
    let tick = Checkbox::new(name)
        .label(cx.text(text))
        .checked(on)
        .disabled(off)
        .on_change(set)
        .gap(px(10.))
        .px(px(14.))
        .py(px(12.))
        .children(lead);
    div()
        .relative()
        .w_full()
        .rounded(px(12.))
        .border_1()
        .border_color(paint.outline_variant)
        .bg(paint.surface)
        .font_weight(MEDIUM)
        .child(tick)
        .named(name)
}
