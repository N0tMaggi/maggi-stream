//! Turns what was said in a phrase into subtitles that can be read.

use std::fmt::Write;

use serde::{Deserialize, Serialize};

/// Two lines of the usual 42 characters.
const LONGEST: usize = 84;
const LINE: usize = 42;
/// A sentence from this length on gets a subtitle of its own.
const WORTH_ITS_OWN: usize = 24;
/// Seconds a subtitle stays at least, if the next one leaves room.
const SHORTEST: f64 = 1.2;
/// Seconds a subtitle stays after the last word.
const LINGER: f64 = 0.4;
/// Nobody speaks faster. Such a text was made up from noise.
const MOST_PER_SECOND: f64 = 45.0;

/// One subtitle. Times in seconds.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Cue {
    pub from: f64,
    pub to: f64,
    pub text: String,
}

/// `speech` are the stretches in which somebody speaks, in order.
pub fn cues(text: &str, speech: &[(f64, f64)]) -> Vec<Cue> {
    let text = clean(text);
    let spoken: f64 = speech.iter().map(|(from, to)| to - from).sum();
    let length = text.chars().count();
    if !text.chars().any(char::is_alphanumeric) || length as f64 > spoken * MOST_PER_SECOND {
        return Vec::new();
    }
    // The model gives no times, so the text is spread evenly over the speech.
    let time = |characters: usize| at(speech, spoken * characters as f64 / length as f64);
    let mut done = 0;
    let mut cues: Vec<Cue> = Vec::new();
    for part in parts(&text) {
        let characters = part.chars().count();
        let from = time(done);
        done += characters;
        let to = time(done);
        done += 1;
        cues.push(Cue {
            from,
            to,
            text: wrap(&part),
        });
    }
    for index in 0..cues.len() {
        let next = cues.get(index + 1).map_or(f64::INFINITY, |next| next.from);
        let cue = &mut cues[index];
        cue.to = (cue.to + LINGER).max(cue.from + SHORTEST).min(next);
    }
    cues
}

/// No line breaks and nothing the player takes for formatting.
fn clean(text: &str) -> String {
    let plain: String = text
        .chars()
        .map(|c| match c {
            '<' | '>' | '{' | '}' | '\\' => ' ',
            c if c.is_control() => ' ',
            c => c,
        })
        .collect();
    plain.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The moment after `seconds` of speech.
fn at(speech: &[(f64, f64)], mut seconds: f64) -> f64 {
    for &(from, to) in speech {
        if seconds <= to - from {
            return from + seconds;
        }
        seconds -= to - from;
    }
    speech.last().map_or(0.0, |&(_, to)| to)
}

/// Breaks after sentences, otherwise where the text gets too long.
fn parts(text: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut part = String::new();
    for word in text.split(' ') {
        let length = part.chars().count();
        if length > 0 && length + 1 + word.chars().count() > LONGEST {
            // After a comma rather than in the middle of a clause.
            let rest = match part.rfind([',', ';', ':']) {
                Some(comma) if part[..comma].chars().count() >= WORTH_ITS_OWN => {
                    part.split_off(comma + 1).trim_start().to_owned()
                }
                _ => String::new(),
            };
            parts.push(std::mem::replace(&mut part, rest));
        }
        if !part.is_empty() {
            part.push(' ');
        }
        part.push_str(word);
        if word.ends_with(['.', '!', '?', '…']) && part.chars().count() >= WORTH_ITS_OWN {
            parts.push(std::mem::take(&mut part));
        }
    }
    if !part.is_empty() {
        parts.push(part);
    }
    parts
}

/// Two lines of about the same length when one is not enough.
fn wrap(text: &str) -> String {
    let length = text.chars().count();
    if length <= LINE {
        return text.to_owned();
    }
    let middle = text
        .char_indices()
        .enumerate()
        .filter(|(_, (_, c))| *c == ' ')
        .min_by_key(|(place, _)| place.abs_diff(length / 2))
        .map(|(_, (byte, _))| byte);
    middle.map_or_else(
        || text.to_owned(),
        |byte| format!("{}\n{}", &text[..byte], &text[byte + 1..]),
    )
}

/// The format every player reads. `cues` have to be in order.
pub fn srt(cues: &[Cue]) -> String {
    let mut file = String::new();
    for (index, cue) in cues.iter().enumerate() {
        let _ = write!(
            file,
            "{}\n{} --> {}\n{}\n\n",
            index + 1,
            stamp(cue.from),
            stamp(cue.to),
            cue.text
        );
    }
    file
}

fn stamp(seconds: f64) -> String {
    let millis = (seconds.max(0.0) * 1000.0).round() as u64;
    let (hours, minutes) = (millis / 3_600_000, millis / 60_000 % 60);
    format!(
        "{hours:02}:{minutes:02}:{:02},{:03}",
        millis / 1000 % 60,
        millis % 1000
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_short_sentence_is_one_cue_that_stays_long_enough() {
        let cues = cues("Weißt du?", &[(10.0, 10.5)]);
        assert_eq!(cues.len(), 1);
        assert_eq!((cues[0].from, cues[0].to), (10.0, 11.2));
        assert_eq!(cues[0].text, "Weißt du?");
    }

    #[test]
    fn long_speech_is_split_and_stays_in_order() {
        let text = "Schau, Celia, wir müssen unseren Leidenschaften folgen. Du hast deine Robotik, \
                    und ich will einfach nur im Weltraum großartig sein, auch wenn das für dich \
                    vollkommen verrückt klingen mag.";
        let cues = cues(text, &[(1.0, 5.0), (7.0, 12.0)]);
        assert!(cues.len() >= 3);
        assert!(cues[0].text.starts_with("Schau"));
        let words: Vec<_> = cues
            .iter()
            .flat_map(|c| c.text.split_whitespace())
            .collect();
        assert_eq!(words, text.split_whitespace().collect::<Vec<_>>());
        for pair in cues.windows(2) {
            assert!(pair[0].from < pair[0].to && pair[0].to <= pair[1].from + 1e-9);
        }
        for line in cues.iter().flat_map(|c| c.text.lines()) {
            assert!(line.chars().count() <= 60, "{line}");
        }
        assert!(cues.iter().all(|c| c.text.lines().count() <= 2));
        assert_eq!(cues.last().unwrap().to, 12.4);
    }

    #[test]
    fn noise_and_formatting_disappear() {
        assert!(cues(" ... ", &[(0.0, 2.0)]).is_empty());
        assert!(cues("", &[(0.0, 2.0)]).is_empty());
        assert!(cues("text without any speech", &[]).is_empty());
        assert!(cues(&"viel zu viel Text ".repeat(9), &[(0.0, 1.0)]).is_empty());
        let cues = cues("{\\pos(1,1)}<b>Hallo</b>\r\nWelt", &[(0.0, 3.0)]);
        assert!(!cues[0].text.contains(['<', '{', '\\', '\r']));
    }

    #[test]
    fn writes_srt() {
        let cue = Cue {
            from: 3725.0425,
            to: 3726.5,
            text: "Ja.\nNein.".into(),
        };
        assert_eq!(
            srt(&[cue]),
            "1\n01:02:05,043 --> 01:02:06,500\nJa.\nNein.\n\n"
        );
    }
}
