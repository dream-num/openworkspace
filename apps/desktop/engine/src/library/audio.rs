//! This computer's microphones and speakers.
//!
//! - The library has one device for all sound in and one for all sound out, and cancels the echo of the second in the
//!   first. Both are taken when something first needs them, and given back after the last: a person who is in no call
//!   has no microphone open and no speaker held.
//! - On a Mac Core Audio wakes the watcher when devices change. The periodic check also covers missed notifications,
//!   changes of format and devices which are still busy when they first appear.

use super::{
    camera, name,
    track::{Captured, End},
};
use libwebrtc::{
    media_stream_track::MediaStreamTrack,
    peer_connection_factory::{PeerConnectionFactory, native::PeerConnectionFactoryExt},
};
use ows_calls::engine::{Device, DeviceKind, Failure, Microphone, Tell, Watch};
use std::{
    sync::{Arc, Mutex, Weak},
    time::Duration,
};

const LOOKED_AT: Duration = Duration::from_secs(3);

mod incoming;
#[cfg(target_os = "macos")]
mod mac;
pub(super) use incoming::{Heard, Incoming};
mod output;
use output::{Output, Speakers};

pub struct Audio {
    factory: PeerConnectionFactory,
    /// Whether this computer's devices are used at all.
    real: bool,
    held: Mutex<Held>,
    /// Serialize the person's choice with device changes on the watcher thread.
    output: Mutex<Output>,
    incoming: Incoming,
    #[cfg(target_os = "macos")]
    pinned: Mutex<Option<mac::Pinned>>,
}

#[derive(Default)]
struct Held {
    holds: usize,
    /// Whether a thread looks at the lists already.
    looked_at: bool,
    microphone: Option<Open>,
    next: u64,
    listeners: Vec<(u64, Arc<Tell<()>>)>,
}
/// The microphone that is open.
struct Open {
    number: u64,
    device: Option<String>,
    end: Arc<End>,
}

/// Keeps the devices of sound taken.
pub struct Hold(Arc<Audio>);

impl Hold {
    pub fn incoming(&self) -> Incoming {
        self.0.incoming.clone()
    }
}
impl Drop for Hold {
    fn drop(&mut self) {
        let mut held = self.0.held.lock().unwrap();
        held.holds -= 1;
        if self.0.real {
            if held.holds == 0 {
                self.0.pause();
            }
            self.0.factory.release_platform_adm();
        }
    }
}

/// One of the library's devices, as it counts them.
struct Counted {
    index: u16,
    /// What it is found by again: the library's own name of it where the system has one, else what people call it.
    id: String,
    name: String,
}

impl Audio {
    pub fn new(factory: PeerConnectionFactory, real: bool) -> Arc<Self> {
        Arc::new(Self {
            factory,
            real,
            held: Mutex::default(),
            output: Mutex::default(),
            incoming: Incoming::default(),
            #[cfg(target_os = "macos")]
            pinned: Mutex::default(),
        })
    }

    pub fn hold(self: &Arc<Self>) -> Hold {
        let mut held = self.held.lock().unwrap();
        held.holds += 1;
        if !self.real {
            return Hold(self.clone());
        }
        if held.holds == 1 {
            // The library remembers an index across calls. It may now belong to a different speaker.
            self.factory.set_adm_playout_enabled(false);
        }
        self.factory.acquire_platform_adm();
        if held.holds == 1 {
            let _ = self.output.lock().unwrap().open(&**self);
        }
        if !held.looked_at {
            held.looked_at = true;
            let audio = Arc::downgrade(self);
            let thread = std::thread::Builder::new().name("call-devices".into());
            if let Err(error) = thread.spawn(move || look(&audio)) {
                eprintln!("new microphones and cameras are not noticed: {error}");
            }
        }
        Hold(self.clone())
    }

    /// The system's own choice comes first where the library counts it as one more device; it is left out here.
    fn counted(&self, kind: DeviceKind) -> Vec<Counted> {
        let factory = &self.factory;
        let count = match kind {
            DeviceKind::Microphone => factory.recording_devices(),
            _ => factory.playout_devices(),
        };
        (0..u16::try_from(count).unwrap_or(0))
            .map(|index| {
                let (guid, name) = match kind {
                    DeviceKind::Microphone => (
                        factory.recording_device_guid(index),
                        factory.recording_device_name(index),
                    ),
                    _ => (
                        factory.playout_device_guid(index),
                        factory.playout_device_name(index),
                    ),
                };
                // A place in the list changes with every device that comes or goes.
                let known = !guid.is_empty() && !guid.starts_with("index:");
                #[cfg(target_os = "macos")]
                let guid = mac::identifier(&guid).unwrap_or(guid);
                Counted {
                    index,
                    id: if known { guid } else { name.clone() },
                    name,
                }
            })
            .collect()
    }
    fn system(name: &str) -> bool {
        name.starts_with("default")
    }

    pub fn devices(self: &Arc<Self>) -> Vec<Device> {
        let _hold = self.hold();
        let mut all = Vec::new();
        for kind in [DeviceKind::Microphone, DeviceKind::Speaker] {
            let own = self.counted(kind).into_iter();
            all.extend(
                own.filter(|device| !Self::system(&device.name))
                    .map(|device| Device {
                        kind,
                        id: device.id,
                        name: device.name,
                    }),
            );
        }
        all.extend(camera::list());
        all
    }

    pub fn listen(self: &Arc<Self>, told: Tell<()>) -> Watch {
        let hold = self.hold();
        let mut held = self.held.lock().unwrap();
        held.next += 1;
        let number = held.next;
        held.listeners.push((number, Arc::new(told)));
        drop(held);
        Watch::new(Arc::default(), move || {
            let mut held = hold.0.held.lock().unwrap();
            held.listeners.retain(|(other, _)| *other != number);
            drop(held);
            drop(hold);
        })
    }

    /// The device's place in the library's list, now.
    fn place(&self, kind: DeviceKind, wish: Option<&str>) -> Result<u16, Failure> {
        let all = self.counted(kind);
        let found = match wish {
            Some(id) => all
                .iter()
                .find(|device| device.id == id && !Self::system(&device.name)),
            None => all.first(),
        };
        found.map(|device| device.index).ok_or(Failure::Missing)
    }

    pub fn microphone(self: &Arc<Self>, wish: Microphone) -> Result<Arc<Captured>, Failure> {
        if !self.real {
            return Err(Failure::Missing);
        }
        let hold = self.hold();
        self.record(wish.device.as_deref())?;
        let end = Arc::<End>::default();
        let mut held = self.held.lock().unwrap();
        held.next += 1;
        let number = held.next;
        held.microphone = Some(Open {
            number,
            device: wish.device,
            end: end.clone(),
        });
        drop(held);
        let track = self.factory.create_device_audio_track(&name("microphone"));
        let track = MediaStreamTrack::Audio(track);
        Ok(Arc::new(Captured::new(
            track,
            Arc::default(),
            end,
            move || {
                let mut held = hold.0.held.lock().unwrap();
                // Another one may have been opened since, on the same device of the library.
                if held
                    .microphone
                    .as_ref()
                    .is_some_and(|it| it.number == number)
                {
                    held.microphone = None;
                    hold.0.factory.stop_recording();
                    hold.0.factory.set_adm_recording_enabled(false);
                }
                drop(held);
                drop(hold);
            },
        )))
    }

    /// Opens a microphone. The library starts one by itself when something is sent, and here it is wanted before.
    fn record(&self, wish: Option<&str>) -> Result<(), Failure> {
        let factory = &self.factory;
        let place = self.place(DeviceKind::Microphone, wish)?;
        factory.set_adm_recording_enabled(true);
        factory.stop_recording();
        if factory.set_recording_device(place)
            && factory.init_recording()
            && factory.start_recording()
        {
            // Opening a Bluetooth microphone can change the format of an already playing speaker.
            #[cfg(target_os = "macos")]
            self.output.lock().unwrap().check_format(self);
            return Ok(());
        }
        factory.set_adm_recording_enabled(false);
        Err(Failure::Busy)
    }

    pub fn speaker(self: &Arc<Self>, wish: Option<&str>) -> Result<(), Failure> {
        if !self.real {
            return Ok(());
        }
        let _hold = self.hold();
        let mut output = self.output.lock().unwrap();
        output.choose(&**self, wish)
    }

    pub fn can_play(&self, speaker: Option<&str>) -> bool {
        !self.real || self.output.lock().unwrap().can_play(speaker)
    }

    pub fn speaker_problem(&self) -> Option<Failure> {
        self.output.lock().unwrap().problem.clone()
    }
}

impl Speakers for Audio {
    fn pause(&self) {
        self.factory.set_adm_playout_enabled(false);
        #[cfg(target_os = "macos")]
        if self.pinned.lock().unwrap().take().is_some() {
            self.incoming.bind(None);
        }
    }

    fn receiving(&self) -> bool {
        self.incoming.active()
    }

    fn start(&self, _speaker: Option<&str>) -> Result<(), Failure> {
        #[cfg(target_os = "macos")]
        if let Some(id) = _speaker {
            if self.receiving() {
                let incoming = self.incoming.clone();
                let watcher = self.incoming.clone();
                let (stream, rate, buffer) = mac::Pinned::open(
                    id,
                    move |out, channels| incoming.render(out, channels),
                    move || watcher.wake(),
                )?;
                self.incoming.bind(Some((rate, buffer)));
                *self.pinned.lock().unwrap() = Some(stream);
            }
            return Ok(());
        }
        let receiving = self.receiving();
        // When the proxy switches a playing stream automatically it discards both return
        // codes. Start explicitly so a failed initialization or start is retried.
        if receiving {
            self.factory.stop_playout();
        }
        self.factory.set_adm_playout_enabled(true);
        if receiving && !(self.factory.init_playout() && self.factory.start_playout()) {
            self.factory.set_adm_playout_enabled(false);
            self.factory.start_playout();
            return Err(Failure::Busy);
        }
        Ok(())
    }

    fn initialized(&self) -> bool {
        #[cfg(target_os = "macos")]
        if let Some(stream) = self.pinned.lock().unwrap().as_ref() {
            return stream.ready();
        }
        self.factory.playout_is_initialized()
    }

    fn select(&self, speaker: Option<&str>) -> Result<u16, Failure> {
        let place = self.place(DeviceKind::Speaker, speaker)?;
        #[cfg(target_os = "macos")]
        if speaker.is_some() {
            return Ok(place);
        }
        if !self.factory.set_playout_device(place) {
            return Err(Failure::Busy);
        }
        // A device can leave or change its number during selection. Verify it before opening the output.
        if speaker.is_some() && self.place(DeviceKind::Speaker, speaker)? != place {
            return Err(Failure::Missing);
        }
        Ok(place)
    }

    #[cfg(target_os = "macos")]
    fn format(&self, speaker: Option<&str>) -> Option<output::Format> {
        mac::read(speaker)
    }
}

/// A headset can have the same name for its input and output. Each list changes independently.
#[derive(PartialEq)]
struct Seen {
    microphones: Vec<String>,
    speakers: Vec<String>,
    cameras: Vec<String>,
    input: Option<String>,
    output: Option<String>,
    problem: Option<Failure>,
}

fn seen(audio: &Audio, before: Option<&Seen>) -> (Seen, bool) {
    let devices = |kind| {
        let all = audio.counted(kind);
        let default = all.first().map(|device| device.name.clone());
        (
            all.into_iter().map(|device| device.id).collect::<Vec<_>>(),
            default,
        )
    };
    // Check playback before enumerating cameras. A manual choice cannot race an older snapshot.
    let (speakers, output, problem, changed) = {
        let mut selected = audio.output.lock().unwrap();
        let (speakers, output) = devices(DeviceKind::Speaker);
        let changed = before.is_some_and(|before| before.output != output);
        #[cfg(target_os = "macos")]
        if !audio.receiving() && audio.pinned.lock().unwrap().is_some() {
            audio.pause();
        }
        // A manual choice may have failed since the previous scan. Announce recovery even
        // when the lists and the problem looked identical on the two scans.
        let previous = selected.problem.clone();
        selected.follow(audio, &speakers, changed);
        (
            speakers,
            output,
            selected.problem.clone(),
            previous != selected.problem,
        )
    };
    let (microphones, input) = devices(DeviceKind::Microphone);
    (
        Seen {
            microphones,
            speakers,
            cameras: camera::list().into_iter().map(|device| device.id).collect(),
            input,
            output,
            problem,
        },
        changed,
    )
}

/// Notices the devices that come and go while somebody uses them.
fn look(audio: &Weak<Audio>) {
    #[cfg(target_os = "macos")]
    let _notifications = mac::notifications();
    let mut before: Option<Seen> = None;
    loop {
        if before.is_some() {
            std::thread::park_timeout(LOOKED_AT);
        }
        let Some(audio) = audio.upgrade() else { return };
        if before.is_none() {
            audio.incoming.watch();
        }
        let mut held = audio.held.lock().unwrap();
        if held.holds == 0 {
            held.looked_at = false;
            return;
        }
        drop(held);
        let (now, changed) = seen(&audio, before.as_ref());
        let input_changed = before.as_ref().is_some_and(|old| old.input != now.input);
        if !changed && before.as_ref() == Some(&now) {
            continue;
        }
        if before.is_none() && !changed {
            before = Some(now);
            continue;
        }
        let held = audio.held.lock().unwrap();
        let listeners: Vec<_> = held
            .listeners
            .iter()
            .map(|(_, told)| told.clone())
            .collect();
        let open = held.microphone.as_ref();
        let microphone = open.map(|open| (open.device.clone(), open.end.clone()));
        drop(held);
        match microphone {
            // The one that was chosen is gone: whoever uses it is told, and closes it.
            Some((Some(device), end)) if !now.microphones.contains(&device) => end.tell(),
            // The system chose another one, and this goes with it.
            Some((None, end)) if input_changed && audio.record(None).is_err() => {
                end.tell();
            }
            _ => {}
        }
        before = Some(now);
        for told in listeners {
            told(());
        }
    }
}
