//! Keeps a playing film in step: slightly faster or slower for small differences, a jump for
//! large ones.

use std::collections::VecDeque;

/// Differences below this cannot be noticed between two rooms.
const IGNORED: f64 = 0.04;
/// Once it corrects, it goes on until here, so that it does not start again at once.
const DONE: f64 = 0.015;
const MAX_CHANGE: f64 = 0.05;
/// The speed is set in steps, so that it does not change with every measurement.
const STEP: f64 = 0.005;
/// A difference shall be gone after about this many seconds.
const CATCH_UP: f64 = 2.5;
/// Catching up with 5 % would take too long.
const JUMP: f64 = 2.0;
/// Positions from a player are sometimes odd, the middle one of a few is not.
const SAMPLES: usize = 5;
const FIRST_PAUSE: f64 = 3.0;
const LONGEST_PAUSE: f64 = 60.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Step {
    Rate(f64),
    /// Jump to where the group is.
    Jump,
}

#[derive(Default)]
pub struct Drift {
    samples: VecDeque<f64>,
    correcting: bool,
    /// Jumps are rarer when they do not help.
    next_jump: f64,
    pause: f64,
}

impl Drift {
    /// Forgets what was measured, after the film was moved.
    pub fn reset(&mut self) {
        self.samples.clear();
        self.correcting = false;
    }

    /// `behind` is how many seconds the film is behind the group, `now` any clock in seconds.
    pub fn add(&mut self, now: f64, behind: f64) -> Option<Step> {
        if !behind.is_finite() {
            return None;
        }
        if self.samples.len() == SAMPLES {
            self.samples.pop_front();
        }
        self.samples.push_back(behind);
        let middle = self.middle()?;
        if middle.abs() > JUMP && now >= self.next_jump {
            self.pause = (self.pause * 2.0).clamp(FIRST_PAUSE, LONGEST_PAUSE);
            self.next_jump = now + self.pause;
            self.reset();
            return Some(Step::Jump);
        }
        if middle.abs() < JUMP / 2.0 && now > self.next_jump + LONGEST_PAUSE {
            self.pause = 0.0;
        }
        self.correcting = middle.abs() > if self.correcting { DONE } else { IGNORED };
        if !self.correcting {
            return Some(Step::Rate(1.0));
        }
        let change = (middle / CATCH_UP).clamp(-MAX_CHANGE, MAX_CHANGE);
        let steps = (change / STEP).round();
        // Never so slow that it would not arrive.
        let steps = if steps == 0.0 { middle.signum() } else { steps };
        Some(Step::Rate(1.0 + steps * STEP))
    }

    /// The difference, as soon as there are enough measurements.
    pub fn middle(&self) -> Option<f64> {
        if self.samples.len() < SAMPLES {
            return None;
        }
        let mut sorted: Vec<f64> = self.samples.iter().copied().collect();
        sorted.sort_by(f64::total_cmp);
        sorted.get(SAMPLES / 2).copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Plays for `seconds` and returns the difference at the end and how often the speed changed.
    fn run(mut behind: f64, seconds: f64, noise: impl Fn(u32) -> f64) -> (f64, u32) {
        let (mut drift, mut rate, mut changes) = (Drift::default(), 1.0, 0);
        for tick in 0..(seconds * 4.0) as u32 {
            behind -= (rate - 1.0) * 0.25;
            match drift.add(f64::from(tick) * 0.25, behind + noise(tick)) {
                Some(Step::Rate(new)) => {
                    assert!((0.95..=1.05).contains(&new), "{new}");
                    changes += u32::from(new != rate);
                    rate = new;
                }
                Some(Step::Jump) => panic!("jumped at {behind}"),
                None => {}
            }
        }
        (behind, changes)
    }

    #[test]
    fn catches_up_and_slows_down() {
        for start in [0.06, 0.5, 1.9, -0.06, -0.5, -1.9] {
            let (left, _) = run(start, 60.0, |_| 0.0);
            assert!(left.abs() < 0.03, "{start} became {left}");
        }
    }

    #[test]
    fn leaves_small_differences_alone() {
        assert_eq!(run(0.035, 60.0, |_| 0.0), (0.035, 0));
        // A frame more or less in every measurement.
        let jitter = |tick| if tick % 2 == 0 { 0.02 } else { -0.02 };
        assert_eq!(run(0.01, 60.0, jitter).1, 0);
    }

    #[test]
    fn single_odd_values_are_noise() {
        let odd = |tick| if tick % 5 == 3 { 30.0 } else { 0.0 };
        assert_eq!(run(0.0, 60.0, odd), (0.0, 0));
    }

    #[test]
    fn jumps_are_rare_when_they_do_not_help() {
        let mut drift = Drift::default();
        let jumps = (0..4 * 600)
            .filter(|tick| drift.add(f64::from(*tick) * 0.25, 5.0) == Some(Step::Jump))
            .count();
        assert!((3..=15).contains(&jumps), "{jumps}");
    }
}
