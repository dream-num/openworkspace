//! Making a film and reading one, by what each system has for it: AVFoundation on a Mac, Media Foundation on Windows,
//! both with H.264 and AAC in an MP4 file. Linux has neither. There a film has VP9 and Opus in the same kind of file,
//! which WebRTC's library makes and every browser plays, and a film with H.264 is left to the browser.

#[cfg(all(feature = "webrtc", any(target_os = "linux", test)))]
mod free;
mod heard;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(any(windows, test))]
mod nv12;
#[cfg(windows)]
mod windows;

#[cfg(all(target_os = "linux", feature = "webrtc"))]
use free as system;
#[cfg(target_os = "macos")]
use macos as system;
#[cfg(windows)]
use windows as system;

use ows_ui::capture::{Picture, Trouble};
use std::{path::Path, time::Duration};

/// How many values of sound a second a film has.
pub const RATE: u32 = 48_000;
/// What the page's recorder gives a camera, a screen and the sound (`platform/client-core/src/recorder`).
pub const CAMERA: u32 = 1_500_000;
pub const SCREEN: u32 = 2_500_000;
#[cfg_attr(all(target_os = "linux", not(feature = "webrtc")), allow(dead_code))]
pub const SOUND: u32 = 96_000;
/// No picture that is shown in the client is wider. A film may be larger.
const WIDEST: u32 = 1920;

/// What a film is to be.
#[derive(Clone, Copy, Debug)]
#[cfg_attr(all(target_os = "linux", not(feature = "webrtc")), allow(dead_code))]
pub struct Plan {
    /// Both sides are even.
    pub size: (u32, u32),
    pub bits: u32,
    /// A screen, not a camera: mostly text. The systems' own encoders find that out for themselves.
    #[cfg_attr(
        not(all(feature = "webrtc", any(target_os = "linux", test))),
        allow(dead_code)
    )]
    pub screen: bool,
    pub sound: bool,
}

/// Writes a film, piece by piece, to its file.
pub trait Write: Send {
    /// A picture of the planned size, which is seen from `at` on.
    fn picture(&mut self, picture: &Picture, at: Duration) -> Result<(), String>;
    /// What is heard after what was heard before: one channel, [`RATE`] values a second.
    fn sound(&mut self, values: &[i16]) -> Result<(), String>;
    /// Ends it. Before that the file is no film.
    fn finish(self: Box<Self>, end: Duration) -> Result<(), String>;
}
pub fn write(path: &Path, plan: Plan) -> Result<Box<dyn Write>, Trouble> {
    #[cfg(any(not(target_os = "linux"), feature = "webrtc"))]
    return Ok(Box::new(system::Writer::new(path, plan)?));
    #[cfg(all(target_os = "linux", not(feature = "webrtc")))]
    Err(unable(path, plan.size))
}

#[derive(Clone, Copy, Debug)]
pub struct About {
    pub length: Duration,
    /// As it is seen: a telephone that was held upright gives a high picture. Nothing by nothing for a sound alone.
    pub size: (u32, u32),
    pub sound: bool,
}

/// Left and right, [`RATE`] of them a second.
pub type Values = Vec<[i16; 2]>;

/// Reads a film from its file. Pictures and sound are asked for side by side, each in its own order.
pub trait Read: Send {
    fn about(&self) -> About;
    /// The next picture and when it is seen, or nothing at the end.
    fn picture(&mut self) -> Result<Option<(Duration, Picture)>, String>;
    fn sound(&mut self) -> Result<Option<(Duration, Values)>, String>;
    /// Goes on from there. The first picture is the one that is seen then.
    fn seek(&mut self, to: Duration) -> Result<(), String>;
}
/// `Unsupported` for a film this system cannot read. A sound without pictures is read as well.
pub fn read(path: &Path) -> Result<Box<dyn Read>, Trouble> {
    #[cfg(any(not(target_os = "linux"), feature = "webrtc"))]
    let film = system::Reader::new(path).map(|film| Box::new(film) as Box<dyn Read>);
    #[cfg(all(target_os = "linux", not(feature = "webrtc")))]
    let film: Result<Box<dyn Read>, Trouble> = Err(unable(path, (0, 0)));
    film.or_else(|trouble| {
        let heard = heard::read(path).ok_or(trouble)?;
        Ok(Box::new(heard))
    })
}
/// A client for Linux that was built without WebRTC's library has nothing that makes or reads films.
#[cfg(all(target_os = "linux", not(feature = "webrtc")))]
fn unable(path: &Path, size: (u32, u32)) -> Trouble {
    eprintln!("no film at {}: {size:?}", path.display());
    Trouble::Unsupported
}

/// The size a picture of this one is read in: as it is, or as wide as the client shows it at most.
#[cfg_attr(target_os = "linux", allow(dead_code))]
fn seen((width, height): (u32, u32)) -> (u32, u32) {
    if width <= WIDEST {
        return (width, height);
    }
    (WIDEST, (height * WIDEST / width).max(2) & !1)
}

#[cfg(all(test, any(not(target_os = "linux"), feature = "webrtc")))]
pub mod tests;
