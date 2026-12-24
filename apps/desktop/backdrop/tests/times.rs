//! How long each step takes on this computer, in a build as it is released:
//! `cargo test --release -p ows-backdrop --test times -- --ignored --nocapture`.

use ows_backdrop::{Behind, Effects, Picture, Stage, State};
use std::{
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

#[test]
#[ignore = "measures"]
fn how_long_a_picture_takes() {
    let size = (1280, 720);
    let still = Arc::new(Picture::of(1920, 1080, &vec![120; 1920 * 1080 * 3]).unwrap());
    let sky = [[0xb1, 0xf0, 0xef], [0x69, 0x9c, 0xc8], [0x20, 0x3d, 0x7a]];
    for (name, behind) in [
        ("slightly blurred", Behind::Soft),
        ("blurred", Behind::Blur),
        ("colours", Behind::Colours(sky)),
        ("a picture", Behind::Still(still)),
    ] {
        let effects = Effects::default();
        effects.choose(Some(behind));
        let times = Arc::<Mutex<Vec<(Instant, Duration)>>>::default();
        let (to, mut made) = (times.clone(), Mutex::new(Picture::default()));
        made.get_mut().unwrap().resize(size);
        let outlet = move |_, draw: &mut dyn FnMut(ows_backdrop::Canvas)| {
            let begun = Instant::now();
            draw(made.lock().unwrap().canvas());
            to.lock().unwrap().push((Instant::now(), begun.elapsed()));
        };
        let stage = Stage::new(effects.clone(), Arc::new(outlet));
        let (mut put, mut ways) = (vec![], vec![]);
        for _ in 0..90 {
            let begun = Instant::now();
            stage.put(size, |canvas| {
                for plane in canvas {
                    plane.points.fill(90);
                }
            });
            put.push(begun.elapsed());
            std::thread::sleep(Duration::from_millis(33).saturating_sub(begun.elapsed()));
            if let Some((shown, _)) = times.lock().unwrap().last() {
                ways.push(shown.duration_since(begun));
            }
        }
        assert_eq!(effects.state(), State::Ready);
        let middle = |mut all: Vec<Duration>| {
            all.sort();
            let ms = |at: usize| all[at].as_secs_f64() * 1000.;
            (ms(all.len() / 2), ms(all.len() * 95 / 100))
        };
        let draw: Vec<_> = times
            .lock()
            .unwrap()
            .iter()
            .map(|(_, took)| *took)
            .collect();
        let (pictures, draw) = (draw.len(), middle(draw));
        let (put, ways) = (middle(put), middle(ways));
        println!(
            "{name}: {pictures} of 90 pictures; the camera waits {:.2} ms; drawing {:.2} ms (95 % below {:.2}); \
             from the camera to the call {:.2} ms (95 % below {:.2})",
            put.0, draw.0, draw.1, ways.0, ways.1
        );
    }
}
