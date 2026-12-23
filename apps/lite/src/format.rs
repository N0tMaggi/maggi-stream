//! Times, sizes and names as they are shown.

use maggi_jellyfin::{ItemKind, MediaItem};

/// `1:02:03`, or `2:03` below an hour.
pub fn time(seconds: f64) -> String {
    let total = seconds.max(0.0) as u64;
    let (hours, minutes, rest) = (total / 3600, total % 3600 / 60, total % 60);
    if hours > 0 {
        format!("{hours}:{minutes:02}:{rest:02}")
    } else {
        format!("{minutes}:{rest:02}")
    }
}

/// `2 h 14 min`.
pub fn runtime(seconds: f64) -> String {
    let minutes = (seconds / 60.0).round().max(1.0) as u64;
    match (minutes / 60, minutes % 60) {
        (0, minutes) => format!("{minutes} min"),
        (hours, 0) => format!("{hours} h"),
        (hours, minutes) => format!("{hours} h {minutes} min"),
    }
}

/// `S2 E5`, in German `S2 F5`, or nothing for anything that is not an episode.
pub fn episode_code(item: &MediaItem, letter: char) -> String {
    match (item.kind, item.season_number, item.episode_number) {
        (ItemKind::Episode, Some(season), Some(episode)) => format!("S{season} {letter}{episode}"),
        (ItemKind::Episode, None, Some(episode)) => format!("{letter}{episode}"),
        _ => String::new(),
    }
}

/// `S2 E5 Title`, or just the title.
pub fn full_title(item: &MediaItem, letter: char) -> String {
    format!("{} {}", episode_code(item, letter), item.title)
        .trim_start()
        .to_owned()
}

/// At most `decimals` places, without trailing zeros.
pub fn number(value: f64, decimals: usize, separator: char) -> String {
    let text = format!("{value:.decimals$}");
    let text = if text.contains('.') {
        text.trim_end_matches('0').trim_end_matches('.')
    } else {
        &text
    };
    let text = if text == "-0" { "0" } else { text };
    text.replace('.', &separator.to_string())
}

pub fn bitrate(bits_per_second: u64, separator: char) -> String {
    let rate = number(bits_per_second as f64 / 1e6, 1, separator);
    format!("{rate} Mbit/s")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times() {
        assert_eq!(time(0.0), "0:00");
        assert_eq!(time(-3.0), "0:00");
        assert_eq!(time(f64::NAN), "0:00");
        assert_eq!(time(123.9), "2:03");
        assert_eq!(time(3723.0), "1:02:03");
        assert_eq!(runtime(20.0), "1 min");
        assert_eq!(runtime(3600.0), "1 h");
        assert_eq!(runtime(8040.0), "2 h 14 min");
    }

    #[test]
    fn numbers_have_no_trailing_zeros() {
        assert_eq!(number(1.0, 2, '.'), "1");
        assert_eq!(number(1.25, 2, ','), "1,25");
        assert_eq!(number(-0.001, 2, '.'), "0");
        assert_eq!(number(100.0, 0, '.'), "100");
        assert_eq!(bitrate(2_500_000, ','), "2,5 Mbit/s");
    }
}
