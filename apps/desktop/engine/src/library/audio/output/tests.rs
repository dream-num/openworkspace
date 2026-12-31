//! Drive the same output selection and format checks as the device watcher, without opening a speaker.
use super::*;
use std::cell::{Cell, RefCell};

const HEADSET: &str = "headset";
const BUILT_IN: &str = "built-in";
const STEREO: Format = Format {
    rate: 48_000,
    channels: 2,
};
const VOICE: Format = Format {
    rate: 16_000,
    channels: 1,
};

#[derive(Default)]
struct Desk {
    speakers: Vec<String>,
    format: Option<Format>,
    busy: bool,
    idle: bool,
    enabled: Cell<bool>,
    selected: RefCell<Option<String>>,
    selections: Cell<usize>,
    starts: Cell<usize>,
    fail_start: Cell<bool>,
}

fn desk() -> Desk {
    Desk {
        speakers: vec![BUILT_IN.into(), HEADSET.into()],
        format: Some(STEREO),
        ..Desk::default()
    }
}

impl Speakers for Desk {
    fn pause(&self) {
        self.enabled.set(false);
    }
    fn receiving(&self) -> bool {
        !self.idle
    }
    fn start(&self, _: Option<&str>) -> Result<(), Failure> {
        self.enabled.set(true);
        if self.receiving() {
            self.starts.set(self.starts.get() + 1);
            if self.fail_start.take() {
                return Err(Failure::Busy);
            }
        }
        Ok(())
    }
    fn select(&self, speaker: Option<&str>) -> Result<u16, Failure> {
        assert!(!self.enabled.get(), "selection must happen in silence");
        self.selections.set(self.selections.get() + 1);
        if self.busy {
            return Err(Failure::Busy);
        }
        let index = self
            .speakers
            .iter()
            .position(|name| speaker.is_none_or(|id| id == name));
        let index = index.ok_or(Failure::Missing)?;
        *self.selected.borrow_mut() = speaker.map(str::to_owned);
        Ok(index as u16)
    }
    fn initialized(&self) -> bool {
        self.enabled.get() && !self.idle
    }
    fn format(&self, speaker: Option<&str>) -> Option<Format> {
        assert_eq!(self.selected.borrow().as_deref(), speaker);
        self.format
    }
}

#[test]
fn a_missing_headset_never_falls_back_even_when_the_default_changes() {
    let mut desk = desk();
    let mut output = Output::default();
    output.choose(&desk, Some(HEADSET)).unwrap();
    desk.speakers.pop();
    for changed in [true, false, true, true, false] {
        output.follow(&desk, &desk.speakers, changed);
        output.check_format(&desk);
        assert!(!desk.enabled.get());
        assert!(!output.can_play(None));
        assert!(!output.can_play(Some(HEADSET)));
    }
    assert_eq!(desk.selections.get(), 1);
    desk.speakers.push(HEADSET.into());
    desk.busy = true;
    output.follow(&desk, &desk.speakers, true);
    assert!(!desk.enabled.get());
    desk.busy = false;
    output.follow(&desk, &desk.speakers, false);
    assert!(desk.initialized() && output.can_play(Some(HEADSET)));
    assert_eq!(desk.starts.get(), 2);
}

#[test]
fn only_the_person_can_redirect_sound_while_waiting_for_a_headset() {
    for choice in [None, Some(BUILT_IN)] {
        let mut desk = desk();
        desk.speakers.pop();
        let mut output = Output::default();
        assert_eq!(output.choose(&desk, Some(HEADSET)), Err(Failure::Missing));
        assert!(!desk.enabled.get());
        output.choose(&desk, choice).unwrap();
        desk.speakers.push(HEADSET.into());
        output.follow(&desk, &desk.speakers, false);
        assert!(desk.initialized() && output.can_play(choice));
        assert!(!output.can_play(Some(HEADSET)));
    }
}

#[test]
fn a_headset_can_be_listed_for_several_checks_before_it_plays_again() {
    let mut desk = desk();
    let mut output = Output::default();
    output.choose(&desk, Some(HEADSET)).unwrap();
    desk.speakers.pop();
    output.follow(&desk, &desk.speakers, true);
    assert!(!desk.enabled.get());
    desk.speakers.push(HEADSET.into());
    for changed in [true, false, false] {
        desk.fail_start.set(true);
        output.follow(&desk, &desk.speakers, changed);
        assert!(!desk.initialized());
        assert!(!output.can_play(Some(HEADSET)));
    }
    output.follow(&desk, &desk.speakers, false);
    assert!(desk.initialized());
    assert!(output.can_play(Some(HEADSET)));
}

#[test]
fn acquiring_devices_between_calls_keeps_the_choice_but_forgets_the_old_stream() {
    let mut desk = desk();
    let mut output = Output::default();
    output.choose(&desk, Some(HEADSET)).unwrap();
    desk.speakers.pop();
    output.follow(&desk, &desk.speakers, true);
    desk.idle = true;
    assert_eq!(output.open(&desk), Err(Failure::Missing));
    assert!(!desk.enabled.get());
    desk.speakers.push(HEADSET.into());
    output.follow(&desk, &desk.speakers, true);
    assert!(output.can_play(Some(HEADSET)));
    assert_eq!(desk.starts.get(), 1);
}

#[test]
fn a_first_listener_can_join_while_the_speaker_is_missing() {
    let mut desk = desk();
    desk.idle = true;
    desk.speakers.pop();
    let mut output = Output::default();
    assert_eq!(output.choose(&desk, Some(HEADSET)), Err(Failure::Missing));
    assert_eq!(output.problem, Some(Failure::Missing));
    desk.idle = false;
    desk.speakers.push(HEADSET.into());
    desk.fail_start.set(true);
    output.follow(&desk, &desk.speakers, false);
    assert_eq!(output.problem, Some(Failure::Busy));
    assert!(!desk.enabled.get());
    output.follow(&desk, &desk.speakers, false);
    assert!(desk.initialized() && output.can_play(Some(HEADSET)));
    assert!(output.problem.is_none());
}

#[test]
fn a_busy_default_is_retried_even_if_its_name_stays_the_same() {
    let mut desk = desk();
    let mut output = Output::default();
    output.choose(&desk, None).unwrap();
    desk.busy = true;
    output.follow(&desk, &desk.speakers, true);
    assert!(!desk.enabled.get());
    desk.busy = false;
    output.follow(&desk, &desk.speakers, false);
    output.follow(&desk, &desk.speakers, false);
    assert_eq!(desk.starts.get(), 2);
    assert!(output.can_play(None));
}

#[test]
fn a_format_change_reopens_only_an_active_speaker_and_recovers_from_a_failed_start() {
    let mut desk = desk();
    let mut output = Output::default();
    output.choose(&desk, Some(HEADSET)).unwrap();
    let mono = Format {
        channels: 1,
        ..STEREO
    };
    for format in [None, Some(mono), Some(mono), None, Some(VOICE)] {
        desk.format = format;
        output.check_format(&desk);
    }
    assert_eq!(desk.starts.get(), 3);
    desk.format = Some(STEREO);
    desk.fail_start.set(true);
    output.check_format(&desk);
    assert!(!desk.enabled.get());
    output.follow(&desk, &desk.speakers, false);
    assert!(desk.initialized());
    desk.idle = true;
    desk.format = Some(VOICE);
    output.check_format(&desk);
    assert_eq!(desk.selections.get(), 5);
    assert_eq!(desk.starts.get(), 5);
}

#[test]
fn bursts_of_device_and_format_changes_settle_on_the_chosen_speaker() {
    // Each observation supplies the output list, a system default change, a format and device busy.
    let both = [BUILT_IN, HEADSET];
    let reversed = [HEADSET, BUILT_IN];
    let scans = [
        (&both[..], false, Some(STEREO), false),
        (&both[..], true, Some(STEREO), false),
        (&both[..], false, Some(VOICE), false),
        (&both[..], false, None, false),
        (&both[..], true, Some(VOICE), true),
        (&reversed[..], true, Some(VOICE), false),
        (&both[..1], true, Some(STEREO), false),
        (&both[..0], true, None, false),
    ];
    for choice in [None, Some(HEADSET)] {
        for sequence in 0..scans.len().pow(4) {
            let mut desk = desk();
            let mut output = Output::default();
            output.choose(&desk, choice).unwrap();
            let mut code = sequence;
            for _ in 0..4 {
                let (names, changed, format, busy) = scans[code % scans.len()];
                code /= scans.len();
                desk.speakers = names.iter().map(|&name| name.to_owned()).collect();
                desk.format = format;
                desk.busy = busy;
                output.follow(&desk, &desk.speakers, changed);
                let available = choice.map_or(!names.is_empty(), |id| names.contains(&id));
                if !available {
                    assert!(!desk.enabled.get(), "sequence {sequence}");
                }
                if desk.enabled.get() {
                    assert_eq!(
                        desk.selected.borrow().as_deref(),
                        choice,
                        "sequence {sequence}"
                    );
                }
            }
            desk.speakers = both.map(str::to_owned).to_vec();
            desk.format = Some(STEREO);
            desk.busy = false;
            output.follow(&desk, &desk.speakers, true);
            assert!(
                desk.initialized() && output.can_play(choice),
                "sequence {sequence}"
            );
            let starts = desk.starts.get();
            output.follow(&desk, &desk.speakers, false);
            assert_eq!(desk.starts.get(), starts, "sequence {sequence}");
        }
    }
}
