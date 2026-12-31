//! Core Audio notifies the existing device watcher. It never calls into WebRTC from an audio callback.
use super::output::Format;
use block2::RcBlock;
use objc2_core_audio::{
    AudioObjectAddPropertyListenerBlock, AudioObjectPropertyAddress,
    AudioObjectRemovePropertyListenerBlock, kAudioHardwarePropertyDefaultInputDevice,
    kAudioHardwarePropertyDefaultOutputDevice, kAudioHardwarePropertyDevices,
    kAudioObjectPropertyElementMain, kAudioObjectPropertyScopeGlobal, kAudioObjectSystemObject,
};
use std::ptr::NonNull;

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

/// Read the format without opening a stream. WebRTC uses the device identifier where provided,
/// falling back to its display name. The default output must follow the system instead.
pub(super) fn read(speaker: Option<&str>) -> Option<Format> {
    use cpal::traits::{DeviceTrait, HostTrait};

    let host = cpal::default_host();
    let device = match speaker {
        None => host.default_output_device()?,
        Some(id) => host.output_devices().ok()?.find(|device| {
            device.id().is_ok_and(|it| it.id() == id)
                || device.description().is_ok_and(|it| it.name() == id)
        })?,
    };
    let config = device.default_output_config().ok()?;
    if config.sample_rate() == 0 || config.channels() == 0 {
        return None;
    }
    Some(Format {
        rate: config.sample_rate(),
        channels: config.channels(),
    })
}
