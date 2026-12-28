//! A sound without pictures that the system does not read, and this client does: WAV and MP3 on Linux.

use super::{About, RATE, Values};
use ows_sound::rate::Flow;
use ows_ui::{
    capture::Picture,
    voice::{self, Samples},
};
use std::{path::Path, time::Duration};

/// It is taken into memory whole, an hour of it as some hundred MB.
const MOST: u64 = 64 * 1024 * 1024;
/// How many values are given at once.
const PIECE: usize = 4096;

pub struct Reader {
    sound: Samples,
    next: usize,
    flow: Flow,
}

pub fn read(path: &Path) -> Option<Reader> {
    let ending = path.extension()?.to_string_lossy().to_ascii_lowercase();
    let fits = ["mp3", "wav"].contains(&&*ending) && path.metadata().ok()?.len() <= MOST;
    let bytes = fits.then(|| std::fs::read(path).ok())??;
    let sound = voice::Reader::with(ows_sound::devices()).read("audio/mpeg", &bytes)?;
    (!sound.values.is_empty()).then(|| Reader {
        flow: Flow::new(sound.rate, RATE),
        next: 0,
        sound,
    })
}

impl super::Read for Reader {
    fn about(&self) -> About {
        About {
            length: self.sound.length(),
            size: (0, 0),
            sound: true,
        }
    }
    fn picture(&mut self) -> Result<Option<(Duration, Picture)>, String> {
        Ok(None)
    }
    fn sound(&mut self) -> Result<Option<(Duration, Values)>, String> {
        let all = &self.sound.values;
        while self.next < all.len() {
            let at = Duration::from_secs_f64(self.next as f64 / f64::from(self.sound.rate));
            let piece = &all[self.next..all.len().min(self.next + PIECE)];
            self.next += piece.len();
            let piece = piece.iter().map(|value| f32::from(*value) / 32_768.);
            let values = self.flow.take(piece);
            if !values.is_empty() {
                return Ok(Some((at, values.into_iter().map(|one| [one; 2]).collect())));
            }
        }
        Ok(None)
    }
    fn seek(&mut self, to: Duration) -> Result<(), String> {
        let at = (to.as_secs_f64() * f64::from(self.sound.rate)) as usize;
        (self.next, self.flow) = (at, Flow::new(self.sound.rate, RATE));
        Ok(())
    }
}
