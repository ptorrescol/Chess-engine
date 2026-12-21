//! Deciding how long to think about a move.
//!
//! There are two limits. The soft one is what we would like to spend:
//! once it has passed, no new depth is started. The hard one is checked
//! during the search and stops it on the spot, because the next depth
//! can turn out much slower than expected.

use std::time::{Duration, Instant};

/// Time kept back for the delay between the engine printing its move and
/// the GUI stopping the clock. Losing a few milliseconds of thinking
/// costs nothing compared with losing the game on time.
const OVERHEAD: Duration = Duration::from_millis(10);

/// The last part of the clock, which is never planned for thinking. Even
/// an instant move costs a little time, so in a long game without
/// increment this is what the final moves are played on.
const RESERVE: Duration = Duration::from_millis(100);

/// How many more moves we pretend the game will last. The time left is
/// divided by this again on every move, so it shrinks but never runs out.
const MOVES_TO_GO: u32 = 30;

/// How long one move may take, counted from `start`.
#[derive(Debug, Clone, Copy)]
pub struct TimeBudget {
    start: Instant,
    soft: Duration,
    hard: Duration,
}

impl TimeBudget {
    /// A fixed time for this move. Nothing is gained by finishing early,
    /// so both limits are the same.
    pub fn move_time(start: Instant, time: Duration) -> TimeBudget {
        let limit = without_overhead(time);
        TimeBudget { start, soft: limit, hard: limit }
    }

    /// A share of the time left on our clock plus most of the increment.
    /// A slow depth may take up to three times that, but never more than
    /// half the clock.
    ///
    /// Once only the reserve is left, thinking is paid for by the
    /// increment alone. Without one the engine moves almost instantly.
    pub fn from_clock(start: Instant, left: Duration, increment: Duration) -> TimeBudget {
        let usable = left.saturating_sub(RESERVE);
        let target = usable / MOVES_TO_GO + increment * 3 / 4;
        let hard = (target * 3)
            .min((usable + increment) / 2)
            .min(without_overhead(left) / 2);
        TimeBudget { start, soft: target.min(hard), hard }
    }

    pub fn elapsed(&self) -> Duration {
        self.start.elapsed()
    }

    /// The search has to stop now.
    pub fn out_of_time(&self) -> bool {
        self.elapsed() >= self.hard
    }

    /// Whether to start another depth, given how long the last one took.
    pub fn allows_next_depth(&self, last_depth: Duration) -> bool {
        let elapsed = self.elapsed();
        if elapsed >= self.soft {
            return false;
        }
        // With a fixed move time, unused time is lost anyway: try.
        if self.soft == self.hard {
            return true;
        }
        // The next depth nearly always takes at least twice as long as
        // the last. If even that doesn't fit, save the time for later.
        elapsed + last_depth * 2 < self.hard
    }
}

/// `time` minus the overhead, or half of it when there is hardly any
/// time left.
fn without_overhead(time: Duration) -> Duration {
    time - OVERHEAD.min(time / 2)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    #[test]
    fn move_time_keeps_a_margin() {
        let now = Instant::now();
        assert_eq!(TimeBudget::move_time(now, ms(50)).hard, ms(40));
        assert_eq!(TimeBudget::move_time(now, ms(4)).hard, ms(2));
        assert_eq!(TimeBudget::move_time(now, ms(0)).hard, ms(0));
    }

    #[test]
    fn clock_share() {
        let b = TimeBudget::from_clock(Instant::now(), ms(3_100), ms(0));
        assert_eq!(b.soft, ms(100));
        assert_eq!(b.hard, ms(300));
        let b = TimeBudget::from_clock(Instant::now(), ms(3_100), ms(100));
        assert_eq!(b.soft, ms(175));
    }

    #[test]
    fn never_plans_past_the_clock() {
        for left in [0, 1, 5, 10, 20, 100, 1_000, 60_000] {
            for inc in [0, 10, 1_000, 10_000] {
                let b = TimeBudget::from_clock(Instant::now(), ms(left), ms(inc));
                assert!(b.soft <= b.hard, "{left}+{inc}");
                assert!(b.hard <= ms(left) / 2, "{left}+{inc}");
            }
        }
    }

    #[test]
    fn clock_lasts_a_long_game() {
        // The worst case: every move uses its hard limit and loses
        // another millisecond on the way to the GUI.
        for start in [1_000, 3_000, 15_000, 60_000] {
            let mut left = ms(start);
            for mv in 1..=120 {
                let b = TimeBudget::from_clock(Instant::now(), left, ms(0));
                let spent = b.hard + ms(1);
                assert!(spent < left, "{start} ms: lost on time at move {mv}");
                left -= spent;
            }
        }
    }

    #[test]
    fn stops_between_depths() {
        let b = TimeBudget::from_clock(Instant::now(), ms(600_000), ms(0));
        assert!(b.allows_next_depth(ms(10)));
        // The hard limit is a minute, so a 40 second depth is the last.
        assert!(!b.allows_next_depth(ms(40_000)));
        let empty = TimeBudget::from_clock(Instant::now(), ms(0), ms(0));
        assert!(!empty.allows_next_depth(ms(0)));
        assert!(empty.out_of_time());
    }
}
