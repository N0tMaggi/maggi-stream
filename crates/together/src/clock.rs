//! Compares the clock of this computer with that of the server.
//!
//! Local times come from a clock that only runs forward, so nothing happens when somebody
//! sets the clock of the computer.

use std::collections::VecDeque;

use maggi_jellyfin::time::TICKS_PER_SECOND;

const KEPT: usize = 8;
/// Clocks of computers drift apart by less than this.
const DRIFT: f64 = 0.0001;
/// More than a measurement can be wrong by itself.
const JUMP: i64 = TICKS_PER_SECOND / 10;

/// One question to the server. All in ticks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sample {
    pub asked: i64,
    pub received: i64,
    pub answered: i64,
    pub arrived: i64,
}

impl Sample {
    /// What the way there and back took.
    fn delay(&self) -> i64 {
        ((self.arrived - self.asked) - (self.answered - self.received)).max(0)
    }

    fn offset(&self) -> i64 {
        ((self.received - self.asked) + (self.answered - self.arrived)) / 2
    }

    /// How wrong it can be by now.
    fn doubt(&self, now: i64) -> f64 {
        self.delay() as f64 + (now - self.arrived) as f64 * DRIFT
    }
}

pub struct Clock {
    samples: VecDeque<Sample>,
    /// Server minus local.
    offset: i64,
}

impl Clock {
    /// `guess` is used until the first measurement.
    pub fn new(guess: i64) -> Self {
        Self {
            samples: VecDeque::new(),
            offset: guess,
        }
    }

    pub fn offset(&self) -> i64 {
        self.offset
    }

    /// Takes the measurement with the shortest way. The longer it took, the less it says.
    pub fn add(&mut self, sample: Sample) {
        let (delay, offset) = (sample.delay(), sample.offset());
        // The server got a new time, or this computer was asleep.
        self.samples
            .retain(|old| (old.offset() - offset).abs() <= (old.delay() + delay) / 2 + JUMP);
        if self.samples.len() == KEPT {
            self.samples.pop_front();
        }
        self.samples.push_back(sample);
        let now = sample.arrived;
        let best = self
            .samples
            .iter()
            .min_by(|a, b| a.doubt(now).total_cmp(&b.doubt(now)));
        self.offset = best.map_or(offset, Sample::offset);
    }

    /// Milliseconds for one way, as the server wants it.
    pub fn ping(&self) -> i64 {
        let best = self.samples.iter().map(Sample::delay).min().unwrap_or(0);
        best / 2 / (TICKS_PER_SECOND / 1000)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MS: i64 = TICKS_PER_SECOND / 1000;

    fn sample(at: i64, there: i64, back: i64, offset: i64) -> Sample {
        let received = at + there * MS + offset;
        Sample {
            asked: at,
            received,
            answered: received + MS,
            arrived: at + (there + 1 + back) * MS,
        }
    }

    #[test]
    fn the_shortest_way_wins() {
        let offset = 5_000 * TICKS_PER_SECOND;
        let mut clock = Clock::new(3);
        assert_eq!(clock.offset(), 3);
        clock.add(sample(0, 10, 200, offset));
        assert_eq!(clock.offset(), offset - 95 * MS);
        clock.add(sample(TICKS_PER_SECOND, 10, 10, offset));
        clock.add(sample(2 * TICKS_PER_SECOND, 300, 20, offset));
        assert_eq!(clock.offset(), offset);
        assert_eq!(clock.ping(), 10);
    }

    #[test]
    fn a_clock_that_was_set_replaces_all_before() {
        let mut clock = Clock::new(0);
        clock.add(sample(0, 5, 5, 0));
        clock.add(sample(TICKS_PER_SECOND, 50, 60, 9 * TICKS_PER_SECOND));
        assert_eq!(clock.offset(), 9 * TICKS_PER_SECOND - 5 * MS);
    }

    #[test]
    fn old_measurements_lose_their_weight() {
        let mut clock = Clock::new(0);
        clock.add(sample(0, 10, 10, 0));
        // 10 minutes later the clocks are 30 ms apart.
        clock.add(sample(600 * TICKS_PER_SECOND, 12, 12, 30 * MS));
        assert_eq!(clock.offset(), 30 * MS);
    }
}
