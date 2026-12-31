//! The audio tracks the person can hear. On a Mac an explicitly chosen speaker has its own
//! output stream. The system's choice and the other platforms use the library's normal mixer.

use libwebrtc::{
    audio_track::RtcAudioTrack, media_stream_track::MediaStreamTrack,
    peer_connection::PeerConnection,
};
use std::sync::{Arc, Mutex};
use std::thread::Thread;

#[derive(Clone, Default)]
pub(crate) struct Incoming(Arc<Mutex<Group>>);

#[derive(Default)]
struct Group {
    watcher: Option<Thread>,
    next: u64,
    tracks: Vec<Voice>,
    #[cfg(any(target_os = "macos", test))]
    rate: Option<i32>,
}

struct Voice {
    number: u64,
    #[cfg(any(target_os = "macos", test))]
    track: RtcAudioTrack,
    #[cfg(any(target_os = "macos", test))]
    samples: Option<Samples>,
}

pub(crate) struct Heard {
    group: Incoming,
    number: u64,
}

impl Incoming {
    pub fn watch(&self) {
        self.0.lock().unwrap().watcher = Some(std::thread::current());
    }

    pub fn active(&self) -> bool {
        !self.0.lock().unwrap().tracks.is_empty()
    }

    pub fn hear(&self, peer: &PeerConnection) -> Option<Heard> {
        peer.receivers()
            .into_iter()
            .find_map(|it| match it.track()? {
                MediaStreamTrack::Audio(track) => Some(self.add(track)),
                MediaStreamTrack::Video(_) => None,
            })
    }

    pub fn add(&self, track: RtcAudioTrack) -> Heard {
        let mut group = self.0.lock().unwrap();
        group.next += 1;
        let number = group.next;
        #[cfg(not(any(target_os = "macos", test)))]
        let _ = track;
        #[cfg(any(target_os = "macos", test))]
        let samples = group
            .rate
            .filter(|_| track.enabled())
            .map(|rate| Samples::of(&track, rate));
        group.tracks.push(Voice {
            number,
            #[cfg(any(target_os = "macos", test))]
            track,
            #[cfg(any(target_os = "macos", test))]
            samples,
        });
        if group.tracks.len() == 1
            && let Some(watcher) = &group.watcher
        {
            watcher.unpark();
        }
        Heard {
            group: self.clone(),
            number,
        }
    }
}

impl Drop for Heard {
    fn drop(&mut self) {
        let mut group = self.group.0.lock().unwrap();
        group.tracks.retain(|voice| voice.number != self.number);
        if group.tracks.is_empty()
            && let Some(watcher) = &group.watcher
        {
            watcher.unpark();
        }
    }
}

#[cfg(any(target_os = "macos", test))]
use pinned::Samples;

#[cfg(any(target_os = "macos", test))]
mod pinned {
    use super::*;
    use futures_util::{FutureExt, StreamExt};
    use libwebrtc::{
        audio_frame::AudioFrame,
        audio_stream::native::{NativeAudioStream, NativeAudioStreamOptions},
    };

    pub(super) struct Samples {
        stream: NativeAudioStream,
        frame: Option<AudioFrame<'static>>,
        offset: usize,
    }

    impl Samples {
        pub(super) fn of(track: &RtcAudioTrack, rate: i32) -> Self {
            // Let WebRTC resample and downmix to the device rate. A stalled device must not
            // accumulate an unbounded delay or replay a conversation on reconnect.
            let options = NativeAudioStreamOptions {
                queue_size_frames: Some(4),
            };
            Self {
                stream: NativeAudioStream::with_options(track.clone(), rate, 1, options),
                frame: None,
                offset: 0,
            }
        }

        fn mix(&mut self, out: &mut [f32]) {
            let mut left = out;
            while !left.is_empty() {
                if self.frame.is_none() {
                    self.frame = self.stream.next().now_or_never().flatten();
                    self.offset = 0;
                }
                let Some(frame) = &self.frame else { return };
                let samples = &frame.data[self.offset..];
                let count = samples.len().min(left.len());
                for (value, sample) in left.iter_mut().zip(samples) {
                    *value += f32::from(*sample) / 32768.;
                }
                left = &mut left[count..];
                self.offset += count;
                if self.offset == frame.data.len() {
                    self.frame = None;
                }
            }
        }
    }

    impl Heard {
        pub fn enable(&self, enabled: bool) {
            let mut group = self.group.0.lock().unwrap();
            let rate = group.rate;
            if let Some(voice) = group.tracks.iter_mut().find(|it| it.number == self.number) {
                voice.samples = rate
                    .filter(|_| enabled)
                    .map(|rate| Samples::of(&voice.track, rate));
            }
        }
    }

    impl Incoming {
        /// Discard even partially played frames when the route changes.
        pub fn bind(&self, rate: Option<i32>) {
            let mut group = self.0.lock().unwrap();
            group.rate = rate;
            for voice in &mut group.tracks {
                voice.samples = rate
                    .filter(|_| voice.track.enabled())
                    .map(|rate| Samples::of(&voice.track, rate));
            }
        }

        /// Never wait for the list of tracks on the output callback. Use the first part of the
        /// supplied buffer for mono, then expand it in place, from the end.
        pub fn render(&self, out: &mut [f32], channels: usize) {
            out.fill(0.);
            let frames = out.len() / channels;
            let Ok(mut group) = self.0.try_lock() else {
                return;
            };
            for voice in &mut group.tracks {
                if let Some(samples) = &mut voice.samples {
                    samples.mix(&mut out[..frames]);
                }
            }
            drop(group);
            for index in (0..frames).rev() {
                let sample = out[index].clamp(-1., 1.);
                out[index * channels..(index + 1) * channels].fill(sample);
            }
        }
    }
}
