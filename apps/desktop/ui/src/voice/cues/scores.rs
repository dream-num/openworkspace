//! What each pack plays, note by note: the numbers of the page's `platform/client-core/src/sound.ts`, which a test holds
//! these to. Crystal is in C, the marimba in F and the electric piano in D.

use super::{Cue, Pack};

/// A note, or a knock that falls in pitch.
#[derive(Clone, Copy)]
pub struct Note {
    pub pitch: f32,
    /// When it begins and how long it is, in seconds.
    pub at: f32,
    pub long: f32,
    pub loud: f32,
    /// A sine, whatever the pack's tone is.
    pub sine: bool,
    /// Two tones beside each other.
    pub rich: bool,
    /// Its own overtones in place of the pack's: which, how loud, and how much sooner it is over.
    pub overtones: Option<&'static [(f32, f32, f32)]>,
    /// The pitch it moves to, and in how long.
    pub glides: Option<(f32, Option<f32>)>,
    pub attack: Option<f32>,
    /// Where the filter begins and ends, as parts of the pitch.
    pub from: Option<f32>,
    pub to: Option<f32>,
}
const fn note(pitch: f32, at: f32, long: f32, loud: f32) -> Note {
    Note {
        pitch,
        at,
        long,
        loud,
        sine: false,
        rich: false,
        overtones: None,
        glides: None,
        attack: None,
        from: None,
        to: None,
    }
}
impl Note {
    const fn sine(mut self) -> Self {
        self.sine = true;
        self
    }
    const fn rich(mut self) -> Self {
        self.rich = true;
        self
    }
    /// Without overtones.
    const fn alone(self) -> Self {
        self.with(&[])
    }
    const fn with(mut self, overtones: &'static [(f32, f32, f32)]) -> Self {
        self.overtones = Some(overtones);
        self
    }
    const fn glides(mut self, to: f32, long: f32) -> Self {
        self.glides = Some((to, Some(long)));
        self
    }
    const fn attack(mut self, seconds: f32) -> Self {
        self.attack = Some(seconds);
        self
    }
    const fn from(mut self, part: f32) -> Self {
        self.from = Some(part);
        self
    }
    const fn to(mut self, part: f32) -> Self {
        self.to = Some(part);
        self
    }
}

/// The score of each cue, in the order of [`Cue`].
type Scores = [&'static [Note]; Cue::ALL.len()];

pub fn of(pack: Pack, cue: Cue) -> &'static [Note] {
    let scores = match pack {
        Pack::Crystal => &CRYSTAL,
        Pack::Marimba => &MARIMBA,
        Pack::Rhodes => &RHODES,
    };
    scores[cue as usize]
}

const C4: f32 = 261.63;
const D4: f32 = 293.66;
const F4: f32 = 349.23;
const FS4: f32 = 369.99;
const G4: f32 = 392.;
const A4: f32 = 440.;
const B4: f32 = 493.88;
const C5: f32 = 523.25;
const D5: f32 = 587.33;
const E5: f32 = 659.25;
const F5: f32 = 698.46;
const FS5: f32 = 739.99;
const G5: f32 = 783.99;
const A5: f32 = 880.;
const BB5: f32 = 932.33;
const B5: f32 = 987.77;
const C6: f32 = 1046.5;
const CS6: f32 = 1108.73;
const D6: f32 = 1174.66;
const E6: f32 = 1318.51;

const CRYSTAL: Scores = [
    // voice-start
    &[
        note(D5, 0., 0.135, 0.12),
        note(A5, 0.055, 0.22, 0.145).rich(),
        note(E6, 0.065, 0.15, 0.03).sine().alone(),
    ],
    // voice-send
    &[
        note(G4, 0., 0.28, 0.065).sine().alone(),
        note(G5, 0., 0.125, 0.115),
        note(B5, 0.05, 0.145, 0.125),
        note(D6, 0.1, 0.26, 0.14).rich(),
    ],
    // voice-cancel
    &[
        note(E5, 0., 0.115, 0.095).from(2.4),
        note(B4, 0.06, 0.18, 0.085).from(2.),
    ],
    // call-ring
    &[
        note(C4, 0., 0.72, 0.075).sine().alone(),
        note(C5, 0., 0.34, 0.13),
        note(E5, 0.11, 0.36, 0.14),
        note(G5, 0.22, 0.4, 0.15).rich(),
        note(B5, 0.34, 0.56, 0.13).rich(),
        note(E5, 0.96, 0.3, 0.11),
        note(G5, 1.07, 0.34, 0.13),
        note(C6, 1.18, 0.62, 0.14).rich(),
    ],
    // call-ringback
    &[
        note(G4, 0., 0.75, 0.085)
            .sine()
            .alone()
            .attack(0.09)
            .from(1.8)
            .to(1.2),
        note(B4, 0., 0.75, 0.058)
            .sine()
            .alone()
            .attack(0.11)
            .from(1.8)
            .to(1.2),
        note(D5, 0.04, 0.62, 0.032)
            .sine()
            .alone()
            .attack(0.12)
            .from(1.8)
            .to(1.2),
    ],
    // call-join
    &[
        note(C4, 0., 0.52, 0.085).sine().alone(),
        note(C5, 0., 0.22, 0.13),
        note(E5, 0.085, 0.26, 0.14),
        note(G5, 0.17, 0.44, 0.165).rich(),
        note(C6, 0.18, 0.36, 0.05).sine().alone(),
    ],
    // call-leave
    &[
        note(G5, 0., 0.16, 0.13),
        note(E5, 0.08, 0.18, 0.13),
        note(C5, 0.16, 0.34, 0.14).rich(),
        note(C4, 0.16, 0.36, 0.075).sine().alone(),
    ],
    // call-peer-join
    &[note(E5, 0., 0.11, 0.1), note(G5, 0.065, 0.2, 0.12)],
    // call-peer-leave
    &[
        note(G5, 0., 0.1, 0.095).from(2.6),
        note(D5, 0.065, 0.19, 0.105).from(2.1),
    ],
    // call-hand
    &[
        note(C5, 0., 0.1, 0.11),
        note(F5, 0.065, 0.11, 0.13),
        note(A5, 0.13, 0.24, 0.145).rich(),
    ],
    // call-knock
    &[
        note(420., 0., 0.075, 0.2)
            .sine()
            .with(&[(2.75, 0.12, 0.28)])
            .glides(290., 0.032)
            .attack(0.003)
            .from(2.2)
            .to(1.),
        note(480., 0.145, 0.075, 0.23)
            .sine()
            .with(&[(2.75, 0.12, 0.28)])
            .glides(340., 0.032)
            .attack(0.003)
            .from(2.2)
            .to(1.),
    ],
    // call-chat
    &[note(620., 0., 0.14, 0.13)
        .sine()
        .with(&[(2., 0.1, 0.35)])
        .glides(940., 0.048)
        .attack(0.005)
        .from(3.5)
        .to(2.)],
    // call-record-start
    &[
        note(F4, 0., 0.22, 0.13).from(2.4),
        note(C5, 0.11, 0.36, 0.15).rich().from(2.8),
        note(A5, 0.12, 0.26, 0.036).sine().alone(),
    ],
    // call-record-stop
    &[
        note(C5, 0., 0.18, 0.13).from(2.5),
        note(F4, 0.11, 0.32, 0.14).rich().from(2.2),
    ],
];
const MARIMBA: Scores = [
    // voice-start
    &[note(F5, 0., 0.11, 0.145), note(C6, 0.055, 0.19, 0.155)],
    // voice-send
    &[
        note(F4, 0., 0.2, 0.085).alone(),
        note(F5, 0., 0.1, 0.13),
        note(A5, 0.055, 0.11, 0.14),
        note(C6, 0.11, 0.22, 0.16),
    ],
    // voice-cancel
    &[note(A5, 0., 0.095, 0.11), note(F5, 0.06, 0.15, 0.105)],
    // call-ring
    &[
        note(F4, 0., 0.45, 0.09).alone(),
        note(F5, 0., 0.17, 0.15),
        note(A5, 0.12, 0.17, 0.155),
        note(C6, 0.24, 0.2, 0.16),
        note(A5, 0.38, 0.15, 0.13),
        note(D6, 0.5, 0.34, 0.16),
        note(C6, 1.04, 0.18, 0.14),
        note(A5, 1.16, 0.18, 0.14),
        note(F5, 1.28, 0.36, 0.15),
    ],
    // call-ringback
    &[
        note(F4, 0., 0.65, 0.095)
            .alone()
            .attack(0.07)
            .from(1.7)
            .to(1.1),
        note(A4, 0.02, 0.63, 0.065)
            .alone()
            .attack(0.09)
            .from(1.7)
            .to(1.1),
    ],
    // call-join
    &[
        note(F4, 0., 0.38, 0.1).alone(),
        note(F5, 0., 0.12, 0.135),
        note(G5, 0.065, 0.12, 0.14),
        note(A5, 0.13, 0.14, 0.15),
        note(C6, 0.2, 0.34, 0.17),
    ],
    // call-leave
    &[
        note(C6, 0., 0.12, 0.14),
        note(A5, 0.075, 0.14, 0.14),
        note(F5, 0.15, 0.28, 0.15),
        note(F4, 0.15, 0.3, 0.095).alone(),
    ],
    // call-peer-join
    &[note(A5, 0., 0.095, 0.12), note(C6, 0.065, 0.17, 0.135)],
    // call-peer-leave
    &[note(C6, 0., 0.095, 0.11), note(G5, 0.065, 0.17, 0.12)],
    // call-hand
    &[
        note(F5, 0., 0.09, 0.13),
        note(BB5, 0.065, 0.1, 0.14),
        note(D6, 0.13, 0.21, 0.16),
    ],
    // call-knock
    &[
        note(340., 0., 0.075, 0.22)
            .with(&[(3.1, 0.13, 0.22)])
            .glides(230., 0.03)
            .attack(0.003)
            .from(2.1)
            .to(1.),
        note(390., 0.15, 0.075, 0.24)
            .with(&[(3.1, 0.13, 0.22)])
            .glides(270., 0.03)
            .attack(0.003)
            .from(2.1)
            .to(1.),
    ],
    // call-chat
    &[note(F5, 0., 0.065, 0.125), note(A5, 0.045, 0.11, 0.135)],
    // call-record-start
    &[note(D5, 0., 0.16, 0.145), note(A5, 0.11, 0.28, 0.16)],
    // call-record-stop
    &[note(A5, 0., 0.14, 0.14), note(D5, 0.11, 0.26, 0.15)],
];
const RHODES: Scores = [
    // voice-start
    &[
        note(E5, 0., 0.12, 0.105),
        note(FS5, 0.045, 0.16, 0.12),
        note(A5, 0.09, 0.26, 0.135).rich(),
    ],
    // voice-send
    &[
        note(D4, 0., 0.38, 0.08).sine().alone(),
        note(FS5, 0., 0.18, 0.11),
        note(A5, 0.055, 0.22, 0.12),
        note(CS6, 0.11, 0.24, 0.115),
        note(D6, 0.16, 0.34, 0.13).rich(),
    ],
    // voice-cancel
    &[
        note(FS5, 0., 0.15, 0.095),
        note(D5, 0.075, 0.22, 0.09).rich(),
    ],
    // call-ring
    &[
        note(D4, 0., 0.78, 0.085).sine().alone(),
        note(D5, 0., 0.48, 0.11).rich(),
        note(FS5, 0.05, 0.48, 0.12).rich(),
        note(A5, 0.1, 0.52, 0.125).rich(),
        note(E5, 0.52, 0.46, 0.105),
        note(A5, 0.57, 0.48, 0.115),
        note(CS6, 0.62, 0.56, 0.12).rich(),
        note(FS5, 1.18, 0.34, 0.105),
        note(A5, 1.28, 0.38, 0.115),
        note(D6, 1.38, 0.64, 0.13).rich(),
    ],
    // call-ringback
    &[
        note(D4, 0., 0.82, 0.085)
            .sine()
            .alone()
            .attack(0.1)
            .from(1.9)
            .to(1.2),
        note(FS4, 0.02, 0.8, 0.065)
            .sine()
            .alone()
            .attack(0.12)
            .from(1.9)
            .to(1.2),
        note(A4, 0.05, 0.76, 0.048)
            .sine()
            .alone()
            .attack(0.14)
            .from(1.9)
            .to(1.2),
    ],
    // call-join
    &[
        note(D4, 0., 0.62, 0.09).sine().alone(),
        note(FS5, 0., 0.28, 0.115),
        note(A5, 0.09, 0.34, 0.125).rich(),
        note(D6, 0.18, 0.5, 0.14).rich(),
    ],
    // call-leave
    &[
        note(A5, 0., 0.2, 0.115),
        note(FS5, 0.095, 0.24, 0.115),
        note(D5, 0.19, 0.42, 0.13).rich(),
        note(D4, 0.19, 0.46, 0.085).sine().alone(),
    ],
    // call-peer-join
    &[
        note(FS5, 0., 0.14, 0.095),
        note(A5, 0.075, 0.24, 0.115).rich(),
    ],
    // call-peer-leave
    &[note(A5, 0., 0.13, 0.09), note(E5, 0.075, 0.23, 0.1).rich()],
    // call-hand
    &[
        note(D5, 0., 0.13, 0.1),
        note(G5, 0.075, 0.15, 0.115),
        note(B5, 0.15, 0.3, 0.13).rich(),
    ],
    // call-knock
    &[
        note(370., 0., 0.085, 0.19)
            .sine()
            .with(&[(2.5, 0.11, 0.28)])
            .glides(260., 0.035)
            .attack(0.004)
            .from(2.)
            .to(1.),
        note(440., 0.15, 0.085, 0.21)
            .sine()
            .with(&[(2.5, 0.11, 0.28)])
            .glides(310., 0.035)
            .attack(0.004)
            .from(2.)
            .to(1.),
    ],
    // call-chat
    &[note(A5, 0., 0.09, 0.1), note(D6, 0.05, 0.17, 0.115).rich()],
    // call-record-start
    &[
        note(G4, 0., 0.26, 0.115),
        note(D5, 0.12, 0.4, 0.135).rich(),
        note(FS5, 0.14, 0.3, 0.05).sine().alone(),
    ],
    // call-record-stop
    &[
        note(D5, 0., 0.22, 0.115),
        note(G4, 0.12, 0.36, 0.125).rich(),
    ],
];

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::LazyLock;

    static PAGE: LazyLock<String> = LazyLock::new(|| {
        ows_page::flat(include_str!(
            "../../../../../../platform/client-core/src/sound.ts"
        ))
    });

    /// The number after `name:`, which may be a pitch by its name.
    fn number(text: &str, name: &str) -> Option<f32> {
        let after = text.split(&format!("{name}: ")).nth(1)?;
        let value = after.split([',', ' ', '}']).next()?;
        match value.strip_prefix("P.") {
            Some(pitch) => number(PAGE.split("const P = {").nth(1)?, pitch),
            None => value.parse().ok(),
        }
    }

    #[test]
    fn the_scores_are_those_of_the_page() {
        let names = [
            "voice-start",
            "voice-send",
            "voice-cancel",
            "call-ring",
            "call-ringback",
            "call-join",
            "call-leave",
            "call-peer-join",
            "call-peer-leave",
            "call-hand",
            "call-knock",
            "call-chat",
            "call-record-start",
            "call-record-stop",
        ];
        for (pack, name) in [
            (Pack::Crystal, "CRYSTAL"),
            (Pack::Marimba, "MARIMBA"),
            (Pack::Rhodes, "RHODES"),
        ] {
            let scores = PAGE.split(&format!("const {name}_SCORES")).nth(1).unwrap();
            let scores = scores.split("] };").next().unwrap();
            for (cue, name) in Cue::ALL.into_iter().zip(names) {
                let score = scores.split(&format!("\"{name}\": [")).nth(1).unwrap();
                let score = score.split("}],").next().unwrap();
                // A knock says its own overtones, which have no pitch of their own.
                let notes: Vec<_> = score.split("freq: ").skip(1).collect();
                let own = of(pack, cue);
                assert_eq!(own.len(), notes.len(), "{pack:?} {name}");
                for (own, page) in own.iter().zip(notes) {
                    let page = format!("freq: {page}");
                    // What stands in brackets is of an overtone.
                    let (plain, parts) = page.split_once("overtones: [").unwrap_or((&page, ""));
                    let says = |name: &str| number(plain, name);
                    assert_eq!(Some(own.pitch), says("freq"), "{pack:?} {name}");
                    assert_eq!(own.at, says("at").unwrap_or_default(), "{pack:?} {name}");
                    assert_eq!(Some(own.long), says("dur"), "{pack:?} {name}");
                    assert_eq!(Some(own.loud), says("gain"), "{pack:?} {name}");
                    assert_eq!(own.attack, says("attack"), "{pack:?} {name}");
                    assert_eq!(own.from, says("filterStart"), "{pack:?} {name}");
                    assert_eq!(own.to, says("filterEnd"), "{pack:?} {name}");
                    assert_eq!(
                        own.glides.map(|(to, _)| to),
                        says("freqEnd"),
                        "{pack:?} {name}"
                    );
                    assert_eq!(
                        own.glides.and_then(|(_, long)| long),
                        says("glide"),
                        "{pack:?} {name}"
                    );
                    assert_eq!(own.rich, plain.contains("rich: true"), "{pack:?} {name}");
                    assert_eq!(
                        own.sine,
                        plain.contains("wave: \"sine\""),
                        "{pack:?} {name}"
                    );
                    assert_eq!(
                        own.overtones.is_some(),
                        page.contains("overtones: ["),
                        "{pack:?} {name}"
                    );
                    if let Some([(part, loud, sooner)]) = own.overtones {
                        let says = |name: &str| number(parts, name);
                        assert_eq!(Some(*part), says("ratio"), "{pack:?} {name}");
                        assert_eq!(Some(*loud), says("gain"), "{pack:?} {name}");
                        assert_eq!(Some(*sooner), says("decayScale"), "{pack:?} {name}");
                    }
                }
            }
        }
    }
}
