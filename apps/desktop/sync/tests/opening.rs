//! A program opens a file whose bytes are only in Drive: which of them it gets, and what it hears where they do not come.

use ows_client::CallError;
use ows_sync::{
    carry::Carrier,
    files::{Files, Service},
    names::System,
    opening::{Broken, Opening, Waits},
    remote::{Id, MINE},
    testing::{
        Fuse,
        cloud::Cloud,
        memory::{Memory, Shared},
    },
};
use std::{
    path::PathBuf,
    sync::{Arc, atomic::Ordering},
    time::{Duration, Instant},
};

const BLOCK: usize = 64 * 1024;

fn noise(seed: u64, size: usize) -> Vec<u8> {
    let mut random = fastrand::Rng::with_seed(seed);
    (0..size).map(|_| random.u8(..)).collect()
}
struct There {
    cloud: Arc<Cloud>,
    service: Service,
    id: Id,
    bytes: Vec<u8>,
}
impl There {
    fn new(size: usize) -> Self {
        let cloud = Arc::new(Cloud::new(Arc::new(Fuse::new()), 1));
        cloud.options.lock().unwrap().block = BLOCK as u64;
        let bytes = noise(1, size);
        let id = cloud.file(MINE, "Film.mov", &bytes);
        let memory = Arc::new(Memory::new(System::Mac, Arc::new(Fuse::new())));
        let files: Arc<dyn Files> = Arc::new(Shared(memory));
        let carrier = Carrier::new(files, cloud.clone(), PathBuf::from("/"));
        let service = Service {
            remote: carrier.remote,
            pace: carrier.pace,
            nearby: carrier.nearby,
            moving: carrier.moving,
            tell: Arc::new(|_| {}),
        };
        Self {
            cloud,
            service,
            id,
            bytes,
        }
    }
    fn revision(&self) -> i64 {
        let items = self.cloud.items();
        items[&self.id].versions.last().unwrap().revision
    }
    /// Reads a part of the version that is there now, or of the one that was.
    fn read(&self, part: std::ops::Range<usize>, revision: i64) -> (Got, Result<(), Broken>) {
        let mut got = Got::default();
        let part = part.start as u64..part.end as u64;
        let opening = Opening::new(&self.service, &self.id, revision, &mut got);
        let answer = opening.and_then(|mut opening| opening.give(part, &mut got));
        assert!(self.service.moving.lock().unwrap().is_empty());
        (got, answer)
    }
}
/// The bytes a program got, in the order in which they came.
#[derive(Default)]
struct Got {
    parts: Vec<(u64, Vec<u8>)>,
    /// It goes once it has this many bytes.
    until: Option<usize>,
    /// It goes at this time.
    leaves: Option<Instant>,
}
impl Got {
    fn size(&self) -> usize {
        self.parts.iter().map(|(_, bytes)| bytes.len()).sum()
    }
    /// One range without a gap, with the bytes of the file.
    fn is(&self, of: &[u8]) -> std::ops::Range<usize> {
        let start = self.parts.first().map_or(0, |(from, _)| *from as usize);
        let mut at = start;
        for (from, bytes) in &self.parts {
            assert_eq!(*from as usize, at);
            assert!(of[at..at + bytes.len()] == **bytes, "other bytes at {at}");
            at += bytes.len();
        }
        start..at
    }
}
impl Waits for Got {
    fn take(&mut self, from: u64, bytes: &[u8]) -> bool {
        self.parts.push((from, bytes.to_vec()));
        true
    }
    fn still(&mut self, _: u64) -> bool {
        self.until.is_none_or(|until| self.size() < until)
            && self.leaves.is_none_or(|leaves| leaves > Instant::now())
    }
}

#[test]
fn a_part_comes_with_the_blocks_it_is_in() {
    let there = There::new(10 * BLOCK + 77);
    let now = there.revision();
    let (got, answer) = there.read(3 * BLOCK + 5..3 * BLOCK + 9, now);
    assert_eq!(
        (got.is(&there.bytes), answer),
        (3 * BLOCK..4 * BLOCK, Ok(()))
    );
    assert_eq!(there.cloud.given.load(Ordering::Relaxed), BLOCK as u64);
    let (got, answer) = there.read(4 * BLOCK - 1..6 * BLOCK, now);
    assert_eq!(
        (got.is(&there.bytes), answer),
        (3 * BLOCK..6 * BLOCK, Ok(()))
    );
    // The end of the file, and all of it.
    let (got, answer) = there.read(10 * BLOCK + 70..10 * BLOCK + 77, now);
    assert_eq!(got.is(&there.bytes), 10 * BLOCK..there.bytes.len());
    assert_eq!(answer, Ok(()));
    let (got, answer) = there.read(0..there.bytes.len(), now);
    assert_eq!(
        (got.is(&there.bytes), answer),
        (0..there.bytes.len(), Ok(()))
    );
}

#[test]
fn a_small_file_comes_whole() {
    let there = There::new(BLOCK + 9);
    let (got, answer) = there.read(BLOCK + 2..BLOCK + 4, there.revision());
    assert_eq!((got.is(&there.bytes), answer), (0..BLOCK + 9, Ok(())));
    // Where Drive knows no hash of it, the bytes come as they are.
    there.cloud.options.lock().unwrap().no_first_hash = true;
    let (got, answer) = there.read(0..5, there.revision());
    assert_eq!((got.is(&there.bytes), answer), (0..BLOCK, Ok(())));
    let there = There::new(0);
    let (got, answer) = there.read(0..0, there.revision());
    assert_eq!((got.size(), answer), (0, Ok(())));
}

#[test]
fn a_way_that_breaks_goes_on_behind_what_came() {
    let there = There::new(20 * BLOCK);
    let mut parts = 0;
    let twice = move |step: &str| {
        step == "part" && {
            parts += 1;
            parts % 5 == 0
        }
    };
    there.cloud.breaks(Some(Box::new(twice)));
    let (got, answer) = there.read(0..20 * BLOCK, there.revision());
    assert_eq!((got.is(&there.bytes), answer), (0..20 * BLOCK, Ok(())));

    // Where it stays broken the program hears it after a few seconds. What it got until then is right.
    let mut parts = 0;
    let from_then_on = move |step: &str| {
        parts += i32::from(step == "part");
        parts > 7
    };
    there.cloud.breaks(Some(Box::new(from_then_on)));
    let begun = Instant::now();
    let (got, answer) = there.read(0..20 * BLOCK, there.revision());
    assert_eq!(answer, Err(Broken::Failed(CallError::Offline)));
    assert_eq!(got.is(&there.bytes), 0..7 * BLOCK);
    assert!(begun.elapsed() < Duration::from_secs(8));
}

#[test]
fn another_version_is_given_to_nobody() {
    let there = There::new(20 * BLOCK);
    let before = there.revision();
    let (cloud, id) = (there.cloud.clone(), there.id.clone());
    let mut parts = 0;
    // Somebody saves while it is read, and its connection breaks. The rest would be of the new version.
    let new = noise(2, 20 * BLOCK);
    there.cloud.breaks(Some(Box::new(move |step| {
        parts += i32::from(step == "part");
        let breaks = parts == 4 && step == "part";
        if breaks {
            cloud.save(&id, &new);
        }
        breaks
    })));
    let (got, answer) = there.read(0..20 * BLOCK, before);
    assert_eq!(
        (got.is(&there.bytes), answer),
        (0..3 * BLOCK, Err(Broken::Overtaken))
    );
    let (got, answer) = there.read(0..20 * BLOCK, before);
    assert_eq!((got.size(), answer), (0, Err(Broken::Overtaken)));

    // Nor is one that was removed, or that no computer may have any more.
    let there = There::new(BLOCK);
    there.cloud.change(&there.id, |item| item.trashed = true);
    let (_, answer) = there.read(0..5, there.revision());
    assert_eq!(answer, Err(Broken::Overtaken));
}

#[test]
fn bytes_that_are_not_the_files_are_given_to_nobody() {
    let there = There::new(6 * BLOCK);
    there.cloud.options.lock().unwrap().spoils = Some(4 * BLOCK as u64 + 3);
    let (got, answer) = there.read(0..6 * BLOCK, there.revision());
    assert_eq!(
        (got.is(&there.bytes), answer),
        (0..4 * BLOCK, Err(Broken::Wrong))
    );
    for no_first_hash in [false, true] {
        let there = There::new(BLOCK);
        there.cloud.options.lock().unwrap().no_first_hash = no_first_hash;
        there.cloud.options.lock().unwrap().spoils = Some(3);
        let (got, answer) = there.read(0..BLOCK, there.revision());
        assert_eq!((got.size(), answer), (0, Err(Broken::Wrong)));
    }
}

#[test]
fn it_ends_when_nobody_waits() {
    let there = There::new(20 * BLOCK);
    let size = there.bytes.len() as u64;
    let mut got = Got {
        until: Some(2 * BLOCK),
        ..Got::default()
    };
    let now = there.revision();
    let mut opening = Opening::new(&there.service, &there.id, now, &mut got).unwrap();
    let answer = opening.give(0..size, &mut got);
    assert_eq!(
        (got.is(&there.bytes), answer),
        (0..2 * BLOCK, Err(Broken::Left))
    );

    // Also while there is no way.
    there.cloud.options.lock().unwrap().offline = true;
    let mut got = Got {
        leaves: Some(Instant::now() + Duration::from_millis(500)),
        ..Got::default()
    };
    let begun = Instant::now();
    let answer = Opening::new(&there.service, &there.id, now, &mut got);
    assert_eq!(answer.err(), Some(Broken::Left));
    assert!(begun.elapsed() < Duration::from_secs(1));
}
