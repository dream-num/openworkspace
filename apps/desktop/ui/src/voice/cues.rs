//! The workspace's sound packs: what is heard when the agent begins to listen, when a call rings and when something
//! happens in it. The page puts them together in the browser (`platform/client-core/src/sound.ts`), and this does the
//! same with the same scores: no recording is part of the client. Which pack sounds is the organization's choice, and
//! whether it sounds at all the person's, on this computer.

mod scores;
mod synth;

use crate::{
    voice::{Playing, Samples, sound},
    workspace::{Calls, Workspace},
};
use gpui::{App, AppContext, Context, Entity, Global, Subscription, Task};
use std::{
    collections::HashMap,
    sync::{Arc, LazyLock, Mutex},
    time::Duration,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Pack {
    #[default]
    Crystal,
    Marimba,
    Rhodes,
}
impl Pack {
    pub const ALL: [Self; 3] = [Self::Crystal, Self::Marimba, Self::Rhodes];
    /// The one of this name, and the first where there is none.
    pub fn named(name: &str) -> Self {
        match name {
            "marimba" => Self::Marimba,
            "rhodes" => Self::Rhodes,
            _ => Self::Crystal,
        }
    }
}

/// What is heard, in the order of the scores.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Cue {
    VoiceStart,
    VoiceSend,
    VoiceCancel,
    Ring,
    /// What the caller hears until somebody answers.
    Ringback,
    Join,
    Leave,
    PeerJoin,
    PeerLeave,
    Hand,
    Knock,
    Chat,
    RecordStart,
    RecordStop,
}
impl Cue {
    pub const ALL: [Self; 14] = [
        Self::VoiceStart,
        Self::VoiceSend,
        Self::VoiceCancel,
        Self::Ring,
        Self::Ringback,
        Self::Join,
        Self::Leave,
        Self::PeerJoin,
        Self::PeerLeave,
        Self::Hand,
        Self::Knock,
        Self::Chat,
        Self::RecordStart,
        Self::RecordStop,
    ];
    fn channel(self) -> Channel {
        match self {
            Self::VoiceStart | Self::VoiceSend | Self::VoiceCancel => Channel::Voice,
            _ => Channel::Meet,
        }
    }
    /// After how long one that rings begins again.
    fn again(self) -> Duration {
        Duration::from_millis(match self {
            Self::Ring => 2900,
            _ => 2800,
        })
    }
}

/// What the person turns on and off by itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Channel {
    /// Talking to one's agent.
    Voice,
    Meet,
}
impl Channel {
    /// Under which name the client keeps it.
    fn kept(self) -> &'static str {
        match self {
            Self::Voice => "voiceCues",
            Self::Meet => "meetSounds",
        }
    }
}

/// What a pack makes of a cue. It is put together once, and kept.
pub fn samples(pack: Pack, cue: Cue) -> Arc<Samples> {
    type Made = HashMap<(Pack, Cue), Arc<Samples>>;
    static MADE: LazyLock<Mutex<Made>> = LazyLock::new(Mutex::default);
    if let Some(made) = MADE.lock().unwrap().get(&(pack, cue)) {
        return made.clone();
    }
    let made = Arc::new(synth::render(pack, scores::of(pack, cue)));
    let mut all = MADE.lock().unwrap();
    all.entry((pack, cue)).or_insert(made).clone()
}

/// The choices, followed while a workspace is open.
pub struct Cues {
    pack: Pack,
    voice: bool,
    meet: bool,
    account: String,
    _followed: Subscription,
}
struct Known(Entity<Cues>);
impl Global for Known {}

impl Cues {
    /// The ones of the workspace that is open. Whoever shows whether something sounds observes it.
    pub fn of(cx: &mut App) -> Entity<Self> {
        let account = Workspace::of(cx).account();
        if let Some(Known(known)) = cx.try_global::<Known>()
            && known.read(cx).account == account
        {
            return known.clone();
        }
        let cues = cx.new(|cx| {
            let store = &Workspace::of(cx).store;
            let on = |channel: Channel| store.choice(channel.kept()).unwrap_or(true);
            let (voice, meet) = (on(Channel::Voice), on(Channel::Meet));
            let followed = cx.follow(&["admin.brand."], Self::read);
            let mut cues = Self {
                pack: Pack::default(),
                voice,
                meet,
                account,
                _followed: followed,
            };
            cues.read(cx);
            cues
        });
        cx.set_global(Known(cues.clone()));
        cues
    }

    /// Which pack the organization has: what the page takes out of its brand.
    fn read(&mut self, cx: &mut Context<Self>) {
        cx.work(
            |api| api.call_value("admin.brand.get", &serde_json::json!({})),
            |this, answer, cx| {
                let Ok(brand) = answer else { return };
                let pack = Pack::named(brand["sound"].as_str().unwrap_or_default());
                if this.pack != pack {
                    this.pack = pack;
                    cx.notify();
                }
            },
        );
    }

    pub fn pack(&self) -> Pack {
        self.pack
    }
    pub fn is_on(&self, channel: Channel) -> bool {
        match channel {
            Channel::Voice => self.voice,
            Channel::Meet => self.meet,
        }
    }
    pub fn turn(&mut self, channel: Channel, on: bool, cx: &mut Context<Self>) {
        match channel {
            Channel::Voice => self.voice = on,
            Channel::Meet => self.meet = on,
        }
        // What is not kept is on.
        let store = &Workspace::of(cx).store;
        store.choose(channel.kept(), &(!on).then_some(false));
        cx.notify();
    }
}

/// Sounds once, where its channel is on.
pub fn play(cue: Cue, cx: &mut App) {
    let cues = Cues::of(cx);
    if !cues.read(cx).is_on(cue.channel()) {
        return;
    }
    let pack = cues.read(cx).pack;
    #[cfg(feature = "testing")]
    HEARD.with_borrow_mut(|heard| heard.push(cue));
    let Some(speaker) = sound(cx) else { return };
    let made = crate::work::aside(move || samples(pack, cue));
    cx.spawn(async move |cx| {
        let Ok(made) = made.await else { return };
        let length = made.length();
        // It is held until the last of it was heard. A computer without a speaker is silent.
        let Ok(Ok(playing)) = speaker.play(made, Duration::ZERO).await else {
            return;
        };
        let rest = length + Duration::from_millis(600);
        cx.background_executor().timer(rest).await;
        let playing: Box<dyn Playing> = playing;
        drop(playing);
    })
    .detach();
}

/// Rings again and again until this is dropped. The person may turn it off and on meanwhile.
pub fn ring(cue: Cue, cx: &App) -> Task<()> {
    cx.spawn(async move |cx| {
        loop {
            cx.update(|cx| play(cue, cx));
            cx.background_executor().timer(cue.again()).await;
        }
    })
}

#[cfg(feature = "testing")]
thread_local! {
    static HEARD: std::cell::RefCell<Vec<Cue>> = const { std::cell::RefCell::new(vec![]) };
}
/// What sounded since the last time this was asked, for a tour.
#[cfg(feature = "testing")]
pub fn heard() -> Vec<Cue> {
    HEARD.take()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Everything the packs say, with its score.
    fn all() -> impl Iterator<Item = (Pack, Cue, Arc<Samples>)> {
        let packs = Pack::ALL.into_iter();
        packs.flat_map(|pack| Cue::ALL.map(|cue| (pack, cue, samples(pack, cue))))
    }

    #[test]
    fn a_cue_is_as_long_as_its_notes_and_the_room_after_them() {
        for (pack, cue, made) in all() {
            let score = scores::of(pack, cue).iter();
            let ends = score.map(|note| note.at + note.long).fold(0., f32::max);
            let long = made.length().as_secs_f32();
            assert!(long > ends && long < ends + 0.6, "{pack:?} {cue:?} {long}");
            // One that rings is over before it rings again.
            if matches!(cue, Cue::Ring | Cue::Ringback) {
                assert!(made.length() < cue.again(), "{pack:?} {cue:?}");
            }
        }
    }

    #[test]
    fn a_cue_is_heard_and_never_too_loud() {
        for (pack, cue, made) in all() {
            let most = made.values.iter().map(|value| value.unsigned_abs()).max();
            let most = f32::from(most.unwrap()) / 32_768.;
            // Between a quiet word and a third of what a speaker takes.
            assert!((0.04..0.4).contains(&most), "{pack:?} {cue:?} {most}");
            // Neither its beginning nor its end is a click.
            for edge in [made.values[0], *made.values.last().unwrap()] {
                assert!(edge.abs() < 40, "{pack:?} {cue:?} {edge}");
            }
        }
    }

    #[test]
    fn a_cue_is_the_same_every_time_and_another_in_each_pack() {
        for cue in Cue::ALL {
            let made = |pack| synth::render(pack, scores::of(pack, cue));
            for pack in Pack::ALL {
                assert_eq!(made(pack), made(pack), "{pack:?} {cue:?}");
            }
            let [crystal, marimba, rhodes] = Pack::ALL.map(made);
            assert!(crystal != marimba && marimba != rhodes && rhodes != crystal);
        }
    }

    #[test]
    fn a_pack_nobody_knows_is_the_first() {
        assert_eq!(Pack::named("marimba"), Pack::Marimba);
        assert_eq!(Pack::named("rhodes"), Pack::Rhodes);
        for name in ["crystal", "", "gong"] {
            assert_eq!(Pack::named(name), Pack::Crystal);
        }
    }
}
