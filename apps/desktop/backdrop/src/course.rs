//! When a picture is looked at, when it is shown, and when it must not be. It is told the time, so that its tests need
//! not wait. The numbers are the page's (`modules/meet/client/call/background.ts`).

use crate::{
    budget::{Budget, Rate},
    picture::Picture,
};
use std::time::Duration;

/// A mask older than this says nothing about where the person is now.
const OLD: Duration = Duration::from_millis(350);
/// This many answers in a row that came too late end it.
const LATE: u32 = 3;
/// How long the network may take to be there, and how long for one answer.
const BEGIN: Duration = Duration::from_secs(30);
const ANSWER: Duration = Duration::from_secs(5);
/// Pictures come a little early or late.
const SLACK: Duration = Duration::from_millis(2);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Show {
    /// The person, before what they chose.
    Person,
    /// Nothing but a dark ground: it is not known where the person is, and their room must not be seen.
    Ground,
}

pub struct Course {
    budget: Budget,
    began: Duration,
    ready: bool,
    /// When the picture was taken that the network looks at now.
    asked: Option<Duration>,
    /// When the picture was taken that the mask belongs to.
    masked: Option<Duration>,
    next_mask: Duration,
    next_picture: Duration,
    late: u32,
    failed: bool,
}

/// When the next one is due. A fraction is carried on, and what was missed in a pause is not made up for.
fn due(last: Duration, now: Duration, each: Duration) -> Duration {
    let from = if now.saturating_sub(last) > each {
        now
    } else {
        last
    };
    from + each
}

impl Course {
    pub fn new(cores: usize, now: Duration) -> Self {
        Self {
            budget: Budget::new(cores),
            began: now,
            ready: false,
            asked: None,
            masked: None,
            next_mask: now,
            next_picture: now,
            late: 0,
            failed: false,
        }
    }

    pub fn rate(&self) -> Rate {
        self.budget.rate()
    }
    pub fn failed(&self) -> bool {
        self.failed
    }
    pub fn fail(&mut self) {
        self.failed = true;
    }
    /// The network can be asked from now on.
    pub fn ready(&mut self) {
        self.ready = true;
    }

    /// How large a picture of this size is sent.
    pub fn size(&self, (width, height): (usize, usize)) -> (usize, usize) {
        let (long, most) = (width.max(height), self.rate().width);
        let made = |side: usize| {
            let side = if long > most {
                side * most / long
            } else {
                side
            };
            side.max(2)
        };
        Picture::even((made(width), made(height)))
    }

    /// Whether the network is to look at the picture that came now. It looks at one at a time.
    pub fn look(&mut self, now: Duration) -> bool {
        let look = self.ready && !self.failed && self.asked.is_none();
        if !look || now + SLACK < self.next_mask {
            return false;
        }
        self.next_mask = due(
            self.next_mask,
            now,
            Duration::from_secs(1) / self.rate().masks,
        );
        self.asked = Some(now);
        true
    }

    /// The network answered. Says whether the answer may be used.
    pub fn answered(&mut self, now: Duration) -> bool {
        let Some(asked) = self.asked.take() else {
            return false;
        };
        let took = now.saturating_sub(asked);
        self.budget.observe(took);
        if took > OLD {
            self.late += 1;
            self.failed |= self.late >= LATE;
            return false;
        }
        self.late = 0;
        self.masked = Some(asked);
        true
    }

    /// What becomes of the picture that came now, or nothing where it is one too many.
    pub fn show(&mut self, now: Duration) -> Option<Show> {
        if now + SLACK < self.next_picture {
            return None;
        }
        let each = Duration::from_secs(1) / self.rate().pictures;
        self.next_picture = due(self.next_picture, now, each);
        let masked = self
            .masked
            .is_some_and(|masked| now.saturating_sub(masked) <= OLD);
        Some(if masked && !self.failed {
            Show::Person
        } else {
            Show::Ground
        })
    }

    /// Gives up on a network that does not answer. Asked now and then, also when no picture comes.
    pub fn watch(&mut self, now: Duration) {
        let overdue = match self.asked {
            Some(asked) => now.saturating_sub(asked) > ANSWER,
            None => !self.ready && now.saturating_sub(self.began) > BEGIN,
        };
        self.failed |= overdue;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(milliseconds: u64) -> Duration {
        Duration::from_millis(milliseconds)
    }
    fn ready() -> Course {
        let mut course = Course::new(8, ms(0));
        course.ready();
        course
    }

    #[test]
    fn nothing_is_shown_before_the_first_mask() {
        let mut course = Course::new(8, ms(0));
        assert!(!course.look(ms(0)), "there is no network yet");
        assert_eq!(course.show(ms(0)), Some(Show::Ground));
        course.ready();
        assert!(course.look(ms(33)));
        assert_eq!(course.show(ms(33)), Some(Show::Ground));
        assert!(course.answered(ms(60)));
        assert_eq!(course.show(ms(66)), Some(Show::Person));
    }

    #[test]
    fn a_mask_that_grew_old_hides_the_room_again() {
        let mut course = ready();
        assert!(course.look(ms(0)) && course.answered(ms(10)));
        // The network has the next one, and does not answer.
        assert!(course.look(ms(100)));
        assert_eq!(course.show(ms(350)), Some(Show::Person));
        assert_eq!(course.show(ms(384)), Some(Show::Ground));
        assert!(course.answered(ms(400)));
        assert_eq!(
            course.show(ms(420)),
            Some(Show::Person),
            "it counts from the picture at 100"
        );
        assert_eq!(course.show(ms(454)), Some(Show::Ground));
    }

    #[test]
    fn it_looks_at_one_picture_at_a_time_and_at_fifteen_a_second() {
        let mut course = ready();
        let mut looked = 0;
        for picture in 0..300 {
            let now = Duration::from_secs(1) * picture / 30;
            if course.look(now) {
                looked += 1;
                assert!(!course.look(now), "it still looks at one");
                course.answered(now + ms(5));
            }
        }
        assert_eq!(looked, 150);
    }

    #[test]
    fn pictures_beyond_the_rate_are_left_out() {
        let mut course = Course::new(4, ms(0));
        let shown = (0..600).filter(|at| course.show(Duration::from_secs(1) * *at / 60).is_some());
        // Ten seconds at 25 a second.
        assert!((248..=252).contains(&shown.count()));
        // After a pause it goes on, and makes up for nothing.
        assert!(course.show(ms(20_000)).is_some());
        assert!(course.show(ms(20_010)).is_none());
    }

    #[test]
    fn three_late_answers_end_it() {
        let mut course = ready();
        for begun in [0, 1000, 2000] {
            assert!(!course.failed());
            assert!(course.look(ms(begun)));
            assert!(
                !course.answered(ms(begun + 351)),
                "a late answer is not used"
            );
        }
        assert!(course.failed());
        assert!(!course.look(ms(4000)), "nothing is asked any more");
        assert_eq!(course.show(ms(4000)), Some(Show::Ground));
    }

    #[test]
    fn a_network_that_never_answers_is_given_up() {
        let mut course = Course::new(8, ms(0));
        course.watch(ms(30_000));
        assert!(!course.failed());
        course.watch(ms(30_001));
        assert!(course.failed(), "it never came");

        let mut course = ready();
        course.watch(ms(60_000));
        assert!(!course.failed(), "it is there and was not asked");
        assert!(course.look(ms(60_000)));
        course.watch(ms(65_000));
        assert!(!course.failed());
        course.watch(ms(65_001));
        assert!(course.failed(), "it does not answer");
    }

    #[test]
    fn a_slow_computer_sends_smaller_pictures() {
        let mut course = ready();
        assert_eq!(course.size((1280, 720)), (1280, 720));
        assert_eq!(course.size((720, 1280)), (720, 1280));
        assert_eq!(course.size((1920, 1080)), (1280, 720));
        for begun in [0, 1000, 2000] {
            course.look(ms(begun));
            course.answered(ms(begun + 100));
        }
        assert_eq!(course.size((1280, 720)), (960, 540));
        assert_eq!(course.size((640, 480)), (640, 480));
    }
}
