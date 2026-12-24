/// Two stretches closer than this belong together.
const JOIN: f64 = 0.05;

/// Which parts of the film are done, as sorted stretches that do not touch.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Progress(Vec<(f64, f64)>);

impl Progress {
    pub fn new(stretches: &[(f64, f64)]) -> Self {
        let mut progress = Self::default();
        for &(from, to) in stretches {
            progress.add(from, to);
        }
        progress
    }

    pub fn stretches(&self) -> &[(f64, f64)] {
        &self.0
    }

    pub fn add(&mut self, mut from: f64, mut to: f64) {
        if !(from.is_finite() && to.is_finite() && from < to) {
            return;
        }
        self.0.retain(|&(start, end)| {
            let apart = end + JOIN < from || to + JOIN < start;
            if !apart {
                from = from.min(start);
                to = to.max(end);
            }
            apart
        });
        let place = self.0.partition_point(|&(start, _)| start < from);
        self.0.insert(place, (from, to));
    }

    /// The first moment from `position` on that is not done.
    pub fn next_gap(&self, position: f64) -> f64 {
        self.0
            .iter()
            .find(|&&(from, to)| from <= position + JOIN && position < to)
            .map_or(position, |&(_, to)| to)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn joins_what_touches() {
        let mut progress = Progress::new(&[(10.0, 20.0), (40.0, 50.0)]);
        progress.add(0.0, 5.0);
        assert_eq!(
            progress.stretches(),
            [(0.0, 5.0), (10.0, 20.0), (40.0, 50.0)]
        );
        progress.add(19.0, 40.01);
        assert_eq!(progress.stretches(), [(0.0, 5.0), (10.0, 50.0)]);
        progress.add(0.0, 60.0);
        assert_eq!(progress.stretches(), [(0.0, 60.0)]);
    }

    #[test]
    fn ignores_nonsense() {
        let progress = Progress::new(&[(5.0, 5.0), (9.0, 3.0), (f64::NAN, 4.0)]);
        assert!(progress.stretches().is_empty());
    }

    #[test]
    fn finds_the_next_gap() {
        let progress = Progress::new(&[(10.0, 20.0), (30.0, 40.0)]);
        assert_eq!(progress.next_gap(0.0), 0.0);
        assert_eq!(progress.next_gap(10.0), 20.0);
        assert_eq!(progress.next_gap(15.0), 20.0);
        assert_eq!(progress.next_gap(20.0), 20.0);
        assert_eq!(progress.next_gap(39.0), 40.0);
    }
}
