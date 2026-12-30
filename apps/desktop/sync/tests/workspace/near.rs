//! Files that come from the computer beside this one instead of from Drive.
//!
//! Two real computers of one network are tried with one command on each, both signed in to the same workspace, which
//! nobody else uses. The first gives and the second takes, and what came from where is printed at both. It ends by
//! itself when the second is done:
//!
//! `OWS_TOUR_ALONE=http://… OWS_NEAR=give cargo test -p ows-sync --test workspace -- --ignored --nocapture two_real`
//! `OWS_TOUR_ALONE=http://… OWS_NEAR=take cargo test -p ows-sync --test workspace -- --ignored --nocapture two_real`

use crate::ground::*;
use ows_sync::{
    nearby,
    remote::{MINE, Remote as _},
    report::State,
};
use serde_json::json;
use std::{fs, time::Duration};

const LARGE: usize = 40 * 1024 * 1024;
const NAME: &str = "Nearby.bin";

fn large(seed: u64) -> Vec<u8> {
    let mut random = fastrand::Rng::with_seed(seed);
    let mut bytes = vec![0; LARGE];
    random.fill(&mut bytes);
    bytes
}
/// The person turns it on, and Drive hears of this computer.
fn turn_on(running: &Running) {
    running.sync.nearby(true);
    let is_there = || running.sync.shown().nearby.state != nearby::State::Off;
    wait("an answer from the network and from Drive", is_there);
    let state = running.sync.shown().nearby.state;
    assert_eq!(state, nearby::State::On, "no computer can be nearby here");
}
fn clear(person: &Person) {
    for entry in person.drive.list().unwrap() {
        if !entry.trashed && entry.parent.as_deref() == Some(MINE) {
            person.drive.trash(&entry.id).unwrap();
        }
    }
}

#[test]
#[ignore = "needs a workspace of its own"]
fn a_second_computer_takes_a_file_from_the_first() {
    let address = env("OWS_TOUR_ALONE").trim_end_matches('/').to_owned();
    let person = Person::new(&address, None);
    clear(&person);
    let (one, two) = (
        Computer::new("near-one", &person, "My files"),
        Computer::new("near-two", &person, "My files"),
    );
    let first = one.begin(MINE);
    wait("the first folder", || one.at("").exists());
    let bytes = large(1);
    fs::write(one.at(NAME), &bytes).unwrap();
    wait("the file in Drive", || {
        first.state() == State::Even && !first.sync.shown().passed.is_empty()
    });
    turn_on(&first);

    // The second computer has its switch on before anything comes to it.
    person.call("drive.folder.create", json!({ "name": "Beside" }));
    let second = two.begin(MINE);
    turn_on(&second);
    let file = |at: &Computer| fs::read(at.at(NAME)).is_ok_and(|now| now == bytes);
    wait("the file on the second computer", || file(&two));
    // What is shown is a moment behind.
    wait("its rest", || second.state() == State::Even);
    let shown = second.sync.shown().nearby;
    println!(
        "{} bytes from Drive, {} from the computer beside",
        two.line.came(),
        shown.came
    );

    // From here on all of it is nearby.
    let mut next = large(2);
    let mut round = |what: &str, change: &mut dyn FnMut(&mut Vec<u8>)| {
        change(&mut next);
        let before = second.sync.shown().nearby.came;
        two.line.came();
        fs::write(one.at(NAME), &next).unwrap();
        let took = time(|| fs::read(two.at(NAME)).is_ok_and(|now| now == next));
        wait("rest", || {
            first.state() == State::Even && second.state() == State::Even
        });
        let from = (
            two.line.came(),
            second.sync.shown().nearby.came.saturating_sub(before),
        );
        println!(
            "{took:>6} ms  {what}: {} bytes from Drive, {} from beside",
            from.0, from.1
        );
        from
    };
    assert_eq!(round("40 MB of new bytes", &mut |_| {}), (0, LARGE as u64));
    let block = 4 * 1024 * 1024;
    let one_byte = &mut |bytes: &mut Vec<u8>| bytes[LARGE / 2] ^= 255;
    assert_eq!(round("one byte in the middle", one_byte), (0, block));

    // The first computer rests, and Drive gives everything.
    first.sync.nearby(false);
    wait("the first one is off", || {
        first.sync.shown().nearby.state == nearby::State::Off
    });
    let one_byte = &mut |bytes: &mut Vec<u8>| bytes[LARGE / 4] ^= 255;
    assert_eq!(round("one byte, and nobody beside", one_byte), (block, 0));
    clear(&person);
}

#[test]
#[ignore = "needs a workspace and two people"]
fn a_colleague_takes_a_file_from_the_computer_beside() {
    let address = env("OWS_TOUR").trim_end_matches('/').to_owned();
    let ada = Person::new(&address, Some(&env("OWS_TOUR_COOKIE")));
    let grace = Person::new(&address, Some(&env("OWS_TOUR_COOKIE_2")));
    let (ground, name) = Ground::make(&address, &ada, &grace);
    let (one, two) = (
        Computer::new("near-ada", &ada, &name),
        Computer::new("near-grace", &grace, &name),
    );
    let adas = one.begin(&ground.id);
    let graces = two.begin(&ground.id);
    wait("the folder on both", || {
        one.at("").exists() && two.at("").exists()
    });
    turn_on(&adas);
    turn_on(&graces);
    let bytes = large(4);
    fs::write(one.at(NAME), &bytes).unwrap();
    let took = time(|| fs::read(two.at(NAME)).is_ok_and(|now| now == bytes));
    wait("rest", || graces.state() == State::Even);
    let beside = graces.sync.shown().nearby.came;
    let drives = two.line.came();
    println!("{took:>6} ms  40 MB: {drives} bytes from Drive, {beside} from Ada's computer");
    assert_eq!((drives, beside), (0, LARGE as u64));
    wait("what Ada's computer says of it", || {
        adas.sync.shown().nearby.gave == beside
    });

    // Grace may no longer download it, and Ada's computer is asked for nothing.
    let file = ground.find(NAME).unwrap();
    ground.member("remove", &grace, None);
    let (computer, at) = ("grace-computer", "192.168.0.2");
    let refused = grace
        .drive
        .nearby_ask(&file.id, file.revision, computer, at);
    // For her there is no such file, as there is no such question at an older workspace.
    assert!(
        !matches!(refused, Ok(Some(_))),
        "whoever is out gets a ticket"
    );
}

/// What the file is in each round, and whether the other computer gives it. Otherwise Drive does.
const ROUNDS: [(&str, bool); 4] = [
    ("40 MB of new bytes", true),
    ("one byte of them changed", true),
    ("40 MB of new bytes", false),
    ("one byte of them changed", false),
];
fn round(number: usize) -> Vec<u8> {
    let mut bytes = large(3 + number as u64 / 2);
    if number % 2 == 1 {
        bytes[LARGE / 2] ^= 255;
    }
    bytes
}

#[test]
#[ignore = "needs a workspace of its own and a second computer"]
fn two_real_computers_side_by_side() {
    let address = env("OWS_TOUR_ALONE").trim_end_matches('/').to_owned();
    let person = Person::new(&address, None);
    let gives = env("OWS_NEAR") == "give";
    let mine = Computer::new("near-real", &person, "My files");
    let there = |name: &str| {
        let all = person.drive.list().unwrap_or_default();
        let mut all = all.into_iter().filter(|entry| !entry.trashed);
        all.find(|entry| entry.name == name)
    };
    let patience = |what: &str, until: &dyn Fn() -> bool| {
        println!("waits for {what}");
        for _ in 0..6000 {
            if until() {
                return;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        panic!("nobody came: {what}");
    };
    // Each says in Drive how far it is: the file is written once the other one waits for it.
    let says = |name: &str| {
        person.call("drive.folder.create", json!({ "name": name }));
    };
    let ready = |number: usize| format!("Ready for {number}");
    let begin = || {
        let running = mine.begin(MINE);
        wait("the folder", || mine.at("").exists());
        turn_on(&running);
        running
    };
    if gives {
        clear(&person);
        let running = begin();
        says("First computer");
        for (number, (what, is_nearby)) in ROUNDS.into_iter().enumerate() {
            patience(what, &|| there(&ready(number)).is_some());
            running.sync.nearby(is_nearby);
            let wanted = [nearby::State::Off, nearby::State::On][usize::from(is_nearby)];
            wait("the switch", || running.sync.shown().nearby.state == wanted);
            fs::write(mine.at(NAME), round(number)).unwrap();
        }
        patience("the other computer to be done", &|| {
            there(&ready(ROUNDS.len())).is_some()
        });
        println!("gave {} bytes", running.sync.shown().nearby.gave);
        clear(&person);
        return;
    }
    patience("the other computer", &|| there("First computer").is_some());
    let running = begin();
    let mut seen = None;
    for (number, (what, is_nearby)) in ROUNDS.into_iter().enumerate() {
        let next = round(number);
        let before = running.sync.shown().nearby.came;
        mine.line.came();
        says(&ready(number));
        patience(what, &|| {
            let now = there(NAME).map(|entry| entry.revision);
            now.is_some() && now != seen
        });
        // From here on the bytes are in Drive, and on the other computer.
        let took = time(|| fs::read(mine.at(NAME)).is_ok_and(|now| now == next));
        let nearby = running.sync.shown().nearby.came - before;
        let drives = mine.line.came();
        println!("{took:>6} ms  {what}: {drives} bytes from Drive, {nearby} from beside");
        let much = [LARGE as u64, 4 * 1024 * 1024][number % 2];
        let expected = if is_nearby { (0, much) } else { (much, 0) };
        assert_eq!((drives, nearby), expected);
        wait("rest", || running.state() == State::Even);
        seen = there(NAME).map(|entry| entry.revision);
    }
    says(&ready(ROUNDS.len()));
}
