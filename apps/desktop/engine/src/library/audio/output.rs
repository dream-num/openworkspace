//! The speaker selected for a call. A device number is only valid for one ordering of the list.

use ows_calls::engine::Failure;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Format {
    pub rate: u32,
    pub channels: u16,
}

pub(super) trait Speakers {
    fn pause(&self);
    fn start(&self, speaker: Option<&str>) -> Result<(), Failure>;
    fn receiving(&self) -> bool;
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
    pub problem: Option<Failure>,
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

    /// A sound requested before the speaker changed must not redirect or resume a meeting.
    pub fn can_play(&self, speaker: Option<&str>) -> bool {
        self.position.is_some() && self.speaker.as_deref() == speaker
    }

    fn pause(&mut self, devices: &impl Speakers) {
        devices.pause();
        self.position = None;
        self.format = None;
    }

    pub fn open(&mut self, devices: &impl Speakers) -> Result<(), Failure> {
        self.pause(devices);
        let speaker = self.speaker.as_deref();
        let opened = devices.select(speaker).and_then(|position| {
            devices.start(speaker)?;
            Ok(position)
        });
        match opened {
            Ok(position) => {
                self.problem = None;
                self.position = Some(position);
                self.format = devices.format(speaker);
                Ok(())
            }
            Err(failure) => {
                self.pause(devices);
                self.problem = Some(failure.clone());
                Err(failure)
            }
        }
    }

    pub fn follow(&mut self, devices: &impl Speakers, speakers: &[String], default_changed: bool) {
        let position = match &self.speaker {
            Some(speaker) => speakers.iter().position(|id| id == speaker),
            None => (!speakers.is_empty()).then_some(0),
        };
        let Some(position) = position else {
            if self.position.is_some() {
                self.pause(devices);
                self.problem = Some(Failure::Missing);
            }
            return;
        };
        if self.position.map(usize::from) != Some(position)
            || (self.speaker.is_none() && default_changed)
            || (devices.receiving() && !devices.initialized())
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
