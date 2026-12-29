//! A folder that has files in it already meets a shared drive that has some too, and then what happens on ordinary days:
//! how fast each side has what the other one changed, a train without a connection, a large file that changes a little,
//! two versions of one file, and what the person leaves out. The numbers are printed.

use super::ground::*;
use ows_sync::{
    first::Much,
    report::{Keep, State},
};
use std::{fs, sync::atomic::Ordering};

const LARGE: usize = 40 * 1024 * 1024;

#[test]
#[ignore = "needs a workspace and two people"]
fn a_folder_with_files_meets_a_drive_with_files() {
    let address = env("OWS_TOUR").trim_end_matches('/').to_owned();
    let ada = Person::new(&address, Some(&env("OWS_TOUR_COOKIE")));
    let grace = Person::new(&address, Some(&env("OWS_TOUR_COOKIE_2")));
    let (ground, name) = Ground::make(&address, &ada, &grace);
    for number in 0..20 {
        let text = format!("the same {number}");
        grace.send(
            &ground.named(&format!("Same {number}.txt")),
            text.as_bytes(),
        );
    }
    let both = grace.send(&ground.named("Both.txt"), b"as it is in Drive");
    grace.send(&ground.named("There.txt"), b"only in Drive");

    // The folder that is there already.
    let (one, two) = (
        Computer::new("days-one", &ada, &name),
        Computer::new("days-two", &grace, &name),
    );
    fs::create_dir_all(one.at("Own")).unwrap();
    for number in 0..20 {
        one.write(&format!("Same {number}.txt"), &format!("the same {number}"));
    }
    one.write("Both.txt", "as it is on Ada's computer");
    one.write("Own/Here.txt", "only here");
    let root = one.place.join("Open Workspace");
    let places = [ground.id.clone()];
    let first = one.setting().first(&root, &places, &[]).unwrap();
    println!("{first:?}");
    let files = |much: Much| much.files;
    let said = [
        first.alike,
        first.differ,
        first.up,
        first.down,
        first.outside,
    ];
    assert_eq!(said.map(files), [20, 1, 1, 1, 0]);
    let start = std::time::Instant::now();
    let adas = one.merge(&ground.id, true);
    wait("a first sync with files on both sides", || {
        one.read("There.txt").is_some()
            && ground.find("Here.txt").is_some()
            && adas.state() == State::Even
    });
    println!(
        "{:>6} ms  all of the first sync",
        start.elapsed().as_millis()
    );
    // What was the same went nowhere: the one of Drive, the two that differ and the one from here.
    let passed = adas.sync.shown().passed;
    let up = passed.iter().filter(|file| file.up).count();
    assert_eq!((up, passed.len() - up), (2, 2), "{passed:?}");
    assert_eq!(one.read("Both.txt").as_deref(), Some("as it is in Drive"));

    // Two versions: Ada wants hers.
    let conflicts = adas.sync.shown().status.conflicts;
    assert_eq!(conflicts.len(), 1);
    let problem = adas.sync.resolve(&conflicts[0].copy, Keep::Mine).recv();
    assert_eq!(problem, Ok(None));
    wait("her version in Drive, and no copy", || {
        ada.bytes(&both) == b"as it is on Ada's computer"
            && !ground
                .list()
                .iter()
                .any(|one| one.name.starts_with("Both (") && !one.trashed)
    });

    let graces = two.begin(&ground.id);
    wait("the second computer", || {
        two.read("Own/Here.txt").is_some()
            && graces.state() == State::Even
            && adas.state() == State::Even
    });

    // How long it takes until the others have it, a few times over.
    let mut times: [Vec<u128>; 4] = Default::default();
    for number in 0..6 {
        let text = format!("round {number}");
        one.write("Rounds.txt", &text);
        let id = if number == 0 {
            times[0].push(time(|| ground.find("Rounds.txt").is_some()));
            ground.find("Rounds.txt").unwrap().id
        } else {
            let id = ground.find("Rounds.txt").unwrap().id;
            times[0].push(time(|| ada.bytes(&id) == text.as_bytes()));
            id
        };
        let more = time(|| two.read("Rounds.txt").as_deref() == Some(&text));
        times[1].push(times[0][number] + more);
        let answer = format!("{text}, seen");
        grace.send(&ows_sync::remote::To::File(id), answer.as_bytes());
        times[2].push(time(|| one.read("Rounds.txt").as_deref() == Some(&answer)));
        let (from, to) = (
            one.at(&format!("Name {number}.txt")),
            one.at(&format!("Name {}.txt", number + 1)),
        );
        if number == 0 {
            fs::write(&from, "a name").unwrap();
            wait("the file that gets other names", || {
                two.at("Name 0.txt").exists()
            });
        }
        fs::rename(from, &to).unwrap();
        times[3].push(time(|| {
            two.at(&format!("Name {}.txt", number + 1)).exists()
        }));
        wait("rest", || {
            adas.state() == State::Even && graces.state() == State::Even
        });
    }
    let said = [
        "computer to Drive",
        "computer to computer",
        "Drive to computer",
        "a new name to the other computer",
    ];
    for (what, times) in said.iter().zip(&times) {
        let middle = {
            let mut times = times.clone();
            times.sort_unstable();
            times[times.len() / 2]
        };
        println!("{middle:>6} ms  {what}, of {times:?}");
    }

    // A large file, and then a few bytes in its middle.
    let mut large: Vec<u8> = (0..LARGE).map(|at| (at / 7 % 251) as u8).collect();
    fs::write(one.at("Large.bin"), &large).unwrap();
    let whole =
        time(|| fs::metadata(two.at("Large.bin")).is_ok_and(|file| file.len() == LARGE as u64));
    wait("rest", || {
        adas.state() == State::Even && graces.state() == State::Even
    });
    large[LARGE / 2] ^= 255;
    let before = adas.sync.shown().passed.len();
    let same = one.line.count("same");
    let first = two.line.came();
    fs::write(one.at("Large.bin"), &large).unwrap();
    let id = ground.find("Large.bin").unwrap().id;
    let there = time(|| adas.sync.shown().passed.len() > before);
    println!(
        "{whole:>6} ms  40 MB to the other computer; {there} ms to Drive after a change of one byte, {} of its parts from Drive's own copy",
        one.line.count("same") - same
    );
    assert!(ada.bytes(&id) == large);
    let back = time(|| fs::read(two.at("Large.bin")).is_ok_and(|now| now == large));
    let came = two.line.came();
    println!(
        "{back:>6} ms  the change on the other computer: {came} bytes came down, {first} before it"
    );
    assert!(first >= LARGE as u64 && came <= 4 * 1024 * 1024);

    // On the train: both sides go on, and nobody loses anything.
    one.line.cut.store(true, Ordering::Relaxed);
    one.write("Own/Train.txt", "written on the train");
    fs::remove_file(one.at("Same 3.txt")).unwrap();
    wait("no connection", || adas.state() == State::Offline);
    grace.send(&ground.named("Meanwhile.txt"), b"written meanwhile");
    one.line.cut.store(false, Ordering::Relaxed);
    adas.sync.try_again();
    let back = time(|| {
        one.read("Meanwhile.txt").is_some()
            && two.read("Own/Train.txt").is_some()
            && !two.at("Same 3.txt").exists()
    });
    println!("{back:>6} ms  everything after the train, on both computers");

    // Out of a folder, and in again. And names that stay out.
    let own = ground.find("Own").unwrap().id;
    graces.sync.leave_out(&own);
    wait("a folder that is left in Drive", || !two.at("Own").exists());
    assert!(ground.find("Here.txt").is_some() && one.at("Own/Here.txt").exists());
    graces.sync.take_in(&own);
    wait("the folder again", || two.read("Own/Here.txt").is_some());
    adas.sync.ignore(vec!["*.log".into()]);
    one.write("build.log", "nobody's business");
    one.write("After.txt", "after it");
    wait("the file after the one that stays", || {
        two.read("After.txt").is_some()
    });
    assert!(ground.find("build.log").is_none());
    wait("rest", || {
        adas.state() == State::Even && graces.state() == State::Even
    });
    assert!(adas.sync.shown().status.conflicts.is_empty());
}
