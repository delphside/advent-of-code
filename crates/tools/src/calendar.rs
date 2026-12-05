//! Dates without a date library: enough to know the year and whether a
//! puzzle is out yet.

use std::time::{SystemTime, UNIX_EPOCH};

/// A puzzle opens at midnight US Eastern Standard Time, 05:00 UTC.
const OPENS_AT_UTC_SECONDS: i64 = 5 * 3600;

pub struct Now {
    pub year: u32,
    pub seconds: i64,
}

pub fn now() -> Now {
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    Now {
        year: civil_year(seconds.div_euclid(86_400)),
        seconds,
    }
}

/// The last day with a puzzle: 25 until 2024, 12 from 2025.
pub fn last_day(year: u32) -> u32 {
    if year >= 2025 { 12 } else { 25 }
}

/// When day `day` of `year` opens, in seconds since 1970 UTC.
pub fn opens(year: u32, day: u32) -> i64 {
    days_from_civil(year as i64, 12, day as i64) * 86_400 + OPENS_AT_UTC_SECONDS
}

/// Days since 1970-01-01 (Howard Hinnant's algorithm).
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn civil_year(days: i64) -> u32 {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400;
    (if m <= 2 { y + 1 } else { y }) as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_dates() {
        assert_eq!(days_from_civil(1970, 1, 1), 0);
        assert_eq!(days_from_civil(2000, 3, 1), 11_017);
        // 2026-12-01T05:00:00Z
        assert_eq!(opens(2026, 1), 1_796_101_200);
    }

    #[test]
    fn year_turns_at_new_year() {
        assert_eq!(civil_year(days_from_civil(2026, 12, 31)), 2026);
        assert_eq!(civil_year(days_from_civil(2027, 1, 1)), 2027);
        assert_eq!(civil_year(days_from_civil(2024, 2, 29)), 2024);
    }

    #[test]
    fn days_in_a_year() {
        assert_eq!(last_day(2024), 25);
        assert_eq!(last_day(2026), 12);
    }
}
