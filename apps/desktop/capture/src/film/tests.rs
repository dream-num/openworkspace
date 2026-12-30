//! Films that are written and read back.

use super::*;
use std::f32::consts::TAU;

/// A blue wall with a white bar that moves from the left to the right in two seconds.
pub fn wall((width, height): (u32, u32), at: Duration) -> Picture {
    let bar = (at.as_secs_f32() / 2. * width as f32) as u32;
    let row = (0..width).flat_map(|x| {
        let white = x.abs_diff(bar) < width / 20;
        if white { [255; 4] } else { [200, 80, 40, 255] }
    });
    let row: Vec<u8> = row.collect();
    Picture::new(width, height, row.repeat(height as usize))
}
/// Where the bar of such a picture is, in parts of its width.
fn bar(picture: &Picture) -> f32 {
    let middle = (picture.height / 2 * picture.width * 4) as usize;
    let row = &picture.points[middle..][..picture.width as usize * 4];
    let white = |(_, point): &(usize, &[u8; 4])| point[2] > 150;
    let white: Vec<_> = row
        .as_chunks::<4>()
        .0
        .iter()
        .enumerate()
        .filter(white)
        .map(|(x, _)| x)
        .collect();
    assert!(!white.is_empty(), "no bar is seen");
    white.iter().sum::<usize>() as f32 / white.len() as f32 / picture.width as f32
}
/// A tone of 440 Hz.
pub fn tone(from: usize, count: usize) -> Vec<i16> {
    let value = |at: usize| ((at as f32 * 440. / RATE as f32 * TAU).sin() * 8000.) as i16;
    (from..from + count).map(value).collect()
}

const SIZE: (u32, u32) = (640, 360);

/// Two seconds with fifteen pictures each.
fn film(mut writer: Box<dyn Write>, sound: bool) {
    for step in 0..30_u32 {
        let at = Duration::from_secs(1) * step / 15;
        writer.picture(&wall(SIZE, at), at).unwrap();
        if sound {
            let count = RATE as usize / 15;
            writer.sound(&tone(step as usize * count, count)).unwrap();
        }
    }
    writer.finish(Duration::from_secs(2)).unwrap();
}

/// Everything that is wrong is told at once: some systems are tried far away, and seldom.
#[derive(Default)]
struct Faults(Vec<String>);
impl Faults {
    fn unless(&mut self, right: bool, what: impl FnOnce() -> String) {
        if !right {
            self.0.push(what());
        }
    }
}

fn check(mut film: Box<dyn Read>, sound: bool) {
    let mut faults = Faults::default();
    let about = film.about();
    let long = about.length.abs_diff(Duration::from_secs(2)) < Duration::from_millis(60);
    faults.unless((about.size, about.sound) == (SIZE, sound) && long, || {
        format!("{about:?}")
    });
    let mut seen = vec![];
    while let Some((at, picture)) = film.picture().unwrap() {
        assert_eq!((picture.width, picture.height), SIZE);
        seen.push((at, bar(&picture)));
    }
    // At the edges a half of the bar is seen. One picture too late is 0.033.
    let right = |(at, bar): &(Duration, f32)| (bar - at.as_secs_f32() / 2.).abs() < 0.03;
    faults.unless(seen.iter().all(right), || {
        format!("the bar is elsewhere: {seen:?}")
    });
    faults.unless(
        seen.len() == 30 && seen.is_sorted_by_key(|(at, _)| *at),
        || format!("{} pictures: {seen:?}", seen.len()),
    );

    let mut heard: Vec<i16> = vec![];
    while let Some((at, values)) = film.sound().unwrap() {
        let here = heard.len() as f32 / RATE as f32;
        faults.unless((at.as_secs_f32() - here).abs() < 0.03, || {
            format!("sound of {at:?} at {here}")
        });
        heard.extend(values.iter().map(|both| both[0]));
    }
    if sound {
        // The tone is where it was, whatever the encoder put before it.
        let long = heard.len() as f32 / RATE as f32;
        faults.unless((1.95..2.1).contains(&long), || format!("{long} s of sound"));
        let part = |range| heard.get(range).unwrap_or_default();
        let height = crosses(part(4800..52_800));
        faults.unless(height.abs_diff(440) <= 2, || format!("a tone of {height}"));
        let loud = part(9600..14_400).iter().any(|value| value.abs() > 6000);
        faults.unless(loud, || "the tone is not loud".to_owned());
    } else {
        faults.unless(heard.is_empty(), || "there is sound".to_owned());
    }

    // Somewhere in the middle, and back.
    for to in [1400, 300] {
        let to = Duration::from_millis(to);
        film.seek(to).unwrap();
        let (at, picture) = film.picture().unwrap().unwrap();
        let bar = bar(&picture);
        faults.unless(
            at <= to && to - at < Duration::from_millis(68) && right(&(at, bar)),
            || format!("at {to:?} a picture of {at:?} with the bar at {bar}"),
        );
        if sound {
            let (at, values) = film.sound().unwrap().unwrap();
            let loud = values.iter().map(|both| both[0].abs()).max();
            faults.unless(
                at.abs_diff(to) < Duration::from_millis(50) && loud > Some(4000),
                || format!("at {to:?} sound of {at:?}, {loud:?} loud"),
            );
        }
    }
    assert!(faults.0.is_empty(), "{:#?}", faults.0);
}
/// How often a second the values go from below nothing to above.
fn crosses(values: &[i16]) -> u32 {
    values
        .windows(2)
        .filter(|two| two[0] < 0 && two[1] >= 0)
        .count() as u32
}

fn there_and_back(
    write: impl Fn(&Path, Plan) -> Box<dyn Write>,
    read: impl Fn(&Path) -> Box<dyn Read>,
    name: &str,
) {
    for sound in [true, false] {
        let file = ows_ui::capture::Scrap::new("mp4").unwrap();
        let plan = Plan {
            size: SIZE,
            bits: CAMERA,
            screen: false,
            sound,
        };
        film(write(file.path(), plan), sound);
        check(read(file.path()), sound);
        // For whoever wants to see it in a browser.
        if let Some(folder) = std::env::var_os("OWS_FILMS").filter(|_| sound) {
            std::fs::copy(file.path(), Path::new(&folder).join(name)).unwrap();
        }
    }
}

#[cfg(any(not(target_os = "linux"), feature = "webrtc"))]
#[test]
fn a_film_of_the_system_comes_back() {
    // A server of Windows can be without its media.
    let file = ows_ui::capture::Scrap::new("mp4").unwrap();
    let plan = Plan {
        size: SIZE,
        bits: CAMERA,
        screen: false,
        sound: true,
    };
    if matches!(write(file.path(), plan), Err(Trouble::Unsupported)) {
        return;
    }
    there_and_back(
        |path, plan| write(path, plan).unwrap(),
        |path| read(path).unwrap(),
        "system.mp4",
    );
}

#[cfg(all(feature = "webrtc", not(target_os = "linux")))]
#[test]
fn a_film_without_the_system_comes_back() {
    there_and_back(
        |path, plan| Box::new(free::Writer::new(path, plan).unwrap()),
        |path| Box::new(free::Reader::new(path).unwrap()),
        "free.mp4",
    );
}

#[test]
fn what_is_no_film_is_told() {
    let file = ows_ui::capture::Scrap::new("mp4").unwrap();
    std::fs::write(file.path(), b"no film at all, only words").unwrap();
    assert!(read(file.path()).is_err());
    assert!(read(Path::new("/nowhere/at-all.mp4")).is_err());
}

/// Two seconds of a tone, read by the system and by what stands in for it.
#[test]
fn a_sound_alone_is_read_and_gone_through() {
    let file = ows_ui::capture::Scrap::new("wav").unwrap();
    let tone = |at: usize| ((at as f32 * 440. / 16_000. * TAU).sin() * 8000.) as i16;
    let clip = ows_ui::voice::Clip::of((0..32_000).map(tone).collect());
    std::fs::write(file.path(), clip.wav.as_slice()).unwrap();
    let own = heard::read(file.path()).unwrap();
    for mut sound in [read(file.path()).unwrap(), Box::new(own)] {
        let about = sound.about();
        assert_eq!((about.size, about.sound), ((0, 0), true));
        let long = about.length.abs_diff(Duration::from_secs(2));
        assert!(long < Duration::from_millis(60), "{about:?}");
        assert!(sound.picture().unwrap().is_none());
        let mut all = vec![];
        while let Some((_, values)) = sound.sound().unwrap() {
            all.extend(values.iter().map(|both| both[0]));
        }
        assert!(all.len().abs_diff(2 * RATE as usize) < 200, "{}", all.len());
        let height = crosses(&all[4800..52_800]);
        assert!(height.abs_diff(440) <= 2, "a tone of {height}");
        sound.seek(Duration::from_secs(1)).unwrap();
        let (at, _) = sound.sound().unwrap().unwrap();
        let far = at.abs_diff(Duration::from_secs(1));
        assert!(far < Duration::from_millis(50), "{at:?}");
    }
}
