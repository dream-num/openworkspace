//! How fast bytes go: the limits the person sets, and what can be said about when it is done.

use serde::{Deserialize, Serialize};
use std::{
    collections::VecDeque,
    sync::{
        Mutex, PoisonError,
        atomic::{AtomicU64, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

/// Bytes in a second, up and down. Zero is no limit.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Limits {
    pub up: u64,
    pub down: u64,
}

/// One direction of the way, which everybody who carries bytes shares.
#[derive(Default)]
struct Lane {
    /// Bytes that went, for how fast it is.
    went: AtomicU64,
    most: AtomicU64,
    /// Until when the way is taken by what was let through already.
    taken: Mutex<Option<Instant>>,
}

#[derive(Default)]
pub struct Way {
    up: Lane,
    down: Lane,
}
impl Way {
    pub fn limit(&self, limits: Limits) {
        self.up.most.store(limits.up, Ordering::Relaxed);
        self.down.most.store(limits.down, Ordering::Relaxed);
    }
    pub fn went(&self) -> u64 {
        self.up.went.load(Ordering::Relaxed) + self.down.went.load(Ordering::Relaxed)
    }
    /// These bytes went. Returns once the next ones may, or as soon as `is_over` says that nobody goes on.
    pub fn pass(&self, up: bool, bytes: u64, is_over: impl Fn() -> bool) {
        let lane = if up { &self.up } else { &self.down };
        lane.went.fetch_add(bytes, Ordering::Relaxed);
        let most = lane.most.load(Ordering::Relaxed);
        if most == 0 || bytes == 0 {
            return;
        }
        let until = {
            let mut taken = lane.taken.lock().unwrap_or_else(PoisonError::into_inner);
            let now = Instant::now();
            let from = taken.filter(|taken| *taken > now).unwrap_or(now);
            let until = from + Duration::from_secs_f64(bytes as f64 / most as f64);
            *taken = Some(until);
            until
        };
        loop {
            let wait = until.saturating_duration_since(Instant::now());
            // A limit that the person takes away counts at once.
            if wait.is_zero() || is_over() || lane.most.load(Ordering::Relaxed) != most {
                return;
            }
            thread::sleep(wait.min(Duration::from_millis(100)));
        }
    }
}

/// How fast it went lately.
#[derive(Default)]
pub struct Pace {
    /// When, how many bytes until then, and how many files.
    seen: VecDeque<(Instant, u64, u64)>,
}
/// What lies this far back says nothing about now.
const LATELY: Duration = Duration::from_secs(20);
/// Before this much was seen nothing is said.
const ENOUGH: Duration = Duration::from_secs(2);

impl Pace {
    pub fn note(&mut self, at: Instant, bytes: u64, files: u64) {
        // Bytes of another carrier, or nothing for a long time: it begins anew.
        let broken = self.seen.back().is_some_and(|(before, had, _)| {
            bytes < *had || at.saturating_duration_since(*before) > LATELY
        });
        if broken {
            self.seen.clear();
        }
        self.seen.push_back((at, bytes, files));
        while self.seen.len() > 2 && at.saturating_duration_since(self.seen[1].0) > LATELY {
            self.seen.pop_front();
        }
    }
    pub fn rest(&mut self) {
        self.seen.clear();
    }
    /// Bytes and files in a second.
    fn speed(&self) -> Option<(f64, f64)> {
        let ((from, had, files), (to, have, all)) = (self.seen.front()?, self.seen.back()?);
        let time = to.saturating_duration_since(*from);
        if time < ENOUGH {
            return None;
        }
        let time = time.as_secs_f64();
        Some((
            (have - had) as f64 / time,
            all.saturating_sub(*files) as f64 / time,
        ))
    }
    pub fn bytes_a_second(&self) -> u64 {
        self.speed().map_or(0, |(bytes, _)| bytes as u64)
    }
    /// How long the rest takes at this pace. Many small files take their time by their number, and a few large ones by
    /// their size.
    pub fn left(&self, bytes: u64, files: u64) -> Option<Duration> {
        let (speed, done) = self.speed()?;
        let by_size = (speed > 0.0).then(|| bytes as f64 / speed);
        let by_number = (done > 0.0).then(|| files as f64 / done);
        let seconds = match (by_size, by_number) {
            // Few files say little about how fast the next ones come.
            (Some(size), Some(number)) if files > 20 => size.max(number),
            (Some(size), _) => size,
            (None, number) => number?,
        };
        Some(Duration::from_secs_f64(seconds.min(1e7)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_limit_is_shared_and_ends_with_the_work() {
        let way = Way::default();
        way.limit(Limits { up: 1_000, down: 0 });
        let from = Instant::now();
        thread::scope(|all| {
            for _ in 0..2 {
                all.spawn(|| (0..5).for_each(|_| way.pass(true, 20, || false)));
            }
        });
        let took = from.elapsed();
        assert!(took >= Duration::from_millis(195), "{took:?}");
        let from = Instant::now();
        way.pass(false, 1_000_000, || false);
        way.pass(true, 1_000_000, || true);
        assert!(from.elapsed() < Duration::from_millis(150));
        assert_eq!(way.went(), 2_000_200);
    }

    #[test]
    fn the_time_left_follows_from_what_went_lately() {
        let mut pace = Pace::default();
        let start = Instant::now();
        let at = |seconds: u64| start + Duration::from_secs(seconds);
        pace.note(at(0), 0, 0);
        pace.note(at(1), 100, 1);
        assert_eq!((pace.bytes_a_second(), pace.left(100, 1)), (0, None));
        pace.note(at(4), 400, 4);
        assert_eq!(pace.bytes_a_second(), 100);
        assert_eq!(pace.left(1_000, 5), Some(Duration::from_secs(10)));
        assert_eq!(pace.left(1_000, 60), Some(Duration::from_secs(60)));
        // It gets faster, and what was before is forgotten.
        for second in 5..60 {
            pace.note(at(second), 400 + (second - 4) * 1_000, 4);
        }
        assert!((990..=1_000).contains(&pace.bytes_a_second()));
        assert_eq!(pace.left(0, 60), Some(Duration::ZERO));
        // After a long rest nothing is known.
        pace.note(at(200), 100_000, 5);
        assert_eq!(pace.left(10, 1), None);
    }
}
