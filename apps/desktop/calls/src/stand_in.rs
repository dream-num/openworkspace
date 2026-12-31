//! A stand-in for the media library, for tests: devices that are made up, and a picture and a sound that move. It
//! carries no call: whatever a test wants to see of the others it is handed as one of these tracks.

use crate::{
    contract::IceServer,
    engine::{
        Camera, Connection, Device, DeviceKind, Engine, Failure, Frame, Later, Microphone, Screen,
        Shareable, Shared, Sound, State, Tell, Track, Watch,
    },
    rtp::Kind,
};
use futures_channel::oneshot;
use ows_backdrop::{Effects, Open, Picture, Stage};
use std::{
    future::ready,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering},
        mpsc::{RecvTimeoutError, channel},
    },
    thread,
    time::{Duration, Instant},
};

/// Takes as long as the sound would, without a speaker.
pub fn silently(sound: &Sound, over: Tell<()>) -> Watch {
    let (end, ended) = channel::<()>();
    let length = sound.length();
    thread::spawn(move || {
        if ended.recv_timeout(length) == Err(RecvTimeoutError::Timeout) {
            over(());
        }
    });
    Watch::new(Arc::default(), move || drop(end))
}

/// What the stand-in's camera shows, `step` thirtieths of a second after it began: somebody with a face, swaying before
/// a wall of this colour with books on it, and a mark that runs along the lower edge.
pub fn picture(step: u64, width: u32, height: u32, colour: [u8; 3]) -> Frame {
    let (across, down) = (width as f32, height as f32);
    let turn = step as f32 / 30.;
    let (x, y) = (
        across * (0.5 + 0.05 * (turn * 1.3).sin()),
        down * (0.42 + 0.015 * (turn * 2.1).sin()),
    );
    // The face is 100 wide to each side of its middle.
    let size = 132. / (down * 0.17);
    let mark = across * (turn * 0.2).fract();
    let mut points = Vec::with_capacity((width * height * 4) as usize);
    for row in 0..height {
        let light = 1.15 - 0.45 * row as f32 / down;
        let wall = colour.map(|part| (f32::from(part) * light).min(255.) as u8);
        let books = wall.map(|part| part / 2);
        let shelf = (0.22..0.52).contains(&(row as f32 / down));
        let own = Row::of((row as f32 - y) * size);
        for column in 0..width {
            let at = column as f32;
            let wall = if shelf && is_book(at / across) {
                books
            } else {
                wall
            };
            let seen = if row as f32 > down * 0.97 && (at - mark).abs() < across * 0.04 {
                [255, 255, 255]
            } else {
                own.at((at - x) * size).unwrap_or(wall)
            };
            points.extend_from_slice(&[seen[2], seen[1], seen[0], 255]);
        }
    }
    Frame {
        width,
        height,
        points: Arc::new(points),
    }
}

/// Whether a book stands here on the shelves to both sides of the person, which a blur has to make out as nothing.
fn is_book(across: f32) -> bool {
    let from_edge = across.min(1. - across);
    (0.1..0.26).contains(&from_edge) && (((from_edge - 0.1) / 0.02) as u32).is_multiple_of(2)
}

/// A row through the person of [`picture`], this far under the middle of their face. They are drawn well enough for the
/// network that tells a person from their room to take them for one.
struct Row {
    y: f32,
    /// How far the shoulders reach to each side.
    shoulders: f32,
}
impl Row {
    fn of(y: f32) -> Self {
        let up = ((610. - y) / 445.).clamp(0., 1.);
        Self {
            y,
            shoulders: 290. * (1. - up.powf(2.5)).powf(0.4),
        }
    }
    fn at(&self, x: f32) -> Option<[u8; 3]> {
        const HAIR: [u8; 3] = [45, 31, 24];
        let (y, side) = (self.y, x.abs());
        if side > 290. {
            return None;
        }
        let within = |middle: (f32, f32), wide: f32, high: f32| {
            let (x, y) = ((side - middle.0) / wide, (y - middle.1) / high);
            x * x + y * y < 1.
        };
        let brow = (side - 38.).hypot(y + 4.);
        Some(if within((38., -14.), 8., 8.) {
            [58, 38, 24]
        } else if within((38., -14.), 17., 9.) {
            [255, 255, 255]
        } else if (27.5..32.5).contains(&brow) && y < -28. {
            HAIR
        } else if within((0., 68.), 32., 9.) {
            [168, 71, 63]
        } else if within((0., 0.), 100., 132.) && y > -102. {
            // The light comes from the upper left.
            let dark = ((x + 30.).hypot(y + 50.) / 170.).min(1.);
            let shade = |light: f32, less: f32| (light - less * dark) as u8;
            [shade(242., 57.), shade(201., 73.), shade(168., 76.)]
        } else if side < self.shoulders && y > 165. {
            [70, 95, 142]
        } else if side < 52. && y > 0. {
            [169, 113, 79]
        } else if within((0., -50.), 128., 150.) {
            HAIR
        } else {
            return None;
        })
    }
}

/// What the stand-in's screen shows: a page of lines, one of which is marked and moves on.
pub fn page(step: u64, width: u32, height: u32) -> Frame {
    let line = (height / 24).max(8);
    let marked = (step / 15 % 20) as u32 + 2;
    let mut points = Vec::with_capacity((width * height * 4) as usize);
    for row in 0..height {
        let number = row / line;
        let written =
            number > 1 && number < 22 && row % line > line / 3 && row % line < line * 3 / 4;
        let long = width * (55 + number * 37 % 35) / 100;
        for column in 0..width {
            let seen: [u8; 3] = if row < line {
                [26, 115, 232]
            } else if written && column > width / 12 && column < long {
                if number == marked {
                    [26, 115, 232]
                } else {
                    [95, 99, 104]
                }
            } else {
                [255, 255, 255]
            };
            points.extend_from_slice(&[seen[2], seen[1], seen[0], 255]);
        }
    }
    Frame {
        width,
        height,
        points: Arc::new(points),
    }
}

/// What a stand-in shows, by the pictures that went before.
type Paint = Arc<dyn Fn(u64) -> Frame + Send + Sync>;

/// A track that is made up. Its picture moves only while somebody looks at it.
pub struct Moving {
    id: String,
    paint: Option<Paint>,
    /// What stands behind the person, for a camera.
    effects: Option<(Effects, Arc<Open>)>,
    size: Option<(u32, u32)>,
    enabled: AtomicBool,
    over: AtomicBool,
    told: Mutex<Option<Tell<()>>>,
    began: Instant,
}
impl Moving {
    pub fn new(paint: Option<Paint>) -> Arc<Self> {
        Self::made(paint, None)
    }
    fn made(paint: Option<Paint>, effects: Option<(Effects, Arc<Open>)>) -> Arc<Self> {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        let size = paint.as_ref().map(|paint| paint(0));
        Arc::new(Self {
            id: format!("made-up-{}", NEXT.fetch_add(1, Ordering::Relaxed)),
            size: size.map(|frame| (frame.width, frame.height)),
            paint,
            effects,
            enabled: AtomicBool::new(true),
            over: AtomicBool::new(false),
            told: Mutex::default(),
            began: Instant::now(),
        })
    }
    /// What somebody else's camera shows.
    pub fn camera(colour: [u8; 3]) -> Arc<Self> {
        Self::made(Some(Self::wall(colour)), None)
    }
    /// The person's own camera, whose pictures go through what they chose to stand behind them.
    fn own(colour: [u8; 3], effects: Effects, eye: Arc<Open>) -> Arc<Self> {
        Self::made(Some(Self::wall(colour)), Some((effects, eye)))
    }
    fn wall(colour: [u8; 3]) -> Paint {
        Arc::new(move |step| picture(step, 640, 360, colour))
    }
    pub fn screen() -> Arc<Self> {
        Self::new(Some(Arc::new(|step| page(step, 960, 600))))
    }
    pub fn sound() -> Arc<Self> {
        Self::new(None)
    }
    /// As when the device is unplugged.
    pub fn gone(&self) {
        self.over.store(true, Ordering::Relaxed);
        if let Some(told) = &*self.told.lock().unwrap() {
            told(());
        }
    }
}
impl Track for Moving {
    fn id(&self) -> String {
        self.id.clone()
    }
    fn kind(&self) -> Kind {
        if self.paint.is_some() {
            Kind::Video
        } else {
            Kind::Audio
        }
    }
    fn enabled(&self) -> bool {
        self.enabled.load(Ordering::Relaxed)
    }
    fn enable(&self, on: bool) {
        self.enabled.store(on, Ordering::Relaxed);
    }
    fn size(&self) -> Option<(u32, u32)> {
        self.size
    }
    /// Somebody who speaks for a moment and pauses for a moment.
    fn level(&self) -> f32 {
        let turn = self.began.elapsed().as_secs_f32();
        if self.paint.is_some() || !self.enabled() || turn % 4. > 2.5 {
            return 0.;
        }
        0.2 + 0.15 * (turn * 9.).sin()
    }
    fn stop(&self) {
        self.over.store(true, Ordering::Relaxed);
    }
    fn ended(&self) -> bool {
        self.over.load(Ordering::Relaxed)
    }
    fn on_ended(&self, told: Tell<()>) {
        *self.told.lock().unwrap() = Some(told);
    }
    fn watch(&self, sink: Tell<Frame>) -> Watch {
        let Some(paint) = self.paint.clone() else {
            return Watch::none();
        };
        let (end, ended) = channel::<()>();
        let began = self.began;
        let sink = through(self.effects.clone(), sink);
        thread::spawn(move || {
            let mut shown = None;
            loop {
                let step = (began.elapsed().as_millis() * 30 / 1000) as u64;
                if shown != Some(step) {
                    sink(paint(step));
                    shown = Some(step);
                }
                let wait = ended.recv_timeout(Duration::from_millis(33));
                if wait != Err(RecvTimeoutError::Timeout) {
                    return;
                }
            }
        });
        Watch::new(Arc::<AtomicU32>::default(), move || drop(end))
    }
}

/// Hands pictures on, those of a camera by the way a real one's take.
fn through(effects: Option<(Effects, Arc<Open>)>, sink: Tell<Frame>) -> impl Fn(Frame) + Send {
    let sink = Arc::new(sink);
    let to = sink.clone();
    let outlet = move |size, draw: &mut dyn FnMut(ows_backdrop::Canvas)| {
        let mut made = Picture::default();
        made.resize(size);
        draw(made.canvas());
        to(Frame {
            width: size.0 as u32,
            height: size.1 as u32,
            points: Arc::new(made.seen()),
        });
    };
    let stage = effects.map(|(effects, eye)| Stage::with(effects, eye, Arc::new(outlet)));
    move |frame| {
        let Some(stage) = stage.as_ref().filter(|stage| stage.on()) else {
            return sink(frame);
        };
        let size = (frame.width as usize, frame.height as usize);
        let (points, _) = frame.points.as_chunks::<4>();
        let points: Vec<u8> = points.iter().flat_map(|it| [it[2], it[1], it[0]]).collect();
        let Some(mut own) = Picture::of(size.0, size.1, &points) else {
            return;
        };
        stage.put(size, |to| {
            for (to, from) in to.into_iter().zip(own.canvas()) {
                to.points.copy_from_slice(from.points);
            }
        });
    }
}

/// The engine that is made up.
#[derive(Default)]
pub struct StandIn {
    effects: Effects,
    /// The output selected on the shared engine, including between calls.
    pub speaker: Mutex<Option<String>>,
    speaker_problem: Mutex<Option<Failure>>,
    listeners: Mutex<Vec<std::sync::Weak<Tell<()>>>>,
    /// What tells the person from their room, where a test wants it to be slow or to fail.
    pub eye: Mutex<Option<Arc<Open>>>,
    /// The ways this computer is reached by, or why none are looked for.
    pub ways: Mutex<Option<Result<Vec<String>, Failure>>>,
    /// What opening a device ends with, where a test wants to see a failure.
    pub refuses: Mutex<Option<Failure>>,
    asked: Mutex<Vec<String>>,
    held: Mutex<Option<oneshot::Receiver<()>>>,
}
impl StandIn {
    pub fn speaker_fails(&self, failure: Option<Failure>) {
        *self.speaker_problem.lock().unwrap() = failure;
        let mut listeners = self.listeners.lock().unwrap();
        listeners.retain(|listener| {
            let Some(tell) = listener.upgrade() else {
                return false;
            };
            tell(());
            true
        });
    }
    /// Which devices were asked for since this was read last.
    pub fn asked(&self) -> Vec<String> {
        std::mem::take(&mut *self.asked.lock().unwrap())
    }
    /// The next device opens only once this is answered or given up.
    pub fn hold(&self) -> oneshot::Sender<()> {
        let (go, held) = oneshot::channel();
        *self.held.lock().unwrap() = Some(held);
        go
    }
    fn open<T: Send + 'static>(&self, what: &str, device: Option<String>, opened: T) -> Later<T> {
        let device = device
            .map(|device| format!(" {device}"))
            .unwrap_or_default();
        self.asked.lock().unwrap().push(format!("{what}{device}"));
        let refused = self.refuses.lock().unwrap().clone();
        let held = self.held.lock().unwrap().take();
        Box::pin(async move {
            if let Some(held) = held {
                let _ = held.await;
            }
            refused.map_or(Ok(opened), Err)
        })
    }
}
/// The devices there are, by kind and name.
const DEVICES: [(DeviceKind, &str); 6] = [
    (DeviceKind::Microphone, "Built-in microphone"),
    (DeviceKind::Microphone, "Headset"),
    (DeviceKind::Camera, "Built-in camera"),
    (DeviceKind::Camera, "Desk camera"),
    (DeviceKind::Speaker, "Built-in speakers"),
    (DeviceKind::Speaker, "Headset"),
];
impl Engine for StandIn {
    fn connection(
        &self,
        _: &[IceServer],
        _: bool,
        _: Tell<State>,
    ) -> Result<Arc<dyn Connection>, Failure> {
        Err(Failure::Unsupported)
    }
    fn devices(&self) -> Vec<Device> {
        let all = DEVICES.iter();
        all.map(|(kind, name)| Device {
            kind: *kind,
            id: name.to_lowercase().replace(' ', "-"),
            name: (*name).to_owned(),
        })
        .collect()
    }
    fn on_devices(&self, told: Tell<()>) -> Watch {
        let told = Arc::new(told);
        self.listeners.lock().unwrap().push(Arc::downgrade(&told));
        Watch::new(Arc::default(), move || drop(told))
    }
    fn screens(&self) -> Later<Vec<Shareable>> {
        let screen = |id: &str, name: &str, window| Shareable {
            id: id.to_owned(),
            name: name.to_owned(),
            window,
            picture: Some(page(0, 320, 200)),
        };
        Box::pin(ready(Ok(vec![
            screen("screen:1", "Screen 1", false),
            screen("window:1", "Notes", true),
            screen("window:2", "Budget", true),
        ])))
    }
    fn microphone(&self, wish: Microphone) -> Later<Arc<dyn Track>> {
        self.open("microphone", wish.device, Moving::sound())
    }
    fn camera(&self, wish: Camera) -> Later<Arc<dyn Track>> {
        let other = wish.device.as_deref() == Some("desk-camera");
        let wall = if other {
            [129, 201, 149]
        } else {
            [138, 180, 248]
        };
        let eye = self.eye.lock().unwrap().clone();
        let eye = eye.unwrap_or_else(|| Arc::new(ows_backdrop::eye));
        let camera = Moving::own(wall, self.effects.clone(), eye);
        self.open("camera", wish.device, camera)
    }
    fn effects(&self) -> Effects {
        self.effects.clone()
    }
    fn gather(&self, _: &[IceServer], relay_only: bool, _: Duration) -> Later<Vec<String>> {
        let set = self.ways.lock().unwrap().clone();
        let own = "candidate:1 1 udp 2122260223 192.0.2.10 54321 typ host";
        let made = if relay_only {
            vec![]
        } else {
            vec![own.to_owned()]
        };
        Box::pin(ready(set.unwrap_or(Ok(made))))
    }
    fn screen(&self, wish: Screen) -> Later<Shared> {
        let shared = Shared {
            picture: Moving::screen(),
            sound: None,
        };
        self.open("screen", wish.id, shared)
    }
    fn speaker(&self, device: Option<&str>) -> Result<(), Failure> {
        *self.speaker.lock().unwrap() = device.map(str::to_owned);
        self.speaker_problem().map_or(Ok(()), Err)
    }
    fn speaker_problem(&self) -> Option<Failure> {
        self.speaker_problem.lock().unwrap().clone()
    }
    fn chime(&self, _: Option<&str>) -> Result<(), Failure> {
        Ok(())
    }
    fn say(&self, sound: Sound, _: Option<&str>, over: Tell<()>) -> Result<Watch, Failure> {
        Ok(silently(&sound, over))
    }
    fn measure(&self, _: Arc<dyn Track>) -> Watch {
        Watch::none()
    }
    fn listen(&self, _: Arc<dyn Track>, _: Tell<Vec<i16>>) -> Watch {
        Watch::none()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ows_backdrop::Behind;

    /// The effects take the drawn figure for a person, so that a tour shows what they do.
    #[test]
    fn somebody_else_stands_nowhere_and_the_person_before_what_they_chose() {
        let engine = StandIn::default();
        let effects = engine.effects();
        effects.choose(Some(Behind::Colours([[200, 30, 30]; 3])));
        let camera = Moving::own(
            [138, 180, 248],
            effects.clone(),
            Arc::new(ows_backdrop::eye),
        );
        let newest = Arc::<Mutex<Option<Frame>>>::default();
        let to = newest.clone();
        let _watch = camera.watch(Box::new(move |frame| *to.lock().unwrap() = Some(frame)));
        let began = Instant::now();
        while !effects.state().works() {
            assert!(began.elapsed() < Duration::from_secs(20), "it never came");
            thread::sleep(Duration::from_millis(20));
        }
        thread::sleep(Duration::from_millis(500));
        let frame = newest.lock().unwrap().take().unwrap();
        let red = |x: u32, y: u32| frame.points[((y * frame.width + x) * 4 + 2) as usize];
        let blue = |x: u32, y: u32| frame.points[((y * frame.width + x) * 4) as usize];
        // The wall in a corner, the forehead wherever they sway, and the shoulders at the foot.
        assert!(red(20, 20) > 180 && blue(20, 20) < 60, "the wall is gone");
        assert!(
            red(320, 124) > 170 && blue(320, 124) > 80,
            "the face is there"
        );
        assert!(blue(320, 330) > 110, "and so are the shoulders");
    }
}
