//! A computer that is made up, for tours and tests: a drawn screen, a drawn person before the camera who hums a note,
//! and a speaker nobody hears. Everything between them is what a person's own computer does.

use crate::{
    All, Origin,
    film::RATE,
    sound::{Ear, Say, Speaker},
};
use gpui::Window;
use ows_calls::{
    engine::{Frame, Track},
    stand_in::Moving,
};
use ows_ui::capture::{
    Capture, Device, Over, Permission, Picture, Source, Standing, Still, Stills, Trouble,
};
use std::{
    f32::consts::TAU,
    sync::{
        Arc, Mutex,
        mpsc::{RecvTimeoutError, channel},
    },
    time::{Duration, Instant},
};

/// What the computer that is made up refuses, for the states a person seldom sees.
#[derive(Default)]
pub struct Moods {
    /// What a picture of the screen, a recording and the microphone end with.
    pub stills: Mutex<Option<Trouble>>,
    pub devices: Mutex<Option<Trouble>>,
    pub microphone: Mutex<Option<Trouble>>,
}

/// The computer that is made up, and what it refuses.
pub fn pretended() -> (Arc<dyn Capture>, Arc<Moods>) {
    let moods = Arc::<Moods>::default();
    let computer = Computer {
        moods: moods.clone(),
    };
    (Arc::new(All(Arc::new(computer))), moods)
}

struct Computer {
    moods: Arc<Moods>,
}
impl Origin for Computer {
    fn cameras(&self) -> Vec<Device> {
        named(["Built-in camera", "Desk camera"])
    }
    fn camera(&self, _: Option<String>) -> Result<Arc<dyn Track>, Trouble> {
        self.opens().map(|()| track(person) as _)
    }
    fn sources(&self) -> Result<Vec<Source>, Trouble> {
        self.opens()?;
        let whole = desk((960, 600), 0);
        let part = |[left, top, width, height]: [i32; 4]| {
            let side = |side: i32| side as u32 * 2 / 3;
            whole.part((side(left), side(top)), (side(width), side(height)))
        };
        let source = |id: &str, name: &str, picture: &Picture| Source {
            id: id.into(),
            name: name.into(),
            window: id != "screen",
            picture: Some(picture.clone()),
        };
        Ok(vec![
            source("screen", "Built-in display", &whole),
            source("budget", "Budget", &part(NEAR)),
            source("roadmap", "Roadmap", &part(FAR)),
        ])
    }
    fn screen(&self, _: Option<String>) -> Result<Arc<dyn Track>, Trouble> {
        self.opens()
            .map(|()| track(|step| desk((1280, 800), step)) as _)
    }
    fn microphones(&self) -> Vec<Device> {
        named(["Built-in microphone", "Headset"])
    }
    fn microphone(&self, _: Option<String>) -> Result<Ear, Trouble> {
        match self.moods.microphone.lock().unwrap().clone() {
            Some(trouble) => Err(trouble),
            None => tone(440.),
        }
    }
    fn hears_computer(&self) -> bool {
        true
    }
    fn computer(&self) -> Result<Ear, Trouble> {
        tone(660.)
    }
    fn speaker(&self) -> Result<Speaker, Trouble> {
        // It takes what it is given as fast as a real one, and nobody hears it.
        Speaker::new(|line| {
            let (holds, ended) = channel::<()>();
            std::thread::spawn(move || {
                let (began, mut taken) = (Instant::now(), 0);
                while ended.recv_timeout(Duration::from_millis(5)) == Err(RecvTimeoutError::Timeout)
                {
                    let due = (began.elapsed().as_secs_f64() * f64::from(RATE)) as u64;
                    let mut waits = line.waits.lock().unwrap();
                    let count = ((due - taken) as usize).min(waits.len());
                    waits.drain(..count);
                    taken = due;
                    let given = std::sync::atomic::Ordering::Relaxed;
                    line.given.fetch_add(count as u64, given);
                }
            });
            Ok((holds, RATE))
        })
    }
    fn stills(&self, _: bool) -> Result<Stills, Trouble> {
        if let Some(trouble) = self.moods.stills.lock().unwrap().clone() {
            return Err(trouble);
        }
        let size = (2880, 1620);
        let standing = |name: &str, [left, top, width, height]: [i32; 4]| Standing {
            name: name.into(),
            left,
            top,
            width,
            height,
        };
        Ok(Stills::Displays(vec![Still {
            display: 1,
            picture: desk(size, 0),
            windows: vec![
                standing("Budget", NEAR.map(|side| side * 2)),
                standing("Roadmap", FAR.map(|side| side * 2)),
            ],
        }]))
    }
    fn leaves_us_out(&self) -> bool {
        true
    }
    fn place(&self, _: Over, _: &Window) {}
    fn settings(&self, _: Permission) -> Option<&'static str> {
        Some("settings://pretended")
    }
}
impl Computer {
    fn opens(&self) -> Result<(), Trouble> {
        self.moods
            .devices
            .lock()
            .unwrap()
            .clone()
            .map_or(Ok(()), Err)
    }
}
fn named(names: [&str; 2]) -> Vec<Device> {
    let device = |name: &str| Device {
        id: name.to_lowercase(),
        name: name.into(),
    };
    names.map(device).into()
}
/// A track of what is drawn.
fn track(paint: fn(u64) -> Picture) -> Arc<Moving> {
    Moving::new(Some(Arc::new(move |step| {
        let picture = paint(step);
        Frame {
            width: picture.width,
            height: picture.height,
            points: picture.points,
        }
    })))
}

/// Somebody who hums this note.
fn tone(hertz: f32) -> Result<Ear, Trouble> {
    Ear::new(move |say: Say| {
        let (holds, ended) = channel::<()>();
        std::thread::spawn(move || {
            let (began, mut said) = (Instant::now(), 0_u64);
            while ended.recv_timeout(Duration::from_millis(10)) == Err(RecvTimeoutError::Timeout) {
                let due = (began.elapsed().as_secs_f64() * f64::from(RATE)) as u64;
                let value = |at| (at as f32 * hertz / RATE as f32 % 1. * TAU).sin() * 6000.;
                say.say((said..due).map(|at| value(at) as i16).collect());
                said = due;
            }
        });
        Ok(holds)
    })
}

/// A page to draw on, in a size of its own that is stretched to the picture's.
struct Sheet {
    points: Vec<u8>,
    size: (u32, u32),
    share: f32,
}
impl Sheet {
    fn new(size: (u32, u32), wide: f32, colour: u32) -> Self {
        let [_, red, green, blue] = colour.to_be_bytes();
        Self {
            points: [blue, green, red, 255].repeat((size.0 * size.1) as usize),
            size,
            share: size.0 as f32 / wide,
        }
    }
    /// Fills whatever `within` says, among the points around a box.
    fn fill(
        &mut self,
        [left, top, wide, high]: [f32; 4],
        colour: u32,
        within: impl Fn(f32, f32) -> bool,
    ) {
        let [_, red, green, blue] = colour.to_be_bytes();
        let side = |at: f32, most: u32| ((at * self.share).round().max(0.) as u32).min(most);
        for y in side(top, self.size.1)..side(top + high, self.size.1) {
            for x in side(left, self.size.0)..side(left + wide, self.size.0) {
                let (across, down) = ((x as f32 + 0.5) / self.share, (y as f32 + 0.5) / self.share);
                if within(across, down) {
                    let at = ((y * self.size.0 + x) * 4) as usize;
                    self.points[at..at + 3].copy_from_slice(&[blue, green, red]);
                }
            }
        }
    }
    fn bar(&mut self, place: [f32; 4], colour: u32) {
        self.fill(place, colour, |_, _| true);
    }
    /// A box with round corners.
    fn card(&mut self, place: [f32; 4], round: f32, colour: u32) {
        let [left, top, wide, high] = place;
        self.fill(place, colour, |x, y| {
            let across = (x - left - wide / 2.).abs() - wide / 2. + round;
            let down = (y - top - high / 2.).abs() - high / 2. + round;
            across.max(0.).hypot(down.max(0.)) <= round
        });
    }
    fn circle(&mut self, (x, y): (f32, f32), radius: (f32, f32), colour: u32) {
        let place = [x - radius.0, y - radius.1, radius.0 * 2., radius.1 * 2.];
        self.fill(place, colour, |across, down| {
            ((across - x) / radius.0).hypot((down - y) / radius.1) <= 1.
        });
    }
    fn picture(self) -> Picture {
        Picture::new(self.size.0, self.size.1, self.points)
    }
}

/// Where the two windows stand on a screen that is 1440 wide.
const FAR: [i32; 4] = [120, 90, 760, 560];
const NEAR: [i32; 4] = [620, 250, 660, 500];

/// A screen with two windows, one of which counts on.
pub fn desk(size: (u32, u32), step: u64) -> Picture {
    let mut sheet = Sheet::new(size, 1440., 0x3b6ea8);
    sheet.circle((1300., 40.), (420., 300.), 0x4a80bd);
    sheet.bar([0., 0., 1440., 26.], 0xe9eef5);
    for at in 0..6 {
        sheet.card([18. + at as f32 * 62., 9., 44., 8.], 4., 0x5f6b7a);
    }
    for (place, wall) in [(FAR, 0xffffff), (NEAR, 0xfdfdfd)] {
        let [left, top, wide, high] = place.map(|side| side as f32);
        sheet.card([left - 1., top - 1., wide + 2., high + 2.], 11., 0x2a4f7c);
        sheet.card([left, top, wide, high], 10., wall);
        sheet.card([left, top, wide, 38.], 10., 0xe4e8ee);
        sheet.bar([left, top + 20., wide, 18.], 0xe4e8ee);
        for (at, light) in [0xff5f57, 0xfebc2e, 0x28c840].into_iter().enumerate() {
            sheet.circle((left + 20. + at as f32 * 18., top + 19.), (5.5, 5.5), light);
        }
        sheet.card([left + wide / 2. - 60., top + 14., 120., 10.], 5., 0x8b95a3);
    }
    // A page of writing.
    let [left, top, ..] = FAR.map(|side| side as f32);
    sheet.card([left + 36., top + 66., 240., 18.], 4., 0x202124);
    for row in 0..14 {
        let wide = 420. - ((row * 97) % 170) as f32;
        sheet.card(
            [left + 36., top + 108. + row as f32 * 28., wide, 9.],
            4.,
            0xb8c0cb,
        );
    }
    // A table and its chart.
    let [left, top, ..] = NEAR.map(|side| side as f32);
    sheet.bar([left + 28., top + 66., 604., 26.], 0xd2e3fc);
    for row in 0..5 {
        for column in 0..4 {
            let (x, y) = (
                left + 40. + column as f32 * 150.,
                top + 76. + row as f32 * 28.,
            );
            let wide = 50. + ((row * 37 + column * 53) % 60) as f32;
            sheet.card(
                [x, y, wide, 8.],
                4.,
                if row == 0 { 0x1a56b8 } else { 0x9aa5b4 },
            );
        }
        sheet.bar(
            [left + 28., top + 92. + row as f32 * 28., 604., 1.],
            0xdde2e9,
        );
    }
    for at in 0..9 {
        let high = 60. + ((at * 71) % 130) as f32;
        let colour = if at as u64 == step / 15 % 9 {
            0xf29900
        } else {
            0x1a73e8
        };
        sheet.bar(
            [left + 48. + at as f32 * 64., top + 460. - high, 40., high],
            colour,
        );
    }
    sheet.picture()
}

/// Somebody at a desk who moves a little, with a lamp to their left, as a camera sees it.
pub fn person(step: u64) -> Picture {
    let mut sheet = Sheet::new((1280, 720), 1280., 0xc9d8d2);
    let turn = step as f32 / 30.;
    let sway = (turn * 1.3).sin() * 14.;
    // The wall, a shelf and the lamp.
    sheet.bar([0., 560., 1280., 160.], 0xb4c6be);
    sheet.card([820., 130., 330., 12.], 3., 0x8a6d4f);
    for (at, colour) in [0xc5523f, 0x2f6f8f, 0xe0a93b, 0x4f7a55, 0x7a5b8c]
        .into_iter()
        .enumerate()
    {
        sheet.card(
            [836. + at as f32 * 40., 60. + (at % 3) as f32 * 8., 30., 70.],
            3.,
            colour,
        );
    }
    sheet.circle((190., 210.), (90., 90.), 0xffe9b0);
    sheet.card([184., 290., 12., 300.], 4., 0x6b7280);
    // Shoulders, neck, head, hair, eyes and mouth.
    sheet.circle((640. + sway * 0.5, 760.), (330., 290.), 0x2f4b7c);
    sheet.card([590. + sway * 0.8, 420., 100., 110.], 40., 0xd9a27c);
    sheet.circle((640. + sway, 285.), (138., 150.), 0x3a2c26);
    sheet.circle((640. + sway, 320.), (118., 146.), 0xe8b48f);
    sheet.card([540. + sway, 178., 200., 70.], 34., 0x3a2c26);
    let open = if step % 110 < 5 { 2. } else { 11. };
    for side in [-46., 46.] {
        sheet.circle((640. + sway + side, 316.), (12., open), 0x2b2320);
    }
    let says = 6. + 9. * (turn * 7.).sin().abs();
    sheet.circle((640. + sway, 398.), (32., says), 0x9c4a42);
    sheet.picture()
}
