//! RFC-3339-Zeitstempel in UTC ohne externe Abhängigkeit.

use std::time::{SystemTime, UNIX_EPOCH};

pub fn jetzt_sekunden() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

pub fn format(sek: i64) -> String {
    let (tage, rest) = (sek.div_euclid(86_400), sek.rem_euclid(86_400));
    let (j, m, t) = civil_aus_tagen(tage);
    format!(
        "{j:04}-{m:02}-{t:02}T{:02}:{:02}:{:02}Z",
        rest / 3600,
        rest % 3600 / 60,
        rest % 60
    )
}

/// Liest `YYYY-MM-DDTHH:MM:SSZ` oder `YYYY-MM-DD` (Mitternacht UTC).
pub fn parse(s: &str) -> Option<i64> {
    let zahl = |a: usize, b: usize| s.get(a..b)?.parse::<i64>().ok();
    let (j, m, t) = (zahl(0, 4)?, zahl(5, 7)?, zahl(8, 10)?);
    if s.get(4..5)? != "-"
        || s.get(7..8)? != "-"
        || !(1..=12).contains(&m)
        || !(1..=31).contains(&t)
    {
        return None;
    }
    let tag = tage_aus_civil(j, m, t) * 86_400;
    if s.len() == 10 {
        return Some(tag);
    }
    if s.len() != 20 || s.get(10..11)? != "T" || !s.ends_with('Z') {
        return None;
    }
    Some(tag + zahl(11, 13)? * 3600 + zahl(14, 16)? * 60 + zahl(17, 19)?)
}

/// Dauer wie `30d`, `12h`, `90m`, `45s` in Sekunden.
pub fn dauer(s: &str) -> Option<i64> {
    let (zahl, einheit) = s.split_at(s.len().checked_sub(1)?);
    let n: i64 = zahl.parse().ok()?;
    Some(
        n * match einheit {
            "d" => 86_400,
            "h" => 3600,
            "m" => 60,
            "s" => 1,
            _ => return None,
        },
    )
}

// Algorithmen nach Howard Hinnant, "chrono-Compatible Low-Level Date Algorithms"
fn civil_aus_tagen(z: i64) -> (i64, i64, i64) {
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

fn tage_aus_civil(j: i64, m: i64, d: i64) -> i64 {
    let j = if m <= 2 { j - 1 } else { j };
    let era = j.div_euclid(400);
    let yoe = j.rem_euclid(400);
    let mp = if m > 2 { m - 3 } else { m + 9 };
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hin_und_zurueck() {
        for s in [0, 951_782_400, 1_761_177_600, 4_102_444_799] {
            assert_eq!(parse(&format(s)), Some(s));
        }
        assert_eq!(format(0), "1970-01-01T00:00:00Z");
        assert_eq!(parse("2026-10-23"), parse("2026-10-23T00:00:00Z"));
        assert_eq!(dauer("30d"), Some(2_592_000));
        assert_eq!(parse("2026-13-01"), None);
    }
}
