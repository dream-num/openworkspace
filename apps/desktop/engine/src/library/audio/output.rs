//! The speaker selected for a call. A device number is only valid for one ordering of the list.

use ows_calls::engine::Failure;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Format {
    pub rate: u32,
    pub channels: u16,
}

pub(super) trait Speakers {
    fn enable(&self, enabled: bool);
    fn select(&self, speaker: Option<&str>) -> Result<u16, Failure>;
    fn initialized(&self) -> bool;
    fn format(&self, _speaker: Option<&str>) -> Option<Format> {
        None
    }
}

#[derive(Default)]
pub(super) struct Output {
    /// Only the person may change this. None follows the system.
    speaker: Option<String>,
    /// None while the selected device is unavailable. The call still receives sound in silence.
    position: Option<u16>,
    /// A playing speaker must start again. While paused the library always reports uninitialized.
    resume: bool,
    format: Option<Format>,
}

impl Output {
    pub fn choose(
        &mut self,
        devices: &impl Speakers,
        speaker: Option<&str>,
    ) -> Result<(), Failure> {
        self.speaker = speaker.map(str::to_owned);
        self.open(devices)
    }

    /// No receive stream from a previous call is still using the devices.
    pub fn acquire(&mut self, devices: &impl Speakers) -> Result<(), Failure> {
        self.resume = false;
        self.open(devices)
    }

    /// A sound requested before the speaker changed must not redirect or resume a meeting.
    pub fn can_play(&self, speaker: Option<&str>) -> bool {
        self.position.is_some() && self.speaker.as_deref() == speaker
    }

    fn pause(&mut self, devices: &impl Speakers) {
        self.resume |= devices.initialized();
        devices.enable(false);
        self.position = None;
        self.format = None;
    }

    fn open(&mut self, devices: &impl Speakers) -> Result<(), Failure> {
        // Keep the platform output off throughout selection, including on failure. The library keeps
        // receiving and mixing, and starts the platform again only if there are still receive streams.
        self.pause(devices);
        let speaker = self.speaker.as_deref();
        let position = devices.select(speaker)?;
        devices.enable(true);
        // A headset can be listed for several checks before it accepts audio again.
        if self.resume && !devices.initialized() {
            self.pause(devices);
            return Err(Failure::Busy);
        }
        self.resume = false;
        self.position = Some(position);
        self.format = devices.format(speaker);
        Ok(())
    }

    pub fn follow(&mut self, devices: &impl Speakers, speakers: &[String], default_changed: bool) {
        let position = match &self.speaker {
            Some(speaker) => speakers.iter().position(|id| id == speaker),
            None => (!speakers.is_empty()).then_some(0),
        };
        let Some(position) = position else {
            if self.position.is_some() {
                self.pause(devices);
            }
            return;
        };
        if self.position.map(usize::from) != Some(position)
            || (self.speaker.is_none() && default_changed)
        {
            // A missing or busy device will be tried again even if the list no longer changes.
            let _ = self.open(devices);
        } else {
            self.check_format(devices);
        }
    }

    pub fn check_format(&mut self, devices: &impl Speakers) {
        if self.position.is_none() {
            return;
        }
        // Core Audio can briefly report no format when switching a headset to or from two-way audio.
        let Some(current) = devices.format(self.speaker.as_deref()) else {
            return;
        };
        let previous = self.format.replace(current);
        if previous.is_some_and(|last| last != current) && devices.initialized() {
            let _ = self.open(devices);
        }
    }
}

#[cfg(test)]
mod tests;
