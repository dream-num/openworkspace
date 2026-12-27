//! Puts a score together as the page's audio graph does: a tone or two for each note through a filter that closes, a
//! few overtones beside it, a little of the room, and a compressor over all of it.

use super::{Pack, scores::Note};
use crate::voice::Samples;
use std::f32::consts::{FRAC_PI_2, TAU};

const RATE: f32 = 48_000.;
/// How loud everything is together.
const MASTER: f32 = 0.62;
/// What an exponential ramp begins and ends with, which cannot be nothing.
const SILENT: f32 = 0.0001;
/// The first note begins a little later than it is asked for, and the last one is heard in the room for a while.
const LEAD: f32 = 0.006;
const ROOM: f32 = 0.25;
/// The two echoes of the room, what is lost of them, and how much comes round again.
const ECHOES: [f32; 2] = [0.029, 0.047];
const DAMP: f32 = 2700.;
const ROUND: f32 = 0.28;

/// What makes a pack sound as it does.
pub struct Timbre {
    /// A triangle in place of a sine.
    triangle: bool,
    /// Which overtone, how loud, and how much sooner it is over.
    overtones: &'static [(f32, f32, f32)],
    attack: f32,
    /// Where the filter begins and ends, as parts of the note.
    filter: (f32, f32),
    /// How far two tones of one note stand apart, in cents to each side.
    apart: f32,
    room: f32,
}
impl Timbre {
    pub fn of(pack: Pack) -> &'static Self {
        match pack {
            Pack::Crystal => &Self {
                triangle: false,
                overtones: &[(2., 0.16, 0.45), (3., 0.045, 0.25)],
                attack: 0.011,
                filter: (4.4, 1.8),
                apart: 2.5,
                room: 0.15,
            },
            Pack::Marimba => &Self {
                triangle: false,
                overtones: &[(4., 0.11, 0.15), (2., 0.08, 0.28)],
                attack: 0.005,
                filter: (2.6, 1.15),
                apart: 1.,
                room: 0.1,
            },
            Pack::Rhodes => &Self {
                triangle: true,
                overtones: &[(2., 0.22, 0.55), (3., 0.06, 0.35)],
                attack: 0.016,
                filter: (3., 1.35),
                apart: 4.2,
                room: 0.19,
            },
        }
    }
}

/// From one value to another in equal parts of what it was, and no further.
fn ramp(from: f32, to: f32, share: f32) -> f32 {
    from * (to / from).powf(share.clamp(0., 1.))
}
/// How loud a note is `time` after it began: up in a line, and down as a string does.
fn envelope(time: f32, attack: f32, long: f32, most: f32) -> f32 {
    if time < attack {
        SILENT + (most - SILENT) * time / attack
    } else {
        ramp(most, SILENT, (time - attack) / (long - attack))
    }
}

/// A tone whose pitch may move.
struct Tone {
    triangle: bool,
    phase: f32,
}
impl Tone {
    fn next(&mut self, pitch: f32) -> f32 {
        let at = self.phase * TAU;
        self.phase = (self.phase + pitch / RATE).fract();
        if !self.triangle {
            return at.sin();
        }
        // The first parts of a triangle, as far as anybody hears them: a browser's has no sharp corners either.
        let part = |odd: f32| (at * odd).sin() / (odd * odd);
        let sum = part(1.) - part(3.) + part(5.) - part(7.) + part(9.) - part(11.);
        sum * 8. / (std::f32::consts::PI * std::f32::consts::PI)
    }
}

/// The low pass of a browser. `lift` is in decibels, as it takes it there.
#[derive(Default)]
struct Low {
    came: [f32; 2],
    went: [f32; 2],
}
impl Low {
    fn next(&mut self, value: f32, at: f32, lift: f32) -> f32 {
        let turn = TAU * at / RATE;
        let alpha = turn.sin() / (2. * 10_f32.powf(lift / 20.));
        let (cosine, whole) = (turn.cos(), 1. + alpha);
        let (side, middle) = ((1. - cosine) / 2., 1. - cosine);
        let sum =
            side * value + middle * self.came[0] + side * self.came[1] + 2. * cosine * self.went[0]
                - (1. - alpha) * self.went[1];
        let next = sum / whole;
        self.came = [value, self.came[0]];
        self.went = [next, self.went[0]];
        next
    }
}

struct Delay {
    held: Vec<f32>,
    at: usize,
}
impl Delay {
    fn new(seconds: f32) -> Self {
        let held = vec![0.; (seconds * RATE) as usize];
        Self { held, at: 0 }
    }
    fn first(&self) -> f32 {
        self.held[self.at]
    }
    fn put(&mut self, value: f32) {
        self.held[self.at] = value;
        self.at = (self.at + 1) % self.held.len();
    }
}

/// The compressor's curve over -16 dB, whose bend is 30 dB long and ends at a third. The steepness is what a browser
/// finds for that.
fn curve(level: f32) -> f32 {
    const FROM: f32 = 0.158_489_32;
    const STEEP: f32 = 0.380_305_24;
    match level < FROM {
        true => level,
        false => FROM + (1. - (-STEEP * (level - FROM)).exp()) / STEEP,
    }
}

/// One note into `dry`, and what of it goes into the room into `wet`.
fn sing(note: &Note, timbre: &Timbre, dry: &mut [f32], wet: &mut [f32]) {
    let begins = ((LEAD + note.at) * RATE) as usize;
    let attack = note.attack.unwrap_or(timbre.attack);
    let from = (note.pitch * note.from.unwrap_or(timbre.filter.0)).min(9000.);
    let to = (note.pitch * note.to.unwrap_or(timbre.filter.1)).max(320.);
    let pitch = |time: f32, usual: f32| match note.glides {
        Some((end, long)) => ramp(note.pitch, end, time / long.unwrap_or(usual)),
        None => note.pitch,
    };
    let sides: &[f32] = if note.rich { &[-1., 1.] } else { &[0.] };
    let tone = || Tone {
        triangle: timbre.triangle && !note.sine,
        phase: 0.,
    };
    let mut tones: Vec<_> = sides
        .iter()
        .map(|side| (tone(), 2_f32.powf(side * timbre.apart / 1200.)))
        .collect();
    let mut low = Low::default();
    // A little longer than the note, as the page's tone goes on, at a level nobody hears.
    for step in 0..((note.long + 0.025) * RATE) as usize {
        let time = step as f32 / RATE;
        let now = pitch(time, note.long * 0.5);
        let sum: f32 = tones
            .iter_mut()
            .map(|(tone, off)| tone.next(now * *off))
            .sum();
        let at = ramp(from, to, time / note.long);
        let value = low.next(sum / sides.len() as f32, at, 0.9);
        let value = value * envelope(time, attack, note.long, note.loud);
        dry[begins + step] += value;
        wet[begins + step] += value;
    }
    let own = note.overtones.unwrap_or(timbre.overtones);
    for (part, loud, sooner) in own.iter().filter(|(part, ..)| note.pitch * part <= 11_000.) {
        let long = (note.long * sooner).max(0.035);
        let mut tone = Tone {
            triangle: false,
            phase: 0.,
        };
        for step in 0..((long + 0.02) * RATE) as usize {
            let time = step as f32 / RATE;
            let value = tone.next(pitch(time, long) * part);
            dry[begins + step] += value * envelope(time, attack.min(0.008), long, note.loud * loud);
        }
    }
}

pub fn render(pack: Pack, score: &[Note]) -> Samples {
    let timbre = Timbre::of(pack);
    let ends = score
        .iter()
        .map(|note| note.at + note.long)
        .fold(0., f32::max);
    let count = ((LEAD + ends + ROOM) * RATE) as usize;
    let (mut dry, mut wet) = (vec![0.; count], vec![0.; count]);
    for note in score {
        sing(note, timbre, &mut dry, &mut wet);
    }
    let [mut near, mut far] = ECHOES.map(Delay::new);
    let mut damp = Low::default();
    // It gives way at once and comes back slowly.
    let slow = |seconds: f32| 1. - (-1. / (seconds * RATE)).exp();
    let (down, up) = (slow(0.003), slow(0.25));
    let raised = (1. / curve(1.)).powf(0.6);
    let mut held = 1.;
    let fades = (0.02 * RATE) as usize;
    let values = (0..count).map(|step| {
        let (one, two) = (near.first(), far.first());
        let two = damp.next(two, DAMP, 1.);
        near.put(wet[step] + two * ROUND);
        far.put(one);
        let value = dry[step] + (one + two) * timbre.room;
        let level = value.abs().max(1e-6);
        let wants = curve(level) / level;
        held += (wants - held) * if wants < held { down } else { up };
        let value = value * (held * FRAC_PI_2).sin() * raised * MASTER;
        // What is left of the room at the end goes without a click.
        let left = (count - 1 - step).min(fades) as f32 / fades as f32;
        (value * left * 32_767.) as i16
    });
    Samples {
        values: values.collect(),
        rate: RATE as u32,
    }
}
