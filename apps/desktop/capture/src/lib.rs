//! Pictures of the screen, recordings of it and of the person before it, and playing them: the devices behind
//! `ows_ui::capture`. Nothing here opens a window.
//!
//! - What a camera and a screen show comes from the engine of calls, which knows every system's cameras and screens and
//!   makes each picture as large as is asked for. A build without that library takes pictures of the screen and plays
//!   films, and records nothing.
//! - A film is made by the system's own encoders (`film`), and nothing of it is kept in memory: it goes to a file of
//!   its own, in a folder nobody else can look into, which goes away with the recording.
//! - `still` has the screen as it is now.

mod decode;
mod film;
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub mod mp4;
mod picture;
mod player;
#[cfg(any(test, feature = "testing"))]
pub mod pretended;
mod sound;
mod stage;
mod still;
#[cfg(test)]
mod tests;

use futures_channel::oneshot;
use futures_executor::block_on;
use gpui::Window;
use ows_calls::engine::{self, Camera, DeviceKind, Failure, Screen, Track};
use ows_ui::capture::{
    Capture, Device, Devices, Film, Later, Over, Permission, Picture, Show, Source, Stage, Stills,
    Tell, Trouble, Wish,
};
use sound::{Ear, Speaker};
use std::{
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

/// The devices of this computer.
pub fn devices() -> Arc<dyn Capture> {
    Arc::new(All(Arc::new(Own)))
}

/// Where everything comes from: this computer, or what is made up for a tour. All of it may take its time.
trait Origin: Send + Sync + 'static {
    fn cameras(&self) -> Vec<Device>;
    fn camera(&self, device: Option<String>) -> Result<Arc<dyn Track>, Trouble>;
    fn sources(&self) -> Result<Vec<Source>, Trouble>;
    fn screen(&self, id: Option<String>) -> Result<Arc<dyn Track>, Trouble>;
    fn microphones(&self) -> Vec<Device>;
    fn microphone(&self, device: Option<String>) -> Result<Ear, Trouble>;
    fn hears_computer(&self) -> bool;
    fn computer(&self) -> Result<Ear, Trouble>;
    fn speaker(&self) -> Result<Speaker, Trouble>;
    fn stills(&self, without_us: bool) -> Result<Stills, Trouble>;
    fn leaves_us_out(&self) -> bool;
    fn place(&self, over: Over, window: &Window);
    fn settings(&self, of: Permission) -> Option<&'static str>;
}

struct Own;
impl Origin for Own {
    fn cameras(&self) -> Vec<Device> {
        let all = ows_engine::engine().map(|engine| engine.devices());
        let all = all.unwrap_or_default().into_iter();
        all.filter(|device| device.kind == DeviceKind::Camera)
            .map(|engine::Device { id, name, .. }| Device { id, name })
            .collect()
    }
    fn camera(&self, device: Option<String>) -> Result<Arc<dyn Track>, Trouble> {
        let engine = ows_engine::engine().ok_or(Trouble::Unsupported)?;
        let camera = block_on(engine.camera(Camera { device }));
        camera.map_err(|failure| trouble(failure, Permission::Camera))
    }
    fn sources(&self) -> Result<Vec<Source>, Trouble> {
        let engine = ows_engine::engine().ok_or(Trouble::Unsupported)?;
        let source = |of: engine::Shareable| Source {
            id: of.id,
            name: of.name,
            window: of.window,
            picture: of.picture.map(stage::picture),
        };
        let all = block_on(engine.screens());
        let all = all.map_err(|failure| trouble(failure, Permission::Screen))?;
        Ok(all.into_iter().map(source).collect())
    }
    fn screen(&self, id: Option<String>) -> Result<Arc<dyn Track>, Trouble> {
        let engine = ows_engine::engine().ok_or(Trouble::Unsupported)?;
        // The sound of the computer is heard here, not there.
        let shared = block_on(engine.screen(Screen { id, sound: false }));
        shared
            .map(|shared| shared.picture)
            .map_err(|failure| trouble(failure, Permission::Screen))
    }
    fn microphones(&self) -> Vec<Device> {
        sound::microphones()
    }
    fn microphone(&self, device: Option<String>) -> Result<Ear, Trouble> {
        sound::microphone(device)
    }
    fn hears_computer(&self) -> bool {
        sound::hears_computer()
    }
    fn computer(&self) -> Result<Ear, Trouble> {
        sound::computer()
    }
    fn speaker(&self) -> Result<Speaker, Trouble> {
        Speaker::open()
    }
    fn stills(&self, without_us: bool) -> Result<Stills, Trouble> {
        still::all(without_us)
    }
    fn leaves_us_out(&self) -> bool {
        still::LEAVES_US_OUT
    }
    fn place(&self, over: Over, window: &Window) {
        still::place(over, window);
    }
    fn settings(&self, of: Permission) -> Option<&'static str> {
        still::settings(of)
    }
}

/// What the engine says of a camera or a screen.
fn trouble(failure: Failure, of: Permission) -> Trouble {
    match failure {
        Failure::Denied => Trouble::Denied(of),
        Failure::Missing => Trouble::Missing,
        Failure::Busy => Trouble::Busy,
        Failure::Unsupported => Trouble::Unsupported,
        Failure::Dismissed => Trouble::Dismissed,
        Failure::Other(why) => Trouble::Other(why),
    }
}

struct All<O>(Arc<O>);
impl<O: Origin> All<O> {
    /// Does something on a thread of its own: every system takes its time for its devices, or asks the person first.
    fn aside<T: Send + 'static>(
        &self,
        act: impl FnOnce(&O) -> Result<T, Trouble> + Send + 'static,
    ) -> Later<T> {
        let (answer, answered) = oneshot::channel();
        let origin = self.0.clone();
        let thread = std::thread::Builder::new().name("capture".into());
        // Without a thread nobody answers, which is a trouble as well.
        let _ = thread.spawn(move || answer.send(act(&origin)));
        answered
    }
}

impl<O: Origin> Capture for All<O> {
    fn stills(&self, without_us: bool) -> Later<Stills> {
        self.aside(move |origin| origin.stills(without_us))
    }
    fn leaves_us_out(&self) -> bool {
        self.0.leaves_us_out()
    }

    fn devices(&self) -> Later<Devices> {
        self.aside(|origin| {
            Ok(Devices {
                cameras: origin.cameras(),
                microphones: origin.microphones(),
            })
        })
    }

    fn sources(&self) -> Later<Vec<Source>> {
        self.aside(O::sources)
    }
    fn hears_computer(&self) -> bool {
        self.0.hears_computer()
    }

    fn open(&self, wish: Wish) -> Later<Arc<dyn Stage>> {
        self.aside(move |origin| open(origin, wish).map(|set| Arc::new(set) as _))
    }
    fn film(&self, path: PathBuf, sink: Tell<Picture>) -> Later<Arc<dyn Film>> {
        let origin = self.0.clone();
        self.aside(move |_| {
            let speak = Box::new(move || origin.speaker());
            let player = player::Player::new(film::read(&path)?, speak, sink)?;
            Ok(Arc::new(player) as _)
        })
    }

    fn poster(&self, path: &Path) -> Option<Picture> {
        let mut film = film::read(path).ok()?;
        // The very first picture is often black.
        film.seek((film.about().length / 4).min(Duration::from_secs(1)))
            .ok()?;
        Some(film.picture().ok()??.1)
    }
    fn decode(&self, bytes: &[u8]) -> Option<Picture> {
        decode::picture(bytes)
    }

    fn place(&self, over: Over, window: &Window) {
        self.0.place(over, window);
    }
    fn settings(&self, of: Permission) -> Option<&'static str> {
        self.0.settings(of)
    }
}

fn open(origin: &impl Origin, wish: Wish) -> Result<stage::Set, Trouble> {
    let (track, screen) = match wish.show {
        Show::Camera(device) => (origin.camera(device)?, false),
        Show::Screen(id) => (origin.screen(id)?, true),
    };
    // Closes what is open if one of the next fails.
    let mut set = stage::Set::new(track, screen, wish.limit);
    let mut ears = vec![];
    if wish.narrated {
        match origin.microphone(wish.microphone) {
            Ok(ear) => {
                set.narrated = true;
                ears.push(ear);
            }
            // A screen is worth recording without a voice. Whoever records is told.
            Err(_) if screen => {}
            Err(trouble) => return Err(trouble),
        }
    }
    if wish.computer {
        match origin.computer() {
            Ok(ear) => ears.push(ear),
            Err(why) => eprintln!("the computer is not heard: {why:?}"),
        }
    }
    set.ears = Arc::new(ears);
    Ok(set)
}
