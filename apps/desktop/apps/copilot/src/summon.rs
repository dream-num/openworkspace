//! Talking to one's own agent from anywhere: the capsule at the foot of the window, which is there while the shortcut or
//! the star is held. What was said goes to the agent when it is let go, and the assistant's panel opens with it. The
//! page's is `modules/copilot/client/VoiceSummon.tsx`; `ows_ui::voice::summon` hears the key and the star.

mod about;
mod drawn;

use crate::{
    composer::Message,
    on_screen::{self, OnScreen},
    talk::Talk,
    voice::USE,
    who::Who,
};
use futures_channel::mpsc;
use futures_util::StreamExt;
use gpui::{
    AnyView, App, AppContext, Context, Entity, Global, IntoElement, Render, SharedString,
    Subscription, Task, WeakEntity, Window, WindowId,
};
use ows_api::models::{VoiceGet, VoiceGetInput, VoiceGetOutput, VoiceTidy, VoiceTidyInput};
use ows_client::{
    CallError,
    dictation::{Asked, Session, Speaker, Told, listen},
};
use ows_ui::{
    Calls, Route, Words, Workspace,
    beside::{self, Now},
    voice::{
        Act, Heard, Held, Mute, RATE,
        cues::{Cue, Cues, play},
        level,
        shortcut::{DEFAULT, Shortcut},
        silence, sound,
        summon::{Shown, Star, Summon},
    },
};
use std::time::Duration;

/// What is louder than this is speech.
const LOUD: f32 = 0.018;
/// The voice is looked at in pieces of 40 ms.
const PIECE: usize = RATE as usize / 25;
/// How long the capsule takes to go to the panel, and how long a notice stays.
const GOES: Duration = Duration::from_millis(240);
const STAYS: Duration = Duration::from_millis(4200);
/// How often it is looked what is selected.
const LOOKS: Duration = Duration::from_millis(800);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Phase {
    #[default]
    Idle,
    /// The microphone and the model are on their way. One may speak already.
    Starting,
    Listening,
    /// It listens with nothing held.
    Locked,
    /// The last words are awaited.
    Transcribing,
    /// The organization has the words tidied.
    Polishing,
    /// They go to the panel.
    Handoff,
}
impl Phase {
    fn is_busy(self) -> bool {
        matches!(self, Self::Transcribing | Self::Polishing | Self::Handoff)
    }
    fn hears(self) -> bool {
        matches!(self, Self::Starting | Self::Listening | Self::Locked)
    }
    fn text(self) -> &'static str {
        match self {
            Self::Starting => "copilot.hear.starting",
            Self::Idle | Self::Listening => "copilot.voiceSummon.listening",
            Self::Locked => "copilot.voiceSummon.locked",
            Self::Transcribing => "copilot.hear.transcribing",
            Self::Polishing => "copilot.voiceSummon.polishing",
            Self::Handoff => "copilot.voiceSummon.sending",
        }
    }
}

/// What was said and how, for the conversation that opens. It is taken by the first that is asked for, and is no part
/// of an address: a link must not be able to ask the agent for something.
struct Given {
    words: String,
    about: Option<OnScreen>,
    /// It is asked at once. Otherwise it waits in the field.
    asks: bool,
}
impl Global for Given {}
/// Hands over to a conversation that opens what was said for it.
pub fn deliver(talk: &Entity<Talk>, window: &mut Window, cx: &mut App) {
    if !cx.has_global::<Given>() {
        return;
    }
    let Given { words, about, asks } = cx.remove_global();
    talk.update(cx, |talk, cx| {
        // Another question may still be on its way.
        if asks && talk.pending.is_none() {
            let message = Message {
                prompt: words,
                session: talk.session.clone(),
                about,
                input: Some("voice".into()),
                ..Default::default()
            };
            return talk.send(message, window, cx);
        }
        let composer = talk.composer.clone();
        composer.update(cx, |composer, cx| composer.write(&words, window, cx));
    });
}

/// What the microphone hears of one time.
#[derive(Default)]
struct Ear {
    microphone: Option<Held>,
    speaker: Option<Speaker>,
    session: Session,
    /// How many values were heard, and what of them makes no whole piece yet.
    heard: usize,
    rest: Vec<i16>,
    /// Where the last loud piece ended.
    loud: Option<usize>,
    level: f32,
    /// What becomes of the words, once they were all said, and whether that was for the longest time one may speak.
    sends: bool,
    full: bool,
}
#[derive(Debug, PartialEq, Eq)]
enum Next {
    Listen,
    Paused,
    Full,
}
fn seconds(count: usize) -> f64 {
    count as f64 / f64::from(RATE)
}
impl Ear {
    fn hear(&mut self, values: &[i16]) -> Next {
        self.heard += values.len();
        self.rest.extend(values);
        let whole = self.rest.len() / PIECE * PIECE;
        for piece in self.rest.drain(..whole).as_slice().chunks(PIECE) {
            self.level = level(piece);
            if self.level > LOUD {
                self.loud = Some(self.heard);
            }
        }
        let (most, pause) = (self.session.max_seconds, self.session.silence_seconds);
        if most > 0. && seconds(self.heard) >= most {
            Next::Full
        } else if pause > 0. && (self.loud).is_some_and(|last| seconds(self.heard - last) >= pause)
        {
            Next::Paused
        } else {
            Next::Listen
        }
    }
}

enum Came {
    Heard(Heard),
    Told(Told),
}

struct Capsule {
    summon: Summon,
    window: WindowId,
    now: Entity<Now>,
    who: Entity<Who>,
    /// Whether the assistant is there for this person.
    offered: bool,
    voice: Option<VoiceGetOutput>,
    phase: Phase,
    ear: Ear,
    words: SharedString,
    about: SharedString,
    seen: Option<(Route, Option<OnScreen>)>,
    /// What it says afterwards, and whether that is a trouble.
    notice: Option<(SharedString, bool)>,
    /// What is read aloud of all this.
    said: SharedString,
    /// This time. Dropping it ends everything that was asked for it.
    turn: Task<()>,
    looks: Task<()>,
    ends: Task<()>,
    _followed: Vec<Subscription>,
}

/// The capsule, which stands over every app of the client's window and over the page of a window of its own.
pub fn capsule(window: &mut Window, cx: &mut App) -> AnyView {
    let capsule = cx.new(|cx| Capsule::new(window, cx));
    let here = cx.default_global::<Here>();
    here.0.retain(|one| one.upgrade().is_some());
    here.0.push(capsule.downgrade());
    capsule.into()
}
/// The capsules of the windows that are open.
#[derive(Default)]
struct Here(Vec<WeakEntity<Capsule>>);
impl Global for Here {}
impl Here {
    fn all(cx: &App) -> Vec<Entity<Capsule>> {
        let here = cx.try_global::<Self>();
        here.map_or(vec![], |here| {
            here.0.iter().filter_map(WeakEntity::upgrade).collect()
        })
    }
}
/// The person chose another key: the capsules ask which.
pub fn again(cx: &mut App) {
    for capsule in Here::all(cx) {
        capsule.update(cx, |capsule, cx| capsule.read(cx));
    }
}

impl Capsule {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let summon = Summon::of(cx);
        // What the first cue sounds like has to be known by then.
        Cues::of(cx);
        let (this, place) = (cx.weak_entity(), window.window_handle());
        let own = place.window_id();
        summon.tell(
            own,
            move |act, cx| {
                let _ = place.update(cx, |_, window, cx| {
                    this.update(cx, |this, cx| this.does(act, window, cx))
                });
            },
            cx,
        );
        let who = Who::here(cx);
        let followed = vec![
            cx.observe_in(&who, window, |this, _, _, cx| this.offer(cx)),
            // An administrator can change the model or the feature, and the person their shortcut on the page.
            cx.follow(&["models."], Self::read),
            cx.observe_window_activation(window, |this, window, cx| {
                let here = window.is_window_active();
                this.summon.focus(this.window, here);
                if here {
                    this.read(cx);
                }
            }),
            cx.observe_window_visibility(window, |this, visibility, _, _| {
                if !visibility.is_visible() {
                    this.summon.hidden(this.window);
                }
            }),
            cx.on_release(|this, cx| this.summon.leaves(this.window, cx)),
        ];
        if window.is_window_active() {
            summon.focus(own, true);
        }
        // What the client's window knows holds here too, until it is asked again.
        let known = Here::all(cx).first().map(|one| one.read(cx));
        let (offered, voice) =
            known.map_or_else(Default::default, |one| (one.offered, one.voice.clone()));
        let mut this = Self {
            summon,
            window: own,
            now: beside::now(window, cx),
            who,
            offered,
            voice,
            phase: Phase::Idle,
            ear: Ear::default(),
            words: SharedString::default(),
            about: SharedString::default(),
            seen: None,
            notice: None,
            said: SharedString::default(),
            turn: Task::ready(()),
            looks: Task::ready(()),
            ends: Task::ready(()),
            _followed: followed,
        };
        this.read(cx);
        this
    }

    /// Asks again whether one can talk, and by which key.
    fn read(&mut self, cx: &mut Context<Self>) {
        cx.usable("copilot.run.start", |this, offered, cx| {
            this.offered = offered;
            this.offer(cx);
        });
        let asked = VoiceGetInput {
            r#use: USE.into(),
            ..Default::default()
        };
        cx.call::<VoiceGet>(asked, |this, answer, cx| {
            this.voice = answer.ok();
            this.offer(cx);
        });
    }
    fn shortcut(&self) -> &str {
        let voice = self.voice.as_ref();
        voice
            .and_then(|voice| voice.shortcut.as_deref())
            .unwrap_or(DEFAULT)
    }
    /// Says what the key and the star do now. What is taken from the person ends what they are saying.
    fn offer(&mut self, cx: &mut Context<Self>) {
        let voice = self.voice.as_ref();
        let ready = voice.is_some_and(|voice| {
            voice.state == "ready" && voice.engine.as_deref() == Some("server")
        });
        let agent = self.who.read(cx).agent.as_ref();
        let on = ready && self.offered && agent.is_some_and(|agent| agent.state == "active");
        self.summon.offer(on, self.shortcut());
        if !on && self.phase != Phase::Idle {
            self.reset(cx);
        }
        self.show(on, cx);
    }
    fn show(&self, on: bool, cx: &mut App) {
        let star = match self.phase {
            Phase::Idle => Star::Quiet,
            phase if phase.hears() => Star::Listening,
            _ => Star::Polishing,
        };
        let hint = on.then(|| match Shortcut::of(self.shortcut()) {
            Some(shortcut) => {
                let key = shortcut.label(cfg!(target_os = "macos"));
                cx.text_with("copilot.voiceSummon.tooltipHint", &[("key", key.into())])
            }
            None => cx.text("copilot.voiceSummon.tooltipHintHoldOnly"),
        });
        self.summon.show(self.window, Shown { star, hint }, cx);
    }

    fn turn_to(&mut self, phase: Phase, cx: &mut Context<Self>) {
        self.phase = phase;
        let free = phase == Phase::Idle;
        self.summon.stands(free, phase == Phase::Starting);
        if !free {
            self.said = match phase {
                Phase::Listening => cx.text("copilot.hear.listening"),
                Phase::Handoff => cx.text("copilot.hear.sent"),
                phase => cx.text(phase.text()),
            };
        }
        let shown = ows_ui::voice::summon::shown(cx).hint.is_some();
        self.show(shown, cx);
        cx.notify();
    }
    /// Nothing is said any more, and nothing is waited for.
    fn reset(&mut self, cx: &mut Context<Self>) {
        self.summon.reset();
        self.turn = Task::ready(());
        self.looks = Task::ready(());
        self.ear = Ear::default();
        self.words = SharedString::default();
        self.about = SharedString::default();
        self.turn_to(Phase::Idle, cx);
    }
    fn notes(&mut self, text: SharedString, is_trouble: bool, cx: &mut Context<Self>) {
        self.said = text.clone();
        self.notice = Some((text, is_trouble));
        self.ends = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(STAYS).await;
            let _ = this.update(cx, |this, cx| {
                this.notice = None;
                cx.notify();
            });
        });
        cx.notify();
    }

    fn does(&mut self, act: Act, window: &mut Window, cx: &mut Context<Self>) {
        match act {
            Act::Arm(_) => {}
            Act::Start => self.begin(window, cx),
            Act::Lock if self.phase.hears() => self.turn_to(Phase::Locked, cx),
            Act::Lock => {}
            Act::Finish => self.finish(true, window, cx),
            Act::Cancel => self.cancel(cx),
        }
    }

    fn begin(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.notice = None;
        self.ends = Task::ready(());
        self.ear = Ear::default();
        self.words = SharedString::default();
        self.turn_to(Phase::Starting, cx);
        self.look(window, cx);
        // What plays would be heard with the voice.
        silence(cx);
        let Some(sound) = sound(cx) else {
            return self.fails(cx.text("copilot.hear.unavailable"), cx);
        };
        let (tell, mut came) = mpsc::unbounded();
        let heard = tell.clone();
        let opens = sound.listen(Box::new(move |what| {
            let _ = heard.unbounded_send(Came::Heard(what));
        }));
        self.turn = cx.spawn_in(window, async move |this, cx| {
            let opened = opens.await.unwrap_or(Err(Mute::Missing));
            let opened = this.update_in(cx, |this, _, cx| match opened {
                Ok(microphone) => this.ask(microphone, tell, cx),
                Err(Mute::Denied) => this.fails(cx.text("copilot.hear.permission"), cx),
                Err(_) => this.fails(cx.text("copilot.hear.microphone"), cx),
            });
            if opened.is_err() {
                return;
            }
            while let Some(what) = came.next().await {
                let goes_on = this.update_in(cx, |this, window, cx| match what {
                    Came::Heard(heard) => this.hear(heard, window, cx),
                    Came::Told(told) => this.told(told, window, cx),
                });
                if goes_on.is_err() {
                    return;
                }
            }
        });
    }
    /// The microphone is open: the workspace is asked to listen, and hears what is said from now on.
    fn ask(&mut self, microphone: Held, tell: mpsc::UnboundedSender<Came>, cx: &mut Context<Self>) {
        let asked = Asked {
            what: USE.into(),
            language: self.voice.as_ref().and_then(|voice| voice.language.clone()),
            ..Default::default()
        };
        self.ear.microphone = Some(microphone);
        self.ear.speaker = Some(listen(Workspace::of(cx).api.clone(), asked, move |told| {
            let _ = tell.unbounded_send(Came::Told(told));
        }));
    }

    /// Sees what is open and what is selected, for as long as somebody speaks.
    fn look(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.sees(cx);
        self.looks = cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor().timer(LOOKS).await;
                let looks = this.update(cx, |this, cx| {
                    let hears = this.phase.hears();
                    if hears {
                        this.sees(cx);
                    }
                    hears
                });
                if !looks.unwrap_or_default() {
                    return;
                }
            }
        });
    }
    fn sees(&mut self, cx: &mut Context<Self>) {
        let at = self.now.read(cx).at.clone();
        let at = at.filter(on_screen::about);
        if self.seen.as_ref().map(|(route, _)| route) != at.as_ref() {
            self.seen = at.clone().map(|route| (route, None));
            if let Some(route) = at {
                let workspace = Workspace::of(cx).me.workspace.as_ref();
                let workspace = workspace.map_or_else(String::new, |one| one.id.clone());
                let me = Workspace::of(cx).me.user.id.clone();
                let asked = route.clone();
                cx.work(
                    move |api| on_screen::read(&api, &asked, &workspace, &me),
                    move |this, answer, cx| {
                        if let Some((known, seen)) = &mut this.seen
                            && *known == route
                        {
                            *seen = answer.ok().flatten();
                            this.names(cx);
                        }
                    },
                );
            }
        }
        self.names(cx);
    }
    fn names(&mut self, cx: &mut Context<Self>) {
        let seen = self.seen.as_ref().and_then(|(_, seen)| seen.as_ref());
        let about = about::label(self.now.read(cx), seen, cx);
        if self.phase != Phase::Idle && self.about != about {
            self.about = about;
            cx.notify();
        }
    }

    fn hear(&mut self, heard: Heard, window: &mut Window, cx: &mut Context<Self>) {
        if self.ear.microphone.is_none() {
            return;
        }
        let Heard::Values(values) = heard else {
            return self.fails_with(cx.text("copilot.hear.interrupted"), window, cx);
        };
        let next = self.ear.hear(&values);
        if let Some(speaker) = &self.ear.speaker {
            speaker.say(values);
        }
        match next {
            Next::Listen => {}
            Next::Full => {
                self.ear.full = true;
                self.finish(false, window, cx);
            }
            Next::Paused => {
                let sends = self.ear.session.ending == "send";
                self.finish(sends, window, cx);
            }
        }
        cx.notify();
    }
    /// The person said all of it. The last words are still to come.
    fn finish(&mut self, sends: bool, window: &mut Window, cx: &mut Context<Self>) {
        if !self.phase.hears() {
            return;
        }
        let heard = self.ear.microphone.take().is_some() && self.ear.heard > 0;
        if !heard {
            return self.done("", window, cx);
        }
        self.ear.sends = sends;
        self.ear.level = 0.;
        if let Some(speaker) = &self.ear.speaker {
            speaker.stop(sends);
        }
        self.turn_to(Phase::Transcribing, cx);
    }
    fn cancel(&mut self, cx: &mut Context<Self>) {
        self.reset(cx);
        play(Cue::VoiceCancel, cx);
        self.said = cx.text("copilot.hear.cancelled");
    }

    fn told(&mut self, told: Told, window: &mut Window, cx: &mut Context<Self>) {
        match told {
            Told::Listens(session) => {
                self.ear.session = session;
                if self.phase.hears() {
                    play(Cue::VoiceStart, cx);
                }
                if self.phase == Phase::Starting {
                    self.turn_to(Phase::Listening, cx);
                }
            }
            Told::Words(words) => {
                self.words = words.into();
                cx.notify();
            }
            Told::Done(text) => self.done(text.trim(), window, cx),
            Told::Failed(CallError::Offline) => {
                self.fails_with(cx.text("copilot.hear.connection"), window, cx);
            }
            Told::Failed(error) => self.fails_with(cx.problem(&error), window, cx),
        }
    }
    /// All of it was understood.
    fn done(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        if text.is_empty() {
            play(Cue::VoiceCancel, cx);
            self.reset(cx);
            return self.notes(cx.text("copilot.hear.empty"), false, cx);
        }
        let text = text.to_owned();
        if self.ear.full || !self.ear.sends {
            let why = match self.ear.full {
                true => "copilot.hear.limit",
                false => "copilot.hear.reviewed",
            };
            self.reset(cx);
            self.give(text, false, window, cx);
            return self.notes(cx.text(why), false, cx);
        }
        if !(self.voice.as_ref()).is_some_and(|voice| voice.tidy == Some(true)) {
            return self.send(text, window, cx);
        }
        self.turn_to(Phase::Polishing, cx);
        let language = self.ear.session.language.clone();
        let input = VoiceTidyInput {
            r#use: USE.into(),
            text: text.clone(),
            language: (!language.is_empty()).then_some(language),
        };
        cx.call_in::<VoiceTidy>(window, input, move |this, answer, window, cx| {
            if this.phase != Phase::Polishing {
                return;
            }
            // Where they cannot be tidied they go as they were said.
            let tidied = answer.ok().map(|tidied| tidied.text.trim().to_owned());
            let tidied = tidied.filter(|tidied| !tidied.is_empty());
            this.send(tidied.unwrap_or(text), window, cx);
        });
    }
    fn send(&mut self, words: String, window: &mut Window, cx: &mut Context<Self>) {
        play(Cue::VoiceSend, cx);
        self.words = words.clone().into();
        self.turn_to(Phase::Handoff, cx);
        self.give(words, true, window, cx);
        self.ends = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(GOES).await;
            let _ = this.update(cx, |this, cx| this.reset(cx));
        });
    }
    /// Opens the panel with the words, or the assistant's own page where the person is on it.
    fn give(&mut self, words: String, asks: bool, window: &mut Window, cx: &mut Context<Self>) {
        let about = self.seen.take().and_then(|(_, seen)| seen);
        cx.set_global(Given { words, about, asks });
        window.defer(cx, |window, cx| {
            beside::ask(Route::of(["copilot"]), window, cx);
        });
    }

    fn fails(&mut self, why: SharedString, cx: &mut Context<Self>) {
        play(Cue::VoiceCancel, cx);
        self.reset(cx);
        self.notes(why, true, cx);
    }
    /// It ended before its time. What was understood by then waits in the field.
    fn fails_with(&mut self, why: SharedString, window: &mut Window, cx: &mut Context<Self>) {
        let words = self.words.trim().to_owned();
        self.fails(why, cx);
        if !words.is_empty() {
            self.give(words, false, window, cx);
        }
    }
}

impl Render for Capsule {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.draw(window, cx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn silence_and_the_longest_time_end_it() {
        let mut ear = Ear::default();
        (ear.session.max_seconds, ear.session.silence_seconds) = (3., 1.);
        let loud = vec![4000; RATE as usize / 2];
        let still = vec![0; RATE as usize / 2];
        // Nothing was said yet, and nothing ends.
        assert_eq!(ear.hear(&still), Next::Listen);
        assert_eq!(ear.hear(&loud), Next::Listen);
        assert!(ear.level > LOUD);
        assert_eq!(ear.hear(&still), Next::Listen);
        assert_eq!(ear.hear(&still), Next::Paused);
        ear.hear(&loud);
        assert_eq!(ear.hear(&loud), Next::Full);
    }
}
