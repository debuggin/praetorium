//! Times, as milliseconds since 1970.

use std::time::{SystemTime, UNIX_EPOCH};

pub fn now() -> i64 {
    of(SystemTime::now())
}

pub fn of(time: SystemTime) -> i64 {
    time.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

/// `2026-01-31T12:30:00.123Z`, also with a blank for the T, more digits or an offset.
pub fn parse(text: &str) -> Option<i64> {
    let b = text.as_bytes();
    let number = |from: usize, to: usize| -> Option<i64> {
        let digits = b.get(from..to)?;
        digits.iter().try_fold(0i64, |n, d| d.is_ascii_digit().then(|| n * 10 + (d - b'0') as i64))
    };
    let (year, month, day) = (number(0, 4)?, number(5, 7)?, number(8, 10)?);
    let (hour, minute, second) = (number(11, 13)?, number(14, 16)?, number(17, 19).unwrap_or(0));
    if year < 1970 || !(1..=12).contains(&month) {
        return None;
    }
    let mut at = 19;
    let mut millis = 0;
    if b.get(at) == Some(&b'.') {
        at += 1;
        let from = at;
        while b.get(at).is_some_and(u8::is_ascii_digit) {
            at += 1;
        }
        millis = number(from, at.min(from + 3))? * [1, 100, 10, 1][(at - from).min(3)];
    }
    let offset = match b.get(at) {
        Some(sign @ (b'+' | b'-')) => {
            let minutes = number(at + 1, at + 3)? * 60 + number(at + 4, at + 6)?;
            if *sign == b'-' { -minutes } else { minutes }
        }
        _ => 0,
    };
    // Days since 1970, by the known formula for the civil calendar.
    let (y, m) = if month <= 2 { (year - 1, month + 9) } else { (year, month - 3) };
    let era = y / 400;
    let of_era = y - era * 400;
    let days = era * 146_097 + of_era * 365 + of_era / 4 - of_era / 100 + (153 * m + 2) / 5 + day - 1 - 719_468;
    Some(((days * 24 + hour) * 60 + minute - offset) * 60_000 + second * 1000 + millis)
}

#[cfg(test)]
mod tests {
    use super::parse;

    #[test]
    fn times_of_all_apps_are_read() {
        assert_eq!(parse("1970-01-02T00:00:01Z"), Some(86_401_000));
        assert_eq!(parse("2024-02-29T12:00:00.5Z"), Some(1_709_208_000_500));
        assert_eq!(parse("2024-02-29 13:00:00.500123+01:00"), Some(1_709_208_000_500));
        assert_eq!(parse("0001-01-01 00:00:00+00:00"), None);
        assert_eq!(parse("soon"), None);
    }
}
