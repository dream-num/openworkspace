//! The whole way of a picture: put in as a camera does, and looked at where the call would take it.

use ows_backdrop::{Behind, Effects, Picture, Stage, State};
use std::{
    sync::{Arc, Mutex, mpsc::channel},
    time::{Duration, Instant},
};

const SIZE: (usize, usize) = (1280, 720);
/// How bright the dark ground is that is seen until it is known where the person is.
const GROUND: u8 = 44;

/// A drawn person in a room, as `masks.rs` shows it to the network, as large as a camera gives it.
fn room() -> Vec<u8> {
    let path = format!("{}/tests/masks/middle.png", env!("CARGO_MANIFEST_DIR"));
    let drawn = image::open(path).unwrap();
    let kind = image::imageops::FilterType::Triangle;
    drawn
        .resize_exact(SIZE.0 as u32, SIZE.1 as u32, kind)
        .into_rgb8()
        .into_raw()
}

struct Camera {
    effects: Effects,
    stage: Stage,
    points: Picture,
    seen: Arc<Mutex<Vec<Picture>>>,
}
impl Camera {
    fn new() -> Self {
        let (effects, seen) = (Effects::default(), Arc::<Mutex<Vec<Picture>>>::default());
        let to = seen.clone();
        let stage = Stage::new(
            effects.clone(),
            Arc::new(move |size, draw| {
                let mut made = Picture::default();
                made.resize(size);
                draw(made.canvas());
                to.lock().unwrap().push(made);
            }),
        );
        Self {
            effects,
            stage,
            points: Picture::of(SIZE.0, SIZE.1, &room()).unwrap(),
            seen,
        }
    }
    /// One picture, as a camera gives them thirty times a second.
    fn give(&mut self) -> bool {
        let on = self.stage.on();
        if on {
            let from = self.points.canvas();
            self.stage.put(SIZE, |to| {
                for (to, from) in to.into_iter().zip(from) {
                    to.points.copy_from_slice(from.points);
                }
            });
        }
        std::thread::sleep(Duration::from_millis(33));
        on
    }
    /// Gives pictures until the person is seen before what they chose.
    fn begin(&mut self) {
        let began = Instant::now();
        while !self.effects.state().works() {
            let state = self.effects.state();
            assert!(
                began.elapsed() < Duration::from_secs(10),
                "it is {state:?} still"
            );
            self.give();
        }
    }
}

/// How bright a corner of the picture is, where nobody stands, and the shirt, where somebody does.
fn seen(picture: &mut Picture) -> (u8, u8) {
    let (width, height) = picture.size();
    let light = &picture.canvas()[0];
    let at = |x: usize, y: usize| light.points[y * light.stride + x];
    (at(width / 40, height / 20), at(width / 2, height * 9 / 10))
}

#[test]
fn the_room_is_never_handed_on() {
    let mut camera = Camera::new();
    assert!(
        !camera.give(),
        "nothing is chosen: the picture goes its own way"
    );
    let (told, heard) = channel();
    let _listening = camera.effects.listen(move |state| {
        let _ = told.send(state);
    });
    // The shirt as it is, and a corner of the room, which is light.
    let (corner, shirt) = seen(&mut camera.points);
    assert!(corner > 120, "the room is light: {corner}");
    let black = Picture::of(64, 36, &[0; 64 * 36 * 3]).unwrap();
    camera.effects.choose(Some(Behind::Still(Arc::new(black))));
    camera.begin();
    for _ in 0..30 {
        camera.give();
    }
    // A computer with few cores begins with fewer pictures, and any may go on with fewer.
    let told: Vec<_> = heard.try_iter().collect();
    assert_eq!(told[0], State::Preparing);
    assert!(
        told.len() > 1 && told[1..].iter().all(|state| state.works()),
        "{told:?}"
    );
    let mut all = std::mem::take(&mut *camera.seen.lock().unwrap());
    assert!(all.len() > 10, "it goes on: {}", all.len());
    for picture in &mut all {
        let light = seen(picture);
        assert!(light.0 <= GROUND, "the room was seen: {}", light.0);
        assert!(
            light.1.abs_diff(shirt) < 4 || light.1 == GROUND,
            "{} and not {shirt}",
            light.1
        );
    }
    assert!(
        seen(all.last_mut().unwrap()).1.abs_diff(shirt) < 4,
        "the person is there"
    );

    // Another choice comes without a gap, and off lets the pictures go their own way again.
    let white = Picture::of(64, 36, &[255; 64 * 36 * 3]).unwrap();
    camera.effects.choose(Some(Behind::Still(Arc::new(white))));
    for _ in 0..10 {
        camera.give();
    }
    assert!(seen(camera.seen.lock().unwrap().last_mut().unwrap()).0 > 220);
    assert!(
        heard.try_iter().all(|state| state.works()),
        "it did not begin anew"
    );
    camera.effects.choose(None);
    assert_eq!(heard.try_iter().last(), Some(State::Off));
    assert!(!camera.give());
}

#[test]
fn a_camera_that_opens_takes_over_from_the_one_that_closes() {
    let mut before = Camera::new();
    before.effects.choose(Some(Behind::Soft));
    before.begin();
    let effects = before.effects.clone();
    let mut after = Camera::new();
    let seen = after.seen.clone();
    after.effects = effects.clone();
    after.stage = Stage::new(
        effects.clone(),
        Arc::new(move |size, draw| {
            let mut made = Picture::default();
            made.resize(size);
            draw(made.canvas());
            seen.lock().unwrap().push(made);
        }),
    );
    after.give();
    drop(before);
    std::thread::sleep(Duration::from_millis(600));
    after.begin();
    // Its end is told as well: no camera is open any more.
    drop(after);
    let began = Instant::now();
    while effects.state() != State::Off {
        assert!(began.elapsed() < Duration::from_secs(5));
        std::thread::sleep(Duration::from_millis(20));
    }
}
