//! Times, sizes and names as they are shown.

use maggi_jellyfin::{ItemKind, MediaItem};
use maggi_mpv::enhance::Size;

use crate::text::Text;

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

/// Cuts a name so that there is room for what stands beside it.
pub fn short_name(name: &str) -> String {
    const LONGEST: usize = 32;
    match name.char_indices().nth(LONGEST) {
        Some((end, _)) => format!("{}…", name[..end].trim_end()),
        None => name.to_owned(),
    }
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

/// `1080p` or `4K`, by the same rule as `resolutionName` in `packages/core`.
pub fn resolution(size: Size) -> String {
    let lines = f64::from(size.height).max(f64::from(size.width) * 9.0 / 16.0);
    // Cinema 4K is 4096 pixels wide.
    if lines > 2130.0 && lines <= 2304.0 {
        return "4K".to_owned();
    }
    let usual = [480.0, 576.0, 720.0, 1080.0, 1440.0, 4320.0]
        .into_iter()
        .find(|name| (lines - name).abs() <= name * 0.01);
    match usual {
        Some(4320.0) => "8K".to_owned(),
        _ => format!("{}p", usual.unwrap_or(lines).round()),
    }
}

pub fn bitrate(bits_per_second: u64, text: &Text) -> String {
    let rate = number(bits_per_second as f64 / 1e6, 1, text.decimal_separator);
    format!("{rate} {}", text.megabits)
}

/// `12.3 GB`, or `640 MB` below one gigabyte.
pub fn size(bytes: u64, text: &Text) -> String {
    let megabytes = bytes as f64 / f64::from(1 << 20);
    let (value, decimals, unit) = if megabytes < 1024.0 {
        (megabytes, 0, "MB")
    } else {
        (megabytes / 1024.0, 1, "GB")
    };
    format!("{} {unit}", number(value, decimals, text.decimal_separator))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::Language;

    #[test]
    fn sizes() {
        let german = Language::German.text();
        assert_eq!(size(640 << 20, german), "640 MB");
        assert_eq!(size(20 << 30, german), "20 GB");
        assert_eq!(size((20 << 30) + (512 << 20), german), "20,5 GB");
    }

    #[test]
    fn long_names_are_cut() {
        assert_eq!(short_name("Mia"), "Mia");
        assert_eq!(short_name(&"ß".repeat(32)), "ß".repeat(32));
        assert_eq!(short_name(&"ß".repeat(33)), format!("{}…", "ß".repeat(32)));
    }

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
    fn resolutions_have_their_usual_names() {
        for (width, height, name) in [
            (1920, 1080, "1080p"),
            (1920, 800, "1080p"),
            (1440, 1080, "1080p"),
            (1916, 1072, "1080p"),
            (1280, 534, "720p"),
            (1024, 576, "576p"),
            (853, 480, "480p"),
            (2560, 1440, "1440p"),
            (3840, 1607, "4K"),
            (4096, 1716, "4K"),
            (7680, 4320, "8K"),
            (1725, 970, "970p"),
        ] {
            assert_eq!(resolution(Size { width, height }), name);
        }
    }

    #[test]
    fn numbers_have_no_trailing_zeros() {
        assert_eq!(number(1.0, 2, '.'), "1");
        assert_eq!(number(1.25, 2, ','), "1,25");
        assert_eq!(number(-0.001, 2, '.'), "0");
        assert_eq!(number(100.0, 0, '.'), "100");
        assert_eq!(bitrate(2_500_000, Language::German.text()), "2,5 Mbit/s");
        assert_eq!(bitrate(2_500_000, Language::English.text()), "2.5 Mbps");
    }
}
