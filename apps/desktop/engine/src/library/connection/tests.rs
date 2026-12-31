//! What every computer can prove of the library, also one without a camera, a microphone, a speaker and a workspace, as
//! those of CI are: it starts, it names the formats of a call, and two connections of it carry sound and pictures from
//! one to the other. They reach each other over an address of this computer, so it has to be in some network.
//!
//! The system reads the whole folder a program stands in before its encoder takes the first picture. In a build cache
//! that has grown for weeks this may take longer than a test waits: `cargo clean -p ows-engine` helps, and so does a
//! copy of the test's program in a folder of its own.

use super::{Line, RtcStats, State};
use crate::library::{own, pretended::Pretended, wait};
use futures_util::{FutureExt, StreamExt};
use ows_calls::{
    engine::{Camera, Connection, Described, Engine, Frame, HEARD, Microphone, Sending, Track},
    rtp::Kind,
};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex, mpsc},
    time::{Duration, Instant},
};

/// Red, green and blue of the wall behind who is at each end.
const WALLS: [[u8; 3]; 2] = [[70, 160, 90], [70, 110, 190]];

fn until(what: &str, mut holds: impl FnMut() -> bool) {
    let began = Instant::now();
    while !holds() {
        assert!(began.elapsed() < Duration::from_secs(30), "{what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// The numbers and names of the formats of a description, in its order.
fn formats(description: &str) -> Vec<(&str, &str)> {
    let named = description
        .lines()
        .filter_map(|line| line.strip_prefix("a=rtpmap:"));
    let named = named.filter_map(|line| line.split_once(' '));
    named
        .map(|(number, name)| (number, name.split('/').next().unwrap_or(name)))
        .collect()
}

/// The same description with one format of the pictures before the others: the first is what is sent.
fn with_first(description: &str, format: &str) -> String {
    let known = formats(description);
    let first = |number: &&str| known.contains(&(*number, format));
    let lines = description.lines().map(|line| {
        if !line.starts_with("m=video ") {
            return line.to_owned();
        }
        let words: Vec<_> = line.split(' ').collect();
        let (head, numbers) = words.split_at(3);
        let (mine, others): (Vec<&str>, Vec<_>) = numbers.iter().copied().partition(|it| first(it));
        [head.to_vec(), mine, others].concat().join(" ")
    });
    lines.map(|line| line + "\r\n").collect()
}

/// One end of a connection, and what it was told since.
struct End {
    line: Line,
    states: Arc<Mutex<Vec<State>>>,
    ways: mpsc::Receiver<libwebrtc::ice_candidate::IceCandidate>,
}
impl End {
    fn of(engine: &Pretended) -> Self {
        let states = Arc::<Mutex<Vec<State>>>::default();
        let told = states.clone();
        let told = Box::new(move |state| told.lock().unwrap().push(state));
        let library = &engine.library;
        let line = Line::new(&library.factory, library.hold(), &[], false, told).unwrap();
        let (tell, ways) = mpsc::channel();
        line.peer.on_ice_candidate(Some(Box::new(move |way| {
            let _ = tell.send(way);
        })));
        Self { line, states, ways }
    }
    fn reaches(&self, other: &Self) {
        for way in self.ways.try_iter() {
            wait(other.line.peer.add_ice_candidate(way)).unwrap();
        }
    }
    fn is(&self, state: State) -> bool {
        self.states.lock().unwrap().contains(&state)
    }
}

/// What goes from one person to the other, as a call has it: one connection only sends, and the other only receives.
struct Way {
    from: End,
    to: End,
    own: [Arc<dyn Track>; 2],
}
impl Way {
    fn between(from: &Pretended, to: &Pretended, format: &str) -> Self {
        let own = [
            wait(from.microphone(Microphone::default())).unwrap(),
            wait(from.camera(Camera::default())).unwrap(),
        ];
        let (from, to) = (End::of(from), End::of(to));
        for track in &own {
            let what = Sending::Track(track.clone());
            from.line.add(what, true, "person", &[]).unwrap();
        }
        let offer = wait(from.line.offer(false)).unwrap();
        wait(from.line.set_local(Described::Offer(offer.clone()))).unwrap();
        wait(to.line.set_remote(Described::Offer(offer))).unwrap();
        let answer = wait(to.line.answer()).unwrap();
        wait(to.line.set_local(Described::Answer(answer.clone()))).unwrap();
        let answer = with_first(&answer, format);
        wait(from.line.set_remote(Described::Answer(answer))).unwrap();
        Self { from, to, own }
    }

    fn connects(&self) {
        until(
            "the two ends reach each other: is this computer in a network?",
            || {
                self.from.reaches(&self.to);
                self.to.reaches(&self.from);
                self.from.is(State::Connected) && self.to.is(State::Connected)
            },
        );
    }

    fn received(&self, kind: Kind) -> Arc<dyn Track> {
        let sections = self.to.line.transceivers();
        let mut tracks = sections.iter().map(|section| section.received());
        tracks.find(|track| track.kind() == kind).unwrap()
    }

    /// The format in which pictures arrive, by what the library counts.
    fn format(&self) -> Option<String> {
        let rows = wait(self.to.line.peer.get_stats()).unwrap();
        let formats: HashMap<_, _> = rows
            .iter()
            .filter_map(|row| match row {
                RtcStats::Codec(row) => Some((row.rtc.id.clone(), row.codec.mime_type.clone())),
                _ => None,
            })
            .collect();
        rows.iter().find_map(|row| match row {
            RtcStats::InboundRtp(row) if row.stream.kind == "video" => {
                formats.get(&row.stream.codec_id).cloned()
            }
            _ => None,
        })
    }

    fn ends(self) {
        for track in &self.own {
            track.stop();
        }
        self.from.line.close();
        self.to.line.close();
    }
}

/// Whether the wall at the left edge of a picture has this colour, as well as an encoder keeps one.
fn shows(frame: &Frame, wall: [u8; 3]) -> bool {
    let at = (frame.height / 2 * frame.width + 8) as usize * 4;
    // The points are blue, green and red, and the wall is a little darker in the middle than its colour.
    let seen = [frame.points[at + 2], frame.points[at + 1], frame.points[at]];
    let near = |(seen, wall): (u8, u8)| (f32::from(seen) - f32::from(wall) * 0.925).abs() < 24.;
    seen.into_iter().zip(wall).all(near)
}

/// Fraction of the energy at one frequency, independent of phase. The test tones have a whole number
/// of periods in each ten millisecond frame. Silence, noise and another person's tone must not pass.
fn tone_fraction(samples: &[i16], rate: u32, hz: f64) -> f64 {
    let mut energy = 0.;
    let (mut sine, mut cosine) = (0., 0.);
    for (index, &sample) in samples.iter().enumerate() {
        let sample = f64::from(sample);
        let angle = std::f64::consts::TAU * hz * index as f64 / f64::from(rate);
        energy += sample * sample;
        sine += sample * angle.sin();
        cosine += sample * angle.cos();
    }
    if energy < 1_000_000. * samples.len() as f64 {
        return 0.;
    }
    2. * (sine * sine + cosine * cosine) / (samples.len() as f64 * energy)
}

/// Check the decoded incoming voice before the OS mixer. The local voice is 400 Hz and the other
/// person's voice is 800 Hz, so hearing one's own voice or a notification alone cannot pass.
fn check_voice(way: &Way, count: usize) {
    let mut received = own::samples(&way.to.line.peer).unwrap();
    let (mut clear, mut total) = (0, 0);
    until("decoded sound", || {
        while let Some(Some(frame)) = received.next().now_or_never() {
            if tone_fraction(&frame.data, HEARD, 800.) > 0.85 {
                clear += 1;
            }
            total += 1;
        }
        total >= count
    });
    assert!(clear * 10 >= total * 9, "{clear} clear frames of {total}");
}

/// Drive the same render callback as a named Mac speaker with real decoded frames. Disconnecting
/// or disabling a track must also silence the portion of a frame still buffered for the next call.
fn check_speaker(way: &Way, incoming: &dyn Track) {
    let voices = &way.to.line.incoming;
    for (rate, channels) in [(48_000, 2), (16_000, 1), (48_000, 2)] {
        voices.bind(Some((rate, rate / 100)));
        let mut out = vec![0.; rate as usize / 100 * channels];
        until("the chosen speaker plays the other person", || {
            voices.render(&mut out, channels);
            let mono: Vec<_> = out
                .chunks_exact(channels)
                .map(|frame| {
                    assert!(frame.iter().all(|sample| *sample == frame[0]));
                    (frame[0] * 32768.) as i16
                })
                .collect();
            tone_fraction(&mono, rate, 800.) > 0.85
        });
        until("part of a frame", || {
            voices.render(&mut out[..channels * 8], channels);
            out[..channels * 8].iter().any(|value| *value != 0.)
        });
        if channels == 1 {
            incoming.enable(false);
        } else {
            voices.bind(None);
        }
        voices.render(&mut out, channels);
        assert!(out.iter().all(|value| *value == 0.));
        incoming.enable(true);
        voices.bind(None);
    }
}

/// Both people send their picture and their sound to the other, in this format.
fn two_people(format: &str) {
    let people = [
        Pretended::new(WALLS[0], 400.).continuous(),
        Pretended::new(WALLS[1], 800.).continuous(),
    ];
    let ways = [
        Way::between(&people[0], &people[1], format),
        Way::between(&people[1], &people[0], format),
    ];
    for way in &ways {
        way.connects();
    }
    let outgoing = ways[0].received(Kind::Audio);
    let incoming = ways[1].received(Kind::Audio);
    until("both people speak", || {
        outgoing.level() > 0.1 && incoming.level() > 0.1
    });
    check_voice(&ways[1], 30);
    for (way, wall) in ways.iter().zip(WALLS) {
        let (picture, sound) = (way.received(Kind::Video), way.received(Kind::Audio));
        let seen = Arc::new(Mutex::new((0, None::<Frame>)));
        let sees = seen.clone();
        let _watch = picture.watch(Box::new(move |frame| {
            let mut seen = sees.lock().unwrap();
            *seen = (seen.0 + 1, Some(frame));
        }));
        until(
            "the pictures go on, and are the ones that were sent",
            || {
                let seen = seen.lock().unwrap();
                seen.0 > 20 && seen.1.as_ref().is_some_and(|frame| shows(frame, wall))
            },
        );
        until("the sound is heard", || sound.level() > 0.1);
        assert_eq!(way.format(), Some(format!("video/{format}")));
    }
    // Wait through a pause in the other person's tone so a level from before the mute cannot pass.
    ways[0].own[0].enable(false);
    ways[1].own[0].enable(false);
    until("the other person pauses", || incoming.level() < 0.01);
    ways[1].own[0].enable(true);
    until("their next words arrive while muted", || {
        incoming.level() > 0.1
    });
    check_speaker(&ways[1], &*incoming);
    // Play a competing sound on the receiving library while the microphone is muted.
    let library = &people[0].library;
    own::chime(library.factory.clone(), library.hold());
    check_voice(&ways[1], 100);
    assert!(outgoing.level() < 0.01);
    ways[0].own[0].enable(true);
    until("the other end hears the microphone again", || {
        outgoing.level() > 0.1
    });
    check_voice(&ways[1], 20);
    for way in ways {
        way.ends();
    }
}

#[test]
fn an_offer_names_the_formats_of_a_call() {
    let engine = Pretended::new([0, 0, 0], 440.);
    let end = End::of(&engine);
    for kind in [Kind::Audio, Kind::Video] {
        end.line.add(Sending::Any(kind), true, "", &[]).unwrap();
    }
    let offer = wait(end.line.offer(false)).unwrap();
    let named: Vec<_> = formats(&offer).into_iter().map(|(_, name)| name).collect();
    println!(
        "this library names {named:?}, and has no {:?}",
        engine.without()
    );
    // The last three are what telephones speak.
    for format in ["opus", "VP8", "PCMU", "PCMA", "G722"] {
        assert!(named.contains(&format), "{format} is in {named:?}");
    }
    let own = !engine.without().contains(&"video/h264");
    assert!(!own || named.contains(&"H264"), "{named:?}");
}

#[test]
fn two_ends_see_and_hear_each_other() {
    two_people("VP8");
}

/// Only where the system has it: the client brings no encoder of its own for it.
#[test]
fn two_ends_see_each_other_by_the_encoder_of_the_system() {
    if Pretended::new([0, 0, 0], 440.)
        .without()
        .contains(&"video/h264")
    {
        return;
    }
    two_people("H264");
}
