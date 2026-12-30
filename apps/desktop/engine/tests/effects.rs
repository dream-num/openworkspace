//! What leaves a camera while something stands behind the person: seen where the library shows it, which is also where
//! its encoder takes it.

use futures_util::FutureExt;
use ows_backdrop::Behind;
use ows_calls::engine::{Camera, Engine, Frame};
use ows_engine::pretended;
use std::{
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

/// The wall behind the made-up person, and what is put in its place.
const WALL: [u8; 3] = [138, 180, 248];
const RED: [u8; 3] = [200, 30, 30];

/// The mean colour of a small square, as red, green and blue.
fn colour(frame: &Frame, (x, y): (f32, f32)) -> [i32; 3] {
    let at = |part: f32, of: u32| (part * of as f32) as u32;
    let (x, y) = (at(x, frame.width), at(y, frame.height));
    let mut sum = [0; 3];
    for (across, down) in (0..64).map(|it| (it % 8, it / 8)) {
        let at = ((y + down) * frame.width + x + across) as usize * 4;
        for (sum, part) in sum.iter_mut().zip([2, 1, 0]) {
            *sum += i32::from(frame.points[at + part]);
        }
    }
    sum.map(|sum| sum / 64)
}
/// How far a colour is from another: the encoder's planes keep a colour for four points, so it is never quite the same.
fn far(one: [i32; 3], other: [u8; 3]) -> i32 {
    let apart = one.iter().zip(other).map(|(a, b)| (a - i32::from(b)).abs());
    apart.max().unwrap()
}

#[test]
fn the_wall_never_leaves_the_camera_while_something_stands_before_it() {
    let engine: Arc<dyn Engine> = pretended(WALL, 440.);
    let effects = engine.effects();
    effects.choose(Some(Behind::Colours([RED; 3])));
    let camera = engine.camera(Camera::default()).now_or_never();
    let camera = camera.unwrap().expect("it is made up");
    let seen = Arc::<Mutex<Vec<Frame>>>::default();
    let to = seen.clone();
    let _watch = camera.watch(Box::new(move |frame| to.lock().unwrap().push(frame)));
    let began = Instant::now();
    while !effects.state().works() {
        assert!(began.elapsed() < Duration::from_secs(20), "it never came");
        std::thread::sleep(Duration::from_millis(20));
    }
    std::thread::sleep(Duration::from_secs(2));
    let all = std::mem::take(&mut *seen.lock().unwrap());
    // A busy computer without a graphics card draws few of them, and how many is not what this is about.
    assert!(all.len() > 5, "it goes on: {}", all.len());
    let (corner, face) = ((0.05, 0.1), (0.5, 0.345));
    for frame in &all {
        let behind = colour(frame, corner);
        let dark = behind.iter().all(|part| *part < 60);
        assert!(dark || far(behind, RED) < 25, "{behind:?} was seen");
    }
    let last = all.last().unwrap();
    assert!(far(colour(last, corner), RED) < 25);
    // The forehead, wherever they sway: neither what is behind them nor dark.
    let [red, _, blue] = colour(last, face);
    assert!(red > 170 && blue > 80, "the person is there: {red}, {blue}");

    // Switched off, the camera's own picture goes on.
    effects.choose(None);
    std::thread::sleep(Duration::from_secs(1));
    let all = std::mem::take(&mut *seen.lock().unwrap());
    let behind = colour(all.last().unwrap(), corner);
    assert!(far(behind, WALL) < 60, "{behind:?}");
}
