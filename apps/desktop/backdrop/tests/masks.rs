//! What the network answers here, beside what MediaPipe answers for the same pictures.
//!
//! The pictures are drawn people before backgrounds of the page, 256 by 144 points. The masks are those of
//! `@mediapipe/tasks-vision` 0.10 in Chrome, with the options of `background-worker.ts`: it gave the same for a still
//! and for the thirtieth picture of a film, so nothing is smoothed between two of them.

use ows_backdrop::model::Network;
use std::time::Instant;

/// A picture as the network takes it, and as `tests/masks` keeps it: drawn, before a photo of the page's backgrounds.
fn kept(name: &str) -> Vec<u8> {
    let path = format!("{}/tests/masks/{name}.png", env!("CARGO_MANIFEST_DIR"));
    image::open(path).unwrap().into_bytes()
}

const MODEL: &[u8] = include_bytes!("../../../../modules/meet/client/call/selfie-landscape.tflite");

#[test]
fn a_mask_is_the_one_mediapipe_makes() {
    let network = Network::read(MODEL).unwrap();
    let mut room = network.room();
    let size = network.takes();
    assert_eq!((size.rows, size.columns, size.depth), (144, 256, 3));
    let size = network.gives();
    assert_eq!((size.rows, size.columns, size.depth), (144, 256, 1));
    for name in ["middle", "aside", "empty"] {
        let (picture, kept) = (kept(name), kept(&format!("{name}-mask")));
        let mask = network.run(&mut room, |takes| {
            for (value, part) in takes.iter_mut().zip(&picture) {
                *value = f32::from(*part) / 255.;
            }
        });
        assert_eq!(mask.len(), kept.len());
        let apart = |(value, kept): (&f32, &u8)| (value - f32::from(*kept) / 255.).abs();
        let most = mask.iter().zip(&kept).map(apart).fold(0., f32::max);
        // The kept ones are whole steps of 255, so half a step lies between them and what was computed.
        assert!(most < 0.51 / 255., "{name}: {most}");
        if name == "empty" {
            assert!(
                mask.iter().all(|value| *value < 0.5),
                "nobody is in an empty room"
            );
        } else {
            let seen = mask.iter().filter(|value| **value > 0.9).count();
            assert!(seen > mask.len() / 6, "somebody is seen: {seen}");
        }
    }
}

#[test]
#[ignore = "measures"]
fn how_long_a_mask_takes() {
    let network = Network::read(MODEL).unwrap();
    let mut room = network.room();
    let mut times: Vec<_> = (0..200)
        .map(|at| {
            let begun = Instant::now();
            network.run(&mut room, |takes| takes.fill(at as f32 / 200.));
            begun.elapsed().as_secs_f64() * 1000.
        })
        .collect();
    times.sort_by(f64::total_cmp);
    println!("a mask: {:.2} ms, at most {:.2}", times[100], times[199]);
}
