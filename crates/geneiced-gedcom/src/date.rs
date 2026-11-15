//! GEDCOM 7 dates: event dates and the creation time of the export.

use std::fmt::Write as _;
use std::time::{SystemTime, UNIX_EPOCH};

use geneiced_core::{Date, PartialDate, Qualifier};

/// Month codes of the Gregorian calendar, January first.
const MONTHS: [&str; 12] = [
    "JAN", "FEB", "MAR", "APR", "MAY", "JUN", "JUL", "AUG", "SEP", "OCT", "NOV", "DEC",
];

const SECONDS_PER_DAY: i64 = 86_400;

/// The payload of a `DATE` structure, or `None` for an unknown date.
///
/// Dates are Gregorian, the default calendar, so no calendar is written:
/// `14 MAR 1850`, `MAR 1850`, `1850`, `ABT 1850`, `BEF 1850`, `AFT 1850`,
/// `BET 1850 AND 1860`.
pub(crate) fn date_value(date: &Date) -> Option<String> {
    let mut out = String::new();
    match date {
        Date::Unknown => return None,
        Date::On(date) => write_date(&mut out, *date),
        Date::Qualified(qualifier, date) => {
            out.push_str(match qualifier {
                Qualifier::About => "ABT ",
                Qualifier::Before => "BEF ",
                Qualifier::After => "AFT ",
            });
            write_date(&mut out, *date);
        }
        Date::Between(start, end) => {
            out.push_str("BET ");
            write_date(&mut out, *start);
            out.push_str(" AND ");
            write_date(&mut out, *end);
        }
    }
    Some(out)
}

fn write_date(out: &mut String, date: PartialDate) {
    // Writing to a String cannot fail.
    if let Some(month) = date.month() {
        if let Some(day) = date.day() {
            let _ = write!(out, "{day} ");
        }
        out.push_str(month_code(month));
        out.push(' ');
    }
    let _ = write!(out, "{}", date.year());
}

fn month_code(month: u8) -> &'static str {
    // `PartialDate` only holds months 1 to 12.
    MONTHS
        .get(usize::from(month).saturating_sub(1))
        .copied()
        .unwrap_or_default()
}

/// A moment in UTC, to the second: when an export was made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Timestamp {
    date: PartialDate,
    /// Seconds since midnight.
    seconds: u32,
}

impl Timestamp {
    /// The moment `seconds` after 1970-01-01 00:00:00 UTC, or `None` outside
    /// the years 1 to 9999.
    pub fn from_unix_seconds(seconds: i64) -> Option<Self> {
        let date = PartialDate::from_day_number(seconds.div_euclid(SECONDS_PER_DAY))?;
        let seconds = u32::try_from(seconds.rem_euclid(SECONDS_PER_DAY)).ok()?;
        Some(Self { date, seconds })
    }

    /// The current moment, or `None` when the system clock is before 1970.
    pub fn now() -> Option<Self> {
        let elapsed = SystemTime::now().duration_since(UNIX_EPOCH).ok()?;
        Self::from_unix_seconds(i64::try_from(elapsed.as_secs()).ok()?)
    }

    /// The day, an exact date.
    pub fn date(&self) -> PartialDate {
        self.date
    }

    pub fn hour(&self) -> u8 {
        u8::try_from(self.seconds / 3600).unwrap_or_default()
    }

    pub fn minute(&self) -> u8 {
        u8::try_from(self.seconds / 60 % 60).unwrap_or_default()
    }

    pub fn second(&self) -> u8 {
        u8::try_from(self.seconds % 60).unwrap_or_default()
    }

    /// The payload of the header's `DATE`, such as `15 NOV 2026`.
    pub(crate) fn date_exact(&self) -> String {
        let mut out = String::new();
        write_date(&mut out, self.date);
        out
    }

    /// The payload of the header's `TIME`, in UTC, such as `14:03:09Z`.
    pub(crate) fn time(&self) -> String {
        format!(
            "{:02}:{:02}:{:02}Z",
            self.hour(),
            self.minute(),
            self.second()
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn partial(year: i32, month: Option<u8>, day: Option<u8>) -> PartialDate {
        PartialDate::new(year, month, day).unwrap_or_else(|error| panic!("{error}"))
    }

    #[test]
    fn every_kind_of_date_is_written() {
        let day = partial(1850, Some(3), Some(14));
        let month = partial(1850, Some(12), None);
        let year = partial(1860, None, None);
        let cases = [
            (Date::On(day), "14 MAR 1850"),
            (Date::On(month), "DEC 1850"),
            (Date::On(year), "1860"),
            (Date::Qualified(Qualifier::About, year), "ABT 1860"),
            (Date::Qualified(Qualifier::Before, month), "BEF DEC 1850"),
            (Date::Qualified(Qualifier::After, day), "AFT 14 MAR 1850"),
            (Date::Between(day, year), "BET 14 MAR 1850 AND 1860"),
            (Date::On(partial(5, Some(1), Some(1))), "1 JAN 5"),
        ];
        for (date, expected) in cases {
            assert_eq!(date_value(&date).as_deref(), Some(expected), "{date:?}");
        }
        assert_eq!(date_value(&Date::Unknown), None);
    }

    #[test]
    fn timestamps_are_written_in_utc() {
        // 2026-11-15 14:03:09 UTC.
        let timestamp =
            Timestamp::from_unix_seconds(1_794_751_389).unwrap_or_else(|| panic!("in range"));
        assert_eq!(timestamp.date_exact(), "15 NOV 2026");
        assert_eq!(timestamp.time(), "14:03:09Z");
        assert_eq!(
            (timestamp.hour(), timestamp.minute(), timestamp.second()),
            (14, 3, 9)
        );

        let epoch = Timestamp::from_unix_seconds(0).unwrap_or_else(|| panic!("in range"));
        assert_eq!(epoch.date_exact(), "1 JAN 1970");
        assert_eq!(epoch.time(), "00:00:00Z");

        // The last second before the epoch.
        let before = Timestamp::from_unix_seconds(-1).unwrap_or_else(|| panic!("in range"));
        assert_eq!(before.date_exact(), "31 DEC 1969");
        assert_eq!(before.time(), "23:59:59Z");
    }

    #[test]
    fn timestamps_outside_the_supported_years_are_refused() {
        assert_eq!(Timestamp::from_unix_seconds(i64::MAX), None);
        assert_eq!(Timestamp::from_unix_seconds(i64::MIN), None);
    }
}
