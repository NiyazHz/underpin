//! RFC 3339 timestamps in UTC without an external dependency.

use std::time::{SystemTime, UNIX_EPOCH};

pub fn now_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

pub fn format(secs: i64) -> String {
    let (days, rest) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    let (y, m, d) = civil_from_days(days);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
        rest / 3600,
        rest % 3600 / 60,
        rest % 60
    )
}

/// Parses `YYYY-MM-DDTHH:MM:SSZ` or `YYYY-MM-DD` (midnight UTC). Checks the calendar (no 2026-02-31) and the clock.
pub fn parse(s: &str) -> Option<i64> {
    let num = |a: usize, b: usize| {
        let d = s.get(a..b)?;
        d.bytes()
            .all(|c| c.is_ascii_digit())
            .then(|| d.parse::<i64>().ok())?
    };
    let (y, m, d) = (num(0, 4)?, num(5, 7)?, num(8, 10)?);
    if s.get(4..5)? != "-"
        || s.get(7..8)? != "-"
        || !(1..=12).contains(&m)
        || !(1..=days_in_month(y, m)).contains(&d)
    {
        return None;
    }
    let day = days_from_civil(y, m, d) * 86_400;
    if s.len() == 10 {
        return Some(day);
    }
    if s.len() != 20
        || s.get(10..11)? != "T"
        || s.get(13..14)? != ":"
        || s.get(16..17)? != ":"
        || !s.ends_with('Z')
    {
        return None;
    }
    let (h, mi, se) = (num(11, 13)?, num(14, 16)?, num(17, 19)?);
    (h < 24 && mi < 60 && se < 60).then(|| day + h * 3600 + mi * 60 + se)
}

fn days_in_month(y: i64, m: i64) -> i64 {
    match m {
        2 if y % 4 == 0 && (y % 100 != 0 || y % 400 == 0) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// Duration such as `30d`, `12h`, `90m`, `45s` in seconds; `None` for anything else, negative values or an overflow.
pub fn duration(s: &str) -> Option<i64> {
    let unit = s.chars().last()?;
    let num = &s[..s.len() - unit.len_utf8()];
    if num.is_empty() || !num.bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let factor = match unit {
        'd' => 86_400,
        'h' => 3600,
        'm' => 60,
        's' => 1,
        _ => return None,
    };
    num.parse::<i64>().ok()?.checked_mul(factor)
}

// Algorithms after Howard Hinnant, "chrono-Compatible Low-Level Date Algorithms"
fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let mp = if m > 2 { m - 3 } else { m + 9 };
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        for s in [0, 951_782_400, 1_761_177_600, 4_102_444_799] {
            assert_eq!(parse(&format(s)), Some(s));
        }
        assert_eq!(format(0), "1970-01-01T00:00:00Z");
        assert_eq!(parse("2026-10-23"), parse("2026-10-23T00:00:00Z"));
        assert_eq!(duration("30d"), Some(2_592_000));
        assert_eq!(parse("2026-13-01"), None);
        assert_eq!(parse("2028-02-29"), parse("2028-02-29T00:00:00Z"));
    }

    /// Bad input is `None`, never a panic or an overflow.
    #[test]
    fn bad_durations_and_dates() {
        for d in [
            "",
            "d",
            "5",
            "5x",
            "5é",
            "é",
            "5dd",
            "-5d",
            "+-5d",
            "1.5h",
            " 5d",
            "9223372036854775807d",
            "106751991167301d",
        ] {
            assert_eq!(duration(d), None, "{d:?}");
        }
        assert_eq!(
            duration("106751991167300d"),
            Some(106_751_991_167_300 * 86_400)
        );
        for t in [
            "2026-02-31",
            "2026-02-29",
            "2026-04-31",
            "2026-00-10",
            "2026-01-00",
            "2026-1-01",
            "+202-01-01",
            "2026-01-01T24:00:00Z",
            "2026-01-01T12:60:00Z",
            "2026-01-01T12:00:60Z",
            "2026-01-01T12:00:00",
            "2026-01-01é",
            "2026-01-0é",
        ] {
            assert_eq!(parse(t), None, "{t:?}");
        }
    }
}
