//! Files that are put together from what is here, what computers nearby have and what Drive sends. Two computers of
//! this one speak over its own loopback; whoever is not as they should be is played by the tests.

use ows_client::CallError;
use ows_sync::{
    carry::{Carrier, Job, Outcome, There, sha256_of},
    files::{Files, Service},
    names::System,
    nearby::{Given, Nearby, State, Wish},
    opening::{Opening, Waits},
    pace::Limits,
    remote::{Id, Kept, MINE, Remote},
    testing::{
        Fuse,
        cloud::{Cloud, Item},
        desk::Desk,
        judge::ticket,
        memory::{Memory, Shared},
    },
};
use std::{
    io::{Read, Write},
    net::{Ipv4Addr, SocketAddrV4, TcpListener, TcpStream},
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};

const BLOCK: usize = 4 * 1024 * 1024;
const ROOT: &str = "/Open Workspace";

/// Drive with blocks of the size it has.
fn cloud() -> Arc<Cloud> {
    let cloud = Cloud::new(Arc::new(Fuse::new()), 3);
    cloud.options.lock().unwrap().block = BLOCK as u64;
    Arc::new(cloud)
}
fn noise(seed: u64, much: usize) -> Vec<u8> {
    let mut random = fastrand::Rng::with_seed(seed);
    let mut bytes = vec![0; much];
    random.fill(&mut bytes);
    bytes
}

/// A computer with a synced folder and nothing that runs by itself but the way to others nearby.
struct Computer {
    memory: Arc<Memory>,
    carrier: Carrier,
    cloud: Arc<Cloud>,
}
impl Computer {
    fn new(cloud: &Arc<Cloud>) -> Self {
        let memory = Arc::new(Memory::new(System::Mac, Arc::new(Fuse::new())));
        memory.folder(Path::new(ROOT)).unwrap();
        memory.folder(&Path::new(ROOT).join(".ows")).unwrap();
        let files: Arc<dyn Files> = Arc::new(Shared(memory.clone()));
        let remote: Arc<dyn Remote> = cloud.clone();
        let mut carrier = Carrier::new(files.clone(), remote.clone(), PathBuf::from(ROOT));
        let (pace, halted) = (carrier.pace.clone(), carrier.halted.clone());
        carrier.nearby = Nearby::at(Some(Ipv4Addr::LOCALHOST), files, remote, pace, halted);
        carrier.nearby.may(true);
        memory.folder(carrier.hold("x").parent().unwrap()).unwrap();
        Self {
            memory,
            carrier,
            cloud: cloud.clone(),
        }
    }
    /// The person turned it on, and Drive heard of it.
    fn near(self) -> Self {
        self.carrier.nearby.want(Wish::new(true));
        wait(|| self.carrier.nearby.shown().state == State::On);
        self
    }
    /// Has a file that both sides agreed on, and gives it to others.
    fn has(self, id: &str, bytes: &[u8]) -> Self {
        self.has_as(id, bytes, bytes)
    }
    /// Has these bytes, and takes them for the others.
    fn has_as(self, id: &str, bytes: &[u8], others: &[u8]) -> Self {
        let (path, id) = (Path::new(ROOT).join("Plan.bin"), id.to_owned());
        self.memory.save(&path, bytes).unwrap();
        let seen = Shared(self.memory.clone()).look(&path).unwrap();
        let sha256 = sha256_of(others);
        self.carrier.nearby.finds(Arc::new(move |asked| {
            (asked == id).then(|| Given {
                path: path.clone(),
                seen,
                sha256: sha256.clone(),
            })
        }));
        self
    }
    fn job(&self, id: &str) -> Job {
        let entry = self.cloud.one(id).unwrap().unwrap();
        let path = Path::new(ROOT).join("Plan.bin");
        let seen = Shared(self.memory.clone()).look(&path).ok();
        Job::Take {
            entry,
            name: "arriving".into(),
            go_on: true,
            to: "Plan.bin".into(),
            there: seen.map(|seen| There { seen, meets: None }),
            read_only: false,
        }
    }
    fn take(&self, id: &str) -> Outcome {
        self.carrier.run(self.job(id))
    }
    /// It arrived with these bytes and no others. The next time begins anew.
    fn took(&self, id: &str, bytes: &[u8]) {
        match self.take(id) {
            Outcome::Took { sha256, .. } => assert_eq!(sha256, sha256_of(bytes)),
            other => panic!("it did not come: {}", said(&other)),
        }
        let held = self.carrier.hold("arriving");
        let arrived = self.memory.bytes(&held).unwrap();
        assert!(arrived == bytes, "the file has other bytes than its hash");
        self.memory.delete(&held).unwrap();
    }
}
impl Drop for Computer {
    fn drop(&mut self) {
        self.carrier.nearby.may(false);
    }
}
fn said(outcome: &Outcome) -> String {
    format!("{outcome:?}").chars().take(300).collect()
}
#[track_caller]
fn wait(mut until: impl FnMut() -> bool) {
    let start = Instant::now();
    while !until() {
        assert!(start.elapsed() < Duration::from_secs(10), "it never came");
        thread::sleep(Duration::from_millis(5));
    }
}
/// How many bytes Drive gave since the last time.
fn given(cloud: &Cloud) -> usize {
    cloud.given.swap(0, Ordering::Relaxed) as usize
}

fn file(cloud: &Cloud, bytes: &[u8]) -> Id {
    cloud.file(MINE, "Plan.bin", bytes)
}

// What is here.

#[test]
fn of_a_changed_file_only_the_new_blocks_come_down() {
    let cloud = cloud();
    let old = noise(1, 3 * BLOCK + 1000);
    let id = file(&cloud, &old);
    let ada = Computer::new(&cloud);
    ada.memory
        .save(&Path::new(ROOT).join("Plan.bin"), &old)
        .unwrap();
    let mut new = old.clone();
    new[BLOCK + 5] ^= 1;
    cloud.save(&id, &new);
    given(&cloud);
    ada.took(&id, &new);
    assert_eq!(given(&cloud), BLOCK);

    // Something was added at the end: its last block is new, and those before are here.
    new.extend(noise(2, 2 * BLOCK));
    cloud.save(&id, &new);
    ada.took(&id, &new);
    assert_eq!(given(&cloud), BLOCK + 2 * BLOCK + 1000);

    // A workspace that knows no blocks sends all of it, as before.
    cloud.options.lock().unwrap().is_old = true;
    ada.took(&id, &new);
    assert_eq!(given(&cloud), new.len());
}

#[test]
fn a_break_goes_on_where_it_stood_and_two_versions_never_mix() {
    let cloud = cloud();
    let old = noise(1, 6 * BLOCK);
    let id = file(&cloud, &old);
    let ada = Computer::new(&cloud);
    let path = Path::new(ROOT).join("Plan.bin");
    ada.memory.save(&path, &old).unwrap();
    let mut new = old.clone();
    for block in [1, 2, 4] {
        new[block * BLOCK] ^= 1;
    }
    cloud.save(&id, &new);
    given(&cloud);
    // The line breaks after every block that came.
    let breaks = || {
        let pieces = AtomicU64::new(0);
        let step = move |name: &str| name == "part" && pieces.fetch_add(1, Ordering::Relaxed) == 1;
        let line = cloud.clone();
        let mut done = false;
        *cloud.fuse.meanwhile.lock().unwrap() = Some(Box::new(move |name| {
            if !done && step(name) {
                line.options.lock().unwrap().offline = true;
                done = true;
            }
        }));
    };
    breaks();
    let broken = ada.take(&id);
    assert!(matches!(broken, Outcome::Failed { .. }), "{broken:?}");
    cloud.options.lock().unwrap().offline = false;
    let first = given(&cloud);
    assert_eq!(first, BLOCK);
    *cloud.fuse.meanwhile.lock().unwrap() = None;
    ada.took(&id, &new);
    assert_eq!(given(&cloud), 2 * BLOCK);

    // It breaks again, and somebody saves another version before it goes on.
    breaks();
    assert!(matches!(ada.take(&id), Outcome::Failed { .. }));
    cloud.options.lock().unwrap().offline = false;
    *cloud.fuse.meanwhile.lock().unwrap() = None;
    let before = ada.job(&id);
    let mut newest = new.clone();
    newest[5 * BLOCK] ^= 1;
    cloud.save(&id, &newest);
    // One who does not know it yet takes nothing of the new one for the old one.
    let overtaken = ada.carrier.run(before);
    assert!(
        matches!(overtaken, Outcome::Overtaken { .. }),
        "{}",
        said(&overtaken)
    );
    ada.took(&id, &newest);
}

#[test]
fn a_file_that_is_written_in_meanwhile_does_no_harm() {
    let cloud = cloud();
    let old = noise(1, 3 * BLOCK);
    let id = file(&cloud, &old);
    let ada = Computer::new(&cloud);
    let path = Path::new(ROOT).join("Plan.bin");
    ada.memory.save(&path, &old).unwrap();
    let mut new = old.clone();
    new[0] ^= 1;
    cloud.save(&id, &new);
    let job = ada.job(&id);
    ada.memory.save(&path, &noise(9, 3 * BLOCK)).unwrap();
    given(&cloud);
    let Outcome::Took { sha256, .. } = ada.carrier.run(job) else {
        panic!("it did not come");
    };
    assert_eq!((sha256, given(&cloud)), (sha256_of(&new), 3 * BLOCK));
}

// Computers nearby.

#[test]
fn a_file_comes_from_the_computer_beside_and_not_from_drive() {
    let cloud = cloud();
    let bytes = noise(1, 3 * BLOCK + 77);
    let id = file(&cloud, &bytes);
    let grace = Computer::new(&cloud).has(&id, &bytes).near();
    let ada = Computer::new(&cloud).near();
    ada.took(&id, &bytes);
    assert_eq!(given(&cloud), 0);
    let much = bytes.len() as u64;
    assert_eq!(ada.carrier.nearby.shown().came, much);
    wait(|| grace.carrier.nearby.shown().gave == much);

    // One that is too small to have blocks comes whole, and one that is smaller still from Drive alone.
    for (size, drives) in [(1024 * 1024 + 1, 0), (1024 * 1024 - 1, 1024 * 1024 - 1)] {
        let bytes = noise(2, size);
        cloud.save(&id, &bytes);
        let _linus = Computer::new(&cloud).has(&id, &bytes).near();
        ada.took(&id, &bytes);
        assert_eq!(given(&cloud), drives);
    }
}

#[test]
fn only_what_changed_is_asked_for_nearby_too() {
    let cloud = cloud();
    let old = noise(1, 4 * BLOCK);
    let id = file(&cloud, &old);
    let mut new = old.clone();
    new[2 * BLOCK] ^= 1;
    cloud.save(&id, &new);
    let _grace = Computer::new(&cloud).has(&id, &new).near();
    let ada = Computer::new(&cloud).near();
    ada.memory
        .save(&Path::new(ROOT).join("Plan.bin"), &old)
        .unwrap();
    ada.took(&id, &new);
    assert_eq!(ada.carrier.nearby.shown().came, BLOCK as u64);
    assert_eq!(given(&cloud), 0);
}

#[test]
fn nothing_happens_before_the_person_turned_it_on() {
    let cloud = cloud();
    let bytes = noise(1, 2 * BLOCK);
    let id = file(&cloud, &bytes);
    let _grace = Computer::new(&cloud).has(&id, &bytes).near();
    let ada = Computer::new(&cloud);
    ada.took(&id, &bytes);
    assert_eq!(cloud.judge.rules.lock().unwrap().asked, 0);
    assert_eq!(cloud.judge.there().len(), 1);
    assert_eq!(ada.carrier.nearby.shown().state, State::Off);

    // Where the organization does not want it, that is known before anybody turns it on, and a yes changes nothing.
    cloud.judge.rules.lock().unwrap().allowed = false;
    let bob = Computer::new(&cloud);
    let shown = || bob.carrier.nearby.shown();
    wait(|| shown().state == State::NotAllowed);
    assert_eq!((shown().wanted, cloud.judge.there().len()), (false, 1));
    ada.carrier.nearby.want(Wish::new(true));
    wait(|| ada.carrier.nearby.shown().state == State::NotAllowed);
    given(&cloud);
    ada.took(&id, &bytes);
    assert_eq!(given(&cloud), bytes.len());
}

/// A program that opens a file whose bytes are only in Drive.
struct Program(Vec<u8>);
impl Waits for Program {
    fn take(&mut self, from: u64, bytes: &[u8]) -> bool {
        assert_eq!(from as usize, self.0.len());
        self.0.extend(bytes);
        true
    }
    fn still(&mut self, _: u64) -> bool {
        true
    }
}

#[test]
fn a_program_that_opens_a_file_gets_it_from_nearby_too() {
    let cloud = cloud();
    let bytes = noise(1, 5 * BLOCK + 9);
    let id = file(&cloud, &bytes);
    let grace = Computer::new(&cloud).has(&id, &bytes).near();
    let ada = Computer::new(&cloud).near();
    let carrier = &ada.carrier;
    let service = Service {
        remote: carrier.remote.clone(),
        pace: carrier.pace.clone(),
        nearby: carrier.nearby.clone(),
        moving: carrier.moving.clone(),
        tell: Arc::new(|_| {}),
    };
    let revision = cloud.one(&id).unwrap().unwrap().revision;
    let open = || {
        given(&cloud);
        let (size, mut got) = (bytes.len() as u64, Program(vec![]));
        let mut opening = Opening::new(&service, &id, revision, &mut got).unwrap();
        opening.give(0..size, &mut got).unwrap();
        assert!(got.0 == bytes, "it got other bytes");
        given(&cloud)
    };
    assert_eq!(open(), 0);

    // Whoever has other bytes than they think is asked no further. Drive gives the rest.
    drop(grace);
    let mut others = bytes.clone();
    others[2 * BLOCK + 7] ^= 1;
    let _bob = Computer::new(&cloud).has_as(&id, &others, &bytes).near();
    assert_eq!(open(), 3 * BLOCK + 9);
}

#[test]
fn a_pause_ends_it_on_both_sides() {
    let cloud = cloud();
    let bytes = noise(1, 2 * BLOCK);
    let id = file(&cloud, &bytes);
    let grace = Computer::new(&cloud).has(&id, &bytes).near();
    let ada = Computer::new(&cloud).near();
    let address: SocketAddrV4 = {
        let there = cloud.judge.there();
        assert_eq!(there.len(), 2);
        grace.carrier.halted.store(true, Ordering::Relaxed);
        there[0].parse().unwrap()
    };
    // Nothing is given from the moment of the pause, and soon nobody listens any more.
    ada.took(&id, &bytes);
    assert_eq!(given(&cloud), bytes.len());
    grace.carrier.nearby.may(false);
    ada.carrier.nearby.may(false);
    wait(|| cloud.judge.there().is_empty());
    wait(|| TcpStream::connect(address).is_err());
}

#[test]
fn a_file_that_was_changed_since_is_not_given() {
    let cloud = cloud();
    let bytes = noise(1, 2 * BLOCK);
    let id = file(&cloud, &bytes);
    let grace = Computer::new(&cloud).has(&id, &bytes).near();
    // Hers alone, and nobody else's to read yet.
    let hers = noise(5, 2 * BLOCK);
    let path = Path::new(ROOT).join("Plan.bin");
    grace.memory.save(&path, &hers).unwrap();
    let ada = Computer::new(&cloud).near();
    ada.took(&id, &bytes);
    assert_eq!(given(&cloud), bytes.len());
    assert_eq!(grace.carrier.nearby.shown().gave, 0);
}

#[test]
fn who_may_no_longer_have_it_gets_nothing() {
    let cloud = cloud();
    let bytes = noise(1, 2 * BLOCK);
    let id = file(&cloud, &bytes);
    let grace = Computer::new(&cloud).has(&id, &bytes).near();
    let ada = Computer::new(&cloud).near();
    let job = ada.job(&id);
    cloud.change(&id, |item| item.hidden = true);
    let refused = ada.carrier.run(job);
    let is_refused = matches!(refused, Outcome::Failed { .. } | Outcome::Overtaken { .. });
    assert!(is_refused, "{}", said(&refused));
    assert_eq!(grace.carrier.nearby.shown().gave, 0);
}

/// Somebody who is there and speaks as they like. Answers what the ones who came said first.
fn somebody(cloud: &Cloud, act: impl Fn(TcpStream) + Send + Sync + 'static) -> mpsc::Receiver<()> {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let address = listener.local_addr().unwrap().to_string();
    cloud.judge.put("somebody", &address);
    let (tell, came) = mpsc::channel();
    let act = Arc::new(act);
    thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let _ = tell.send(());
            let act = act.clone();
            thread::spawn(move || act(stream));
        }
    });
    came
}

#[test]
fn a_computer_that_is_slow_silent_or_no_computer_is_left_alone() {
    type Act = fn(TcpStream);
    let acts: [(&str, Act, u64); 4] = [
        ("closes at once", drop, 1_000),
        (
            "says nothing",
            |stream| {
                thread::sleep(Duration::from_secs(20));
                drop(stream);
            },
            3_000,
        ),
        (
            "says a byte now and then, for ever",
            |mut stream| {
                while stream.write_all(&[0]).is_ok() {
                    thread::sleep(Duration::from_millis(100));
                }
            },
            3_000,
        ),
        (
            "says something else",
            |mut stream| {
                let _ = stream.write_all(&noise(3, 100_000));
                thread::sleep(Duration::from_secs(1));
            },
            1_000,
        ),
    ];
    for (what, act, most) in acts {
        let cloud = cloud();
        let bytes = noise(1, 3 * BLOCK);
        let id = file(&cloud, &bytes);
        let came = somebody(&cloud, act);
        let ada = Computer::new(&cloud).near();
        given(&cloud);
        let start = Instant::now();
        ada.took(&id, &bytes);
        let took = start.elapsed();
        assert_eq!(given(&cloud), bytes.len(), "{what}");
        assert_eq!(came.try_iter().count(), 1, "{what}: it was tried once");
        assert!(took < Duration::from_millis(most), "{what}: {took:?}");
        // The next file does not even try.
        ada.took(&id, &bytes);
        assert_eq!(came.try_iter().count(), 0, "{what}");
    }
}

#[test]
fn drive_goes_on_from_the_block_where_a_computer_became_slow_or_went() {
    let cloud = cloud();
    let bytes = noise(1, 6 * BLOCK);
    let id = file(&cloud, &bytes);
    let grace = Computer::new(&cloud).has(&id, &bytes).near();
    // Its person limited what goes up, to less than is of use to others.
    let (up, down) = (300_000, 0);
    grace.carrier.pace.limit(Limits { up, down });
    let ada = Computer::new(&cloud).near();
    let start = Instant::now();
    ada.took(&id, &bytes);
    assert!(
        start.elapsed() < Duration::from_secs(5),
        "{:?}",
        start.elapsed()
    );
    assert_eq!(given(&cloud), bytes.len());

    // Another one is closed in the middle of the file.
    let (up, down) = (0, 0);
    grace.carrier.pace.limit(Limits { up, down });
    let linus = Computer::new(&cloud).near();
    let (nearby, halted) = (grace.carrier.nearby.clone(), grace.carrier.halted.clone());
    let before = nearby.shown().gave;
    let closes = thread::spawn(move || {
        wait(|| nearby.shown().gave > before + BLOCK as u64);
        halted.store(true, Ordering::Relaxed);
    });
    linus.took(&id, &bytes);
    closes.join().unwrap();
    let (drives, came) = (given(&cloud), linus.carrier.nearby.shown().came as usize);
    assert_eq!(drives + came, bytes.len());
    assert!(came >= BLOCK, "{came}");
}

#[test]
fn wrong_bytes_are_never_kept() {
    let cloud = cloud();
    let bytes = noise(1, 3 * BLOCK);
    let id = file(&cloud, &bytes);
    // It has the right key and gives a file that is not this one: a computer that was taken over, or a broken disk.
    let mut wrong = bytes.clone();
    wrong[BLOCK + 9] ^= 1;
    let grace = Computer::new(&cloud).has(&id, &wrong);
    let (path, sha256) = (Path::new(ROOT).join("Plan.bin"), sha256_of(&bytes));
    let seen = Shared(grace.memory.clone()).look(&path).unwrap();
    grace.carrier.nearby.finds(Arc::new(move |_| {
        Some(Given {
            path: path.clone(),
            seen,
            sha256: sha256.clone(),
        })
    }));
    let grace = grace.near();
    let ada = Computer::new(&cloud).near();
    ada.took(&id, &bytes);
    // The first block was right, and from the wrong one on it is Drive's.
    assert_eq!(given(&cloud), 2 * BLOCK);
    let gave = || grace.carrier.nearby.shown().gave;
    let before = gave();
    ada.took(&id, &bytes);
    assert_eq!((given(&cloud), gave()), (bytes.len(), before));
}

#[test]
fn only_what_both_sides_agreed_on_and_what_may_be_kept_is_offered() {
    let mut desk = Desk::new(System::Mac, 1);
    let id = desk.cloud.file(MINE, "Plan.txt", b"as it is in Drive");
    desk.run();
    let given = desk.engine().gives(&id).unwrap();
    assert_eq!(given.sha256, sha256_of(b"as it is in Drive"));
    assert!(desk.engine().gives("another").is_none());

    // It is written in, and until both sides agree again it is nobody else's.
    desk.save("My files/Plan.txt", "written a moment ago");
    assert!(desk.engine().gives(&id).is_none());
    desk.run();
    let given = desk.engine().gives(&id).unwrap();
    assert_eq!(given.sha256, sha256_of(b"written a moment ago"));

    // From now on no computer may keep it.
    let protects = |item: &mut Item| item.kept_there = Some(Kept::Protected);
    desk.cloud.change(&id, protects);
    desk.run();
    assert!(desk.engine().gives(&id).is_none());
}

// Whoever comes to a computer that gives.

/// What a computer says to somebody with this ticket who does not know its key.
fn answer(address: &str, ticket: &str, more: &[u8]) -> Vec<u8> {
    use base64::{Engine as _, prelude::BASE64_URL_SAFE_NO_PAD};
    let ticket = BASE64_URL_SAFE_NO_PAD.decode(ticket).unwrap();
    let mut stream = TcpStream::connect(address).unwrap();
    let length = (ticket.len() as u16).to_be_bytes();
    let _ = stream.write_all(&[b"OWN1".as_slice(), &length, &ticket, more].concat());
    stream
        .set_read_timeout(Some(Duration::from_secs(6)))
        .unwrap();
    let mut heard = vec![];
    // A connection that is closed with something unread ends in an error, which is no answer either.
    let end = stream.read_to_end(&mut heard);
    let waits = |error: std::io::Error| error.kind() == std::io::ErrorKind::WouldBlock;
    assert!(!end.is_err_and(waits), "it holds on to the connection");
    heard
}

#[test]
fn a_ticket_that_ran_out_is_no_ticket() {
    let cloud = cloud();
    let bytes = noise(1, 2 * BLOCK);
    let id = file(&cloud, &bytes);
    let grace = Computer::new(&cloud).has(&id, &bytes).near();
    let ada = Computer::new(&cloud).near();
    cloud.judge.rules.lock().unwrap().holds = Duration::ZERO;
    ada.took(&id, &bytes);
    assert_eq!(given(&cloud), bytes.len());
    assert_eq!(grace.carrier.nearby.shown().gave, 0);
}

#[test]
fn who_only_heard_a_ticket_go_by_gets_nothing_and_takes_nothing_away() {
    let cloud = cloud();
    let bytes = noise(1, 2 * BLOCK);
    let id = file(&cloud, &bytes);
    let grace = Computer::new(&cloud).has(&id, &bytes).near();
    let revision = cloud.one(&id).unwrap().unwrap().revision;
    let tickets = || cloud.nearby_ask(&id, revision, "ada", "").unwrap().unwrap();
    let one = tickets().computers.remove(0);
    let frame = [36u32.to_be_bytes().as_slice(), &noise(4, 36)].concat();
    assert_eq!(answer(&one.address, &one.ticket, &frame), b"");
    // One of another secret, one that is no ticket, and nothing at all.
    let about = (id.as_str(), revision, bytes.len() as u64, "ab".repeat(32));
    let about = (about.0, about.1, about.2, about.3.as_str());
    let (other, _) = ticket(&[7; 32], [1; 12], about, i64::MAX);
    assert_eq!(answer(&one.address, &other, &frame), b"");
    assert_eq!(answer(&one.address, "", &frame), b"");
    let start = Instant::now();
    assert_eq!(answer(&one.address, &one.ticket, b""), b"");
    assert!(start.elapsed() < Duration::from_secs(5));
    assert_eq!(grace.carrier.nearby.shown().gave, 0);
    // It is still good for the one it was made for.
    let ada = Computer::new(&cloud).near();
    ada.took(&id, &bytes);
    assert_eq!(given(&cloud), 0);
}

#[test]
fn a_crowd_is_turned_away_and_the_others_are_served() {
    let cloud = cloud();
    let bytes = noise(1, 2 * BLOCK);
    let id = file(&cloud, &bytes);
    let _grace = Computer::new(&cloud).has(&id, &bytes).near();
    let address = cloud.judge.there()[0].clone();
    let crowd: Vec<_> = (0..40).map(|_| TcpStream::connect(&address)).collect();
    let ada = Computer::new(&cloud).near();
    ada.took(&id, &bytes);
    drop(crowd);
    // Whoever says nothing is not waited for, and then there is room again.
    given(&cloud);
    thread::sleep(Duration::from_secs(6));
    ada.took(&id, &bytes);
    assert_eq!(given(&cloud), 0);
}

#[test]
fn a_line_that_is_broken_says_so() {
    let cloud = cloud();
    let bytes = noise(1, 2 * BLOCK);
    let id = file(&cloud, &bytes);
    let revision = cloud.one(&id).unwrap().unwrap().revision;
    let mut out = vec![];
    let much = BLOCK as u64;
    let whole = cloud.part(&id, revision, 5..much + 5, &mut out, &mut |_| true);
    assert_eq!((whole, out.as_slice()), (Ok(true), &bytes[5..BLOCK + 5]));
    out.clear();
    let other = cloud.part(&id, revision + 1, 0..much, &mut out, &mut |_| true);
    assert_eq!((other, out.len()), (Ok(false), 0));
    let behind = cloud.part(&id, revision, much..3 * much, &mut out, &mut |_| true);
    assert_eq!((behind, out.len()), (Ok(false), 0));
    let ended = cloud.part(&id, revision, 0..2 * much, &mut out, &mut |_| false);
    assert_eq!((ended, out.len()), (Ok(false), BLOCK));
    cloud.options.lock().unwrap().offline = true;
    let broken = cloud.part(&id, revision, 0..much, &mut out, &mut |_| true);
    assert_eq!(broken, Err(CallError::Offline));
}
