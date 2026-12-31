//! Core Audio notifies the existing device watcher. It never calls into WebRTC from an audio callback.
use super::output::Format;
use block2::RcBlock;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use objc2_core_audio::{
    AudioObjectAddPropertyListenerBlock, AudioObjectPropertyAddress,
    AudioObjectRemovePropertyListenerBlock, kAudioHardwarePropertyDefaultInputDevice,
    kAudioHardwarePropertyDefaultOutputDevice, kAudioHardwarePropertyDevices,
    kAudioObjectPropertyElementMain, kAudioObjectPropertyScopeGlobal, kAudioObjectSystemObject,
};
use ows_calls::engine::Failure;
use std::{
    ptr::NonNull,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

pub(super) struct Notifications {
    wake: RcBlock<dyn Fn(u32, NonNull<AudioObjectPropertyAddress>)>,
    registered: Vec<AudioObjectPropertyAddress>,
}

pub(super) fn notifications() -> Notifications {
    let watcher = std::thread::current();
    let wake = RcBlock::new(move |_: u32, _: NonNull<AudioObjectPropertyAddress>| watcher.unpark());
    let mut registered = Vec::new();
    for selector in [
        kAudioHardwarePropertyDevices,
        kAudioHardwarePropertyDefaultOutputDevice,
        kAudioHardwarePropertyDefaultInputDevice,
    ] {
        let address = AudioObjectPropertyAddress {
            mSelector: selector,
            mScope: kAudioObjectPropertyScopeGlobal,
            mElement: kAudioObjectPropertyElementMain,
        };
        // SAFETY: Core Audio copies the block. Its only capture is a thread handle, safe to wake
        // from any queue. The property address is borrowed just for the registration call.
        let status = unsafe {
            AudioObjectAddPropertyListenerBlock(
                kAudioObjectSystemObject as u32,
                NonNull::from(&address),
                None,
                RcBlock::as_ptr(&wake),
            )
        };
        if status == 0 {
            registered.push(address);
        } else {
            eprintln!("watching audio devices by polling: Core Audio returned {status}");
        }
    }
    Notifications { wake, registered }
}

impl Drop for Notifications {
    fn drop(&mut self) {
        for address in &self.registered {
            // SAFETY: These are exactly the registrations that succeeded. The block is still held.
            unsafe {
                AudioObjectRemovePropertyListenerBlock(
                    kAudioObjectSystemObject as u32,
                    NonNull::from(address),
                    None,
                    RcBlock::as_ptr(&self.wake),
                );
            }
        }
    }
}

/// WebRTC returns an AudioDeviceID in its GUID field. That number may be different after
/// reconnecting. Use the same persistent UID Core Audio gives CPAL for both input and output.
pub(super) fn identifier(number: &str) -> Option<String> {
    use objc2::rc::Retained;
    use objc2_core_audio::{AudioObjectGetPropertyData, kAudioDevicePropertyDeviceUID};
    use objc2_foundation::NSString;
    let device = number.parse().ok()?;
    let address = AudioObjectPropertyAddress {
        mSelector: kAudioDevicePropertyDeviceUID,
        mScope: kAudioObjectPropertyScopeGlobal,
        mElement: kAudioObjectPropertyElementMain,
    };
    let mut uid: *mut NSString = std::ptr::null_mut();
    let mut size = size_of_val(&uid) as u32;
    // SAFETY: This property returns one retained CFString, toll-free bridged to NSString.
    // Both the pointer-sized output and its size live until the call returns.
    let status = unsafe {
        AudioObjectGetPropertyData(
            device,
            NonNull::from(&address),
            0,
            std::ptr::null(),
            NonNull::from(&mut size),
            NonNull::from(&mut uid).cast(),
        )
    };
    if status != 0 {
        return None;
    }
    // SAFETY: Take ownership of that +1 reference, if present.
    unsafe { Retained::from_raw(uid) }.map(|uid| uid.to_string())
}

fn device(speaker: Option<&str>) -> Option<cpal::Device> {
    let host = cpal::default_host();
    match speaker {
        None => host.default_output_device(),
        // An enumerated device uses an output unit bound to that device, even when it happens
        // to be the current default. A default output unit would silently follow a route change.
        Some(id) => host
            .output_devices()
            .ok()?
            .find(|device| device.id().is_ok_and(|it| it.id() == id)),
    }
}

pub(super) fn read(speaker: Option<&str>) -> Option<Format> {
    let config = device(speaker)?.default_output_config().ok()?;
    if config.sample_rate() == 0 || config.channels() == 0 {
        return None;
    }
    Some(Format {
        rate: config.sample_rate(),
        channels: config.channels(),
    })
}

/// The library's Mac output switches to the default on unplug, even without a new selection.
/// Keep it in silent mode throughout a named route. Only this device-bound stream is audible.
pub(super) struct Pinned {
    _stream: cpal::Stream,
    failed: Arc<AtomicBool>,
}

/// CPAL pauses a device-bound stream on a disconnect or nominal rate change. An overload
/// merely drops some frames and is reported on the realtime thread. Leave that stream alone.
fn on_error(failed: &AtomicBool, error: cpal::Error, wake: &impl Fn()) {
    if error.kind() != cpal::ErrorKind::Xrun && !failed.swap(true, Ordering::Relaxed) {
        wake();
    }
}

impl Pinned {
    pub fn ready(&self) -> bool {
        !self.failed.load(Ordering::Relaxed)
    }

    pub fn open(
        id: &str,
        render: impl Fn(&mut [f32], usize) + Send + 'static,
        wake: impl Fn() + Send + 'static,
    ) -> Result<(Self, u32, u32), Failure> {
        let device = device(Some(id)).ok_or(Failure::Missing)?;
        let config = device
            .default_output_config()
            .map_err(|_| Failure::Busy)?
            .config();
        let channels = usize::from(config.channels);
        let rate = config.sample_rate;
        if channels == 0 || !(8_000..=192_000).contains(&rate) || !rate.is_multiple_of(100) {
            return Err(Failure::Unsupported);
        }
        let failed = Arc::new(AtomicBool::default());
        let ended = failed.clone();
        let stream = device
            .build_output_stream(
                config,
                move |out: &mut [f32], _| render(out, channels),
                move |error| on_error(&ended, error, &wake),
                None,
            )
            .map_err(|_| Failure::Busy)?;
        let buffer = stream.buffer_size().unwrap_or(rate / 10);
        stream.play().map_err(|_| Failure::Busy)?;
        Ok((
            Self {
                _stream: stream,
                failed,
            },
            rate,
            buffer,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cpal::ErrorKind;
    use std::cell::Cell;

    #[test]
    fn a_stopped_stream_wakes_the_watcher_once_and_an_overload_does_not() {
        for reason in [ErrorKind::StreamInvalidated, ErrorKind::DeviceNotAvailable] {
            let failed = AtomicBool::default();
            let wakes = Cell::new(0);
            let wake = || wakes.set(wakes.get() + 1);
            on_error(&failed, ErrorKind::Xrun.into(), &wake);
            assert!(!failed.load(Ordering::Relaxed));
            assert_eq!(wakes.get(), 0);
            for _ in 0..2 {
                on_error(&failed, reason.into(), &wake);
            }
            assert!(failed.load(Ordering::Relaxed));
            assert_eq!(wakes.get(), 1);
        }
    }
}
