//! Times as Jellyfin writes them, in ticks: 10,000,000 per second since 1970, UTC.

pub const TICKS_PER_SECOND: i64 = 10_000_000;
const SECONDS_PER_DAY: i64 = 86_400;

/// Reads `2027-01-01T12:00:00.1234567Z`. Takes any number of decimals and an offset such as
/// `+01:00`, which a proxy or another version may write.
pub fn parse_utc(text: &str) -> Option<i64> {
    let (date, rest) = text.trim().split_once(['T', ' '])?;
    let mut date = date.splitn(3, '-').map(number);
    let (year, month, day) = (date.next()??, date.next()??, date.next()??);
    let zone_at = rest.find(['Z', 'z', '+', '-']).unwrap_or(rest.len());
    let (clock, zone) = rest.split_at(zone_at);
    let (clock, decimals) = clock.split_once('.').unwrap_or((clock, ""));
    let mut clock = clock.splitn(3, ':').map(number);
    let (hour, minute, second) = (clock.next()??, clock.next()??, clock.next()??);
    let in_range = (1..=9999).contains(&year)
        && (1..=12).contains(&month)
        && (1..=31).contains(&day)
        && hour < 24
        && minute < 60
        && second <= 60;
    if !in_range || !decimals.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let fraction = number(&format!("{:0<7}", &decimals[..decimals.len().min(7)]))?;
    let seconds =
        days_since_1970(year, month, day) * SECONDS_PER_DAY + hour * 3600 + minute * 60 + second
            - offset_seconds(zone)?;
    Some(seconds * TICKS_PER_SECOND + fraction)
}

pub fn format_utc(ticks: i64) -> String {
    let seconds = ticks.div_euclid(TICKS_PER_SECOND);
    let fraction = ticks.rem_euclid(TICKS_PER_SECOND);
    let (year, month, day) = date_of(seconds.div_euclid(SECONDS_PER_DAY));
    let second = seconds.rem_euclid(SECONDS_PER_DAY);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.{fraction:07}Z",
        second / 3600,
        second / 60 % 60,
        second % 60
    )
}

fn number(digits: &str) -> Option<i64> {
    let plain = !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit());
    plain.then(|| digits.parse().ok())?
}

fn offset_seconds(zone: &str) -> Option<i64> {
    let Some(sign) = zone.chars().next().filter(|c| matches!(c, '+' | '-')) else {
        return Some(0);
    };
    let (hours, minutes) = zone[1..].split_once(':').unwrap_or((&zone[1..], "0"));
    let (hours, minutes) = (number(hours)?, number(minutes)?);
    if hours >= 24 || minutes >= 60 {
        return None;
    }
    let seconds = hours * 3600 + minutes * 60;
    Some(if sign == '-' { -seconds } else { seconds })
}

/// Counts years from March, so that the leap day is the last day of a year.
fn days_since_1970(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let month = (month + 9) % 12;
    let leap_days = year.div_euclid(4) - year.div_euclid(100) + year.div_euclid(400);
    year * 365 + leap_days + (month * 153 + 2) / 5 + day - 1 - 719_468
}

fn date_of(days: i64) -> (i64, i64, i64) {
    // A first guess that is never too early.
    let mut year = 1971 + days.div_euclid(365);
    while days_since_1970(year, 1, 1) > days {
        year -= 1;
    }
    let month = (1..=12)
        .rev()
        .find(|month| days_since_1970(year, *month, 1) <= days)
        .unwrap_or(1);
    (year, month, days - days_since_1970(year, month, 1) + 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_servers_write() {
        assert_eq!(parse_utc("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(parse_utc("1970-01-01T00:00:01.5Z"), Some(15_000_000));
        let noon = parse_utc("2027-01-01T12:00:00.0000000Z");
        assert_eq!(noon, Some(1_798_804_800 * TICKS_PER_SECOND));
        assert_eq!(parse_utc("2027-01-01T13:00:00+01:00"), noon);
        assert_eq!(parse_utc("2027-01-01T12:00:00"), noon);
        assert_eq!(
            parse_utc("2027-01-01T12:00:00.123456789Z"),
            noon.map(|t| t + 1_234_567)
        );
        for broken in [
            "",
            "x",
            "2027-01-01",
            "2027-13-01T00:00:00Z",
            "2027-01-01T1:2Z",
            "a-b-cT",
        ] {
            assert_eq!(parse_utc(broken), None, "{broken}");
        }
    }

    #[test]
    fn writes_what_it_reads() {
        for text in [
            "1969-12-31T23:59:59.9999999Z",
            "2000-02-29T00:00:00.0000001Z",
            "2024-12-31T23:59:59.1234567Z",
            "2027-01-01T00:00:00.0000000Z",
            "2100-03-01T07:08:09.0100000Z",
        ] {
            assert_eq!(format_utc(parse_utc(text).unwrap()), text);
        }
        for day in -1000..40_000 {
            let text = format_utc(day * SECONDS_PER_DAY * TICKS_PER_SECOND);
            assert_eq!(
                parse_utc(&text),
                Some(day * SECONDS_PER_DAY * TICKS_PER_SECOND)
            );
        }
    }
}
