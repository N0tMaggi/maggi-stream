//! Puts pieces of speech together to phrases. Whole sentences are understood and
//! translated much better than single words.

/// In samples.
pub type Span = (usize, usize);

/// Pieces with a shorter pause in between may share a phrase.
const PAUSE: f64 = 1.2;
/// Longer phrases only when somebody speaks without a pause.
const LONGEST: f64 = 8.0;

/// The pieces of speech that belong together, in order.
pub fn group(speech: &[Span], rate: usize) -> Vec<Vec<Span>> {
    let seconds = |samples: usize| samples as f64 / rate as f64;
    let mut phrases: Vec<Vec<Span>> = Vec::new();
    for &span in speech {
        let fits = phrases.last().and_then(|p| Some((*p.first()?, *p.last()?)));
        match fits {
            Some((first, last))
                if seconds(span.0.saturating_sub(last.1)) < PAUSE
                    && seconds(span.1.saturating_sub(first.0)) < LONGEST =>
            {
                if let Some(phrase) = phrases.last_mut() {
                    phrase.push(span);
                }
            }
            _ => phrases.push(vec![span]),
        }
    }
    phrases
}

/// How much silence has to follow before a phrase cannot grow any more.
pub fn settle(rate: usize) -> usize {
    (PAUSE * rate as f64) as usize
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn groups_by_pause_and_length() {
        let phrases = group(&[(0, 20), (25, 40), (60, 70), (75, 100), (101, 145)], 10);
        assert_eq!(
            phrases,
            [
                vec![(0, 20), (25, 40)],
                vec![(60, 70), (75, 100)],
                vec![(101, 145)]
            ]
        );
        assert!(group(&[], 10).is_empty());
    }

    #[test]
    fn a_long_speech_stays_whole() {
        assert_eq!(group(&[(0, 120)], 10), [vec![(0, 120)]]);
    }
}
