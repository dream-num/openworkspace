//! How much work an effect may be on this computer: fewer masks, fewer pictures and smaller ones where it is slow
//! (`modules/meet/client/call/background-budget.ts`).

use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rate {
    /// How many of each there are in a second.
    pub masks: u32,
    pub pictures: u32,
    /// How long the longer side of a picture may be.
    pub width: usize,
}

const RATES: [Rate; 3] = [
    Rate {
        masks: 15,
        pictures: 30,
        width: 1280,
    },
    Rate {
        masks: 10,
        pictures: 25,
        width: 960,
    },
    Rate {
        masks: 6,
        pictures: 15,
        width: 640,
    },
];

pub struct Budget {
    least: usize,
    level: usize,
    slow: u32,
    fast: u32,
}
impl Budget {
    pub fn new(cores: usize) -> Self {
        let least = usize::from(cores <= 4);
        Self {
            least,
            level: least,
            slow: 0,
            fast: 0,
        }
    }

    pub fn rate(&self) -> Rate {
        RATES[self.level]
    }

    /// Hears how long a mask took. Three slow ones make it less, and thirty fast ones more again.
    pub fn observe(&mut self, took: Duration) {
        let each = Duration::from_secs(1) / self.rate().masks;
        self.slow = if took > each { self.slow + 1 } else { 0 };
        self.fast = if took < each.mul_f32(0.45) {
            self.fast + 1
        } else {
            0
        };
        let level = match (self.slow, self.fast) {
            (3.., _) => (self.level + 1).min(RATES.len() - 1),
            (_, 30..) => self.level.saturating_sub(1).max(self.least),
            _ => return,
        };
        (self.level, self.slow, self.fast) = (level, 0, 0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn after(budget: &mut Budget, times: u32, took: u64) -> Rate {
        for _ in 0..times {
            budget.observe(Duration::from_millis(took));
        }
        budget.rate()
    }

    /// The same as `background-budget.test.ts`.
    #[test]
    fn a_slow_computer_gets_less_and_a_fast_one_more_again() {
        let mut budget = Budget::new(8);
        assert_eq!(after(&mut budget, 2, 120).width, 1280);
        assert_eq!(after(&mut budget, 1, 10).width, 1280);
        assert_eq!(after(&mut budget, 3, 120).width, 960);
        assert_eq!(after(&mut budget, 3, 120).width, 640);
        assert_eq!(after(&mut budget, 29, 20).width, 640);
        assert_eq!(after(&mut budget, 1, 20).width, 960);
        assert_eq!(after(&mut budget, 30, 20).width, 1280);
        assert_eq!(after(&mut budget, 90, 5).width, 1280);
    }

    #[test]
    fn a_computer_with_few_cores_never_gets_the_most() {
        let mut budget = Budget::new(4);
        assert_eq!(budget.rate().pictures, 25);
        assert_eq!(after(&mut budget, 3, 150).pictures, 15);
        assert_eq!(after(&mut budget, 90, 5).width, 960);
    }
}
