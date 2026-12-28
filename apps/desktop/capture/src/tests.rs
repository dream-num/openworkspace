//! Whole recordings on the computer that is made up: what it shows and lets one hear goes into a file, and out of
//! it again.

use crate::{film, pretended::pretended};
use futures_executor::block_on;
use ows_ui::capture::{Capture, Made, Permission, Picture, Rolling, Show, Stage, Trouble, Wish};
use std::{
    sync::{Arc, Mutex},
    thread::sleep,
    time::{Duration, Instant},
};

const fn ms(time: u64) -> Duration {
    Duration::from_millis(time)
}
fn wish(show: Show, limit: Duration) -> Wish {
    Wish {
        computer: show != Show::Camera(None),
        show,
        narrated: true,
        microphone: None,
        limit,
    }
}
fn open(capture: &Arc<dyn Capture>, wish: Wish) -> Result<Arc<dyn Stage>, Trouble> {
    block_on(capture.open(wish)).unwrap()
}
/// A system without an encoder, such as a server of Windows without its media, records nothing.
fn made(stage: &Arc<dyn Stage>) -> Option<Made> {
    match block_on(stage.finish()).unwrap() {
        Ok(made) => Some(made),
        Err(Trouble::Unsupported) => None,
        Err(trouble) => panic!("{trouble:?}"),
    }
}
/// Begins, and waits until something is recorded. macOS looks through the program's folder for encoders first, and the
/// folder of a test can hold everything that was ever built.
fn begin(stage: &Arc<dyn Stage>) {
    stage.begin().unwrap();
    let begun = Instant::now();
    while stage.far().is_zero() && stage.state() == Rolling::On {
        assert!(begun.elapsed() < ms(600_000), "nothing is recorded");
        sleep(ms(5));
    }
}

#[test]
fn a_recording_of_the_screen_rests_and_goes_on_and_is_played() {
    let (capture, _) = pretended();
    let stage = open(&capture, wish(Show::Screen(None), ms(60_000))).unwrap();
    assert!(stage.narrated());
    // It is seen before it is recorded.
    let seen = Arc::<Mutex<Vec<(u32, u32)>>>::default();
    let kept = seen.clone();
    let watched = stage.watch(
        320,
        Box::new(move |it: Picture| kept.lock().unwrap().push((it.width, it.height))),
    );
    sleep(ms(400));
    drop(watched);
    let count = seen.lock().unwrap().len();
    assert!(count > 2, "{count}");
    assert_eq!(stage.far(), Duration::ZERO);

    begin(&stage);
    sleep(ms(1200));
    stage.pause(true);
    let far = stage.far();
    sleep(ms(700));
    assert_eq!(stage.far(), far);
    stage.pause(false);
    sleep(ms(900));
    assert_eq!(stage.state(), Rolling::On);
    let Some(made) = made(&stage) else { return };
    assert!(
        (1.9..2.6).contains(&made.length.as_secs_f32()),
        "{:?}",
        made.length
    );
    assert_eq!(made.size, (1280, 800));

    let mut film = film::read(made.file.path()).unwrap();
    let about = film.about();
    assert_eq!((about.size, about.sound), (made.size, true));
    assert!(
        about.length.abs_diff(made.length) < ms(100),
        "{about:?} {:?}",
        made.length
    );
    let (mut last, mut heard) = (Duration::ZERO, 0);
    let mut pictures = 0;
    while let Some((at, _)) = film.picture().unwrap() {
        assert!(at >= last && at - last < ms(700), "from {last:?} to {at:?}");
        (last, pictures) = (at, pictures + 1);
    }
    assert!(pictures > 8, "{pictures}");
    while let Some((_, values)) = film.sound().unwrap() {
        heard += values
            .iter()
            .filter(|both| both[0].unsigned_abs() > 3000)
            .count();
    }
    // The person and the computer hum all the time.
    let whole = made.length.as_secs_f32() * film::RATE as f32;
    assert!(heard as f32 > whole * 0.4, "{heard} of {whole}");

    let shown = Arc::<Mutex<usize>>::default();
    let kept = shown.clone();
    let sink = Box::new(move |_| *kept.lock().unwrap() += 1);
    let film = block_on(capture.film(made.file.path().to_owned(), sink))
        .unwrap()
        .unwrap();
    let until = |what: &str, done: &dyn Fn() -> bool| {
        let begun = Instant::now();
        while !done() {
            assert!(begun.elapsed() < ms(8000), "{what} did not come");
            sleep(ms(10));
        }
    };
    // Its first picture is there before anybody plays it.
    until("the first picture", &|| *shown.lock().unwrap() > 0);
    assert_eq!((film.plays(), film.at()), (false, Duration::ZERO));
    let begun = Instant::now();
    film.play();
    until("the end", &|| begun.elapsed() > ms(500) && !film.plays());
    let took = begun.elapsed();
    assert!(
        took.abs_diff(film.length()) < ms(900),
        "{took:?} for {:?}",
        film.length()
    );
    assert!(*shown.lock().unwrap() > 6);
    film.seek(ms(1000));
    until("the place", &|| film.at().abs_diff(ms(1000)) < ms(80));
}

#[test]
fn a_recording_ends_at_its_limit() {
    let (capture, _) = pretended();
    let stage = open(&capture, wish(Show::Camera(None), ms(1000))).unwrap();
    begin(&stage);
    let begun = Instant::now();
    while stage.state() == Rolling::On && begun.elapsed() < ms(6000) {
        sleep(ms(20));
    }
    if stage.state() != Rolling::Limit {
        assert!(made(&stage).is_none(), "{:?}", stage.state());
        return;
    }
    let Some(made) = made(&stage) else { return };
    assert!(made.length.abs_diff(ms(1000)) < ms(80), "{:?}", made.length);
    assert_eq!(made.size, (1280, 720));
}

#[test]
fn a_screen_is_recorded_without_the_microphone_and_a_person_is_not() {
    let (capture, moods) = pretended();
    let denied = Trouble::Denied(Permission::Microphone);
    *moods.microphone.lock().unwrap() = Some(denied.clone());
    let screen = open(&capture, wish(Show::Screen(None), ms(1000))).unwrap();
    assert!(!screen.narrated());
    let person = open(&capture, wish(Show::Camera(None), ms(1000)));
    assert_eq!(person.err(), Some(denied));
}

#[test]
fn what_was_not_finished_is_thrown_away() {
    let (capture, _) = pretended();
    let stage = open(&capture, wish(Show::Screen(None), ms(9000))).unwrap();
    stage.begin().unwrap();
    sleep(ms(300));
    let begun = Instant::now();
    drop(stage);
    assert!(begun.elapsed() < ms(2000));
}

#[test]
fn a_recording_has_a_picture_near_its_beginning() {
    let (capture, _) = pretended();
    let stage = open(&capture, wish(Show::Camera(None), ms(60_000))).unwrap();
    begin(&stage);
    sleep(ms(900));
    let Some(made) = made(&stage) else { return };
    let poster = capture.poster(made.file.path()).unwrap();
    assert_eq!((poster.width, poster.height), made.size);
    assert_eq!(capture.poster(std::path::Path::new("/nowhere.mp4")), None);
}

/// A Mac makes them with a program of its own, so none has to be kept here.
#[cfg(target_os = "macos")]
#[test]
fn a_mac_reads_the_pictures_this_client_does_not() {
    let (capture, _) = pretended();
    let folder = ows_ui::capture::Scrap::new("png").unwrap();
    let blue = Picture::new(96, 48, [200, 60, 20, 255].repeat(96 * 48));
    std::fs::write(folder.path(), blue.png().unwrap()).unwrap();
    for format in ["avif", "heic"] {
        let made = folder.path().with_extension(format);
        let mut sips = std::process::Command::new("/usr/bin/sips");
        sips.args(["-s", "format", format]).arg(folder.path());
        let done = sips.arg("--out").arg(&made).output().unwrap();
        assert!(done.status.success(), "{done:?}");
        let bytes = std::fs::read(&made).unwrap();
        assert_eq!(ows_ui::picture::format("", &bytes), None);
        let read = capture.decode(&bytes).expect(format);
        assert_eq!((read.width, read.height), (96, 48));
        let point = &read.points[(24 * 96 + 48) * 4..][..4];
        let near = point.iter().zip([200, 60, 20, 255]);
        assert!(
            near.clone().all(|(is, was)| is.abs_diff(was) < 12),
            "{point:?}"
        );
        // It is drawn as one this client reads.
        let system = Some(capture.as_ref());
        assert!(ows_ui::picture::drawn("image/heic", bytes, system).is_some());
    }
    assert_eq!(capture.decode(b"no picture"), None);
}
