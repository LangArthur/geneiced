//! Genealogical dates: exact or vague, Gregorian calendar only.
//!
//! A [`Date`] is either unknown, or built from one or two [`PartialDate`]s
//! (a year, optionally refined by a month and a day) with a qualifier.
//!
//! Dates have a canonical text form used by storage (see [`Date::encode`]
//! and [`Date::from_str`]):
//!
//! | Date | Canonical form |
//! | --- | --- |
//! | unknown | *(empty string)* |
//! | 14 March 1850 | `1850-03-14` |
//! | March 1850 | `1850-03` |
//! | 1850 | `1850` |
//! | about 1850 | `ABT 1850` |
//! | before March 1850 | `BEF 1850-03` |
//! | after 14 March 1850 | `AFT 1850-03-14` |
//! | between 1850 and 1860 | `BET 1850 AND 1860` |

use std::cmp::Ordering;
use std::fmt;
use std::str::FromStr;

use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum DateError {
    #[error("year {0} is outside the supported range {min}..={max}", min = PartialDate::MIN_YEAR, max = PartialDate::MAX_YEAR)]
    YearOutOfRange(i32),
    #[error("month {0} does not exist")]
    InvalidMonth(u8),
    #[error("day {day} does not exist in {year:04}-{month:02}")]
    InvalidDay { year: i32, month: u8, day: u8 },
    #[error("a day was given without a month")]
    DayWithoutMonth,
    #[error("the start of a date range is after its end")]
    InvertedRange,
    #[error("malformed date {0:?}")]
    Malformed(String),
}

/// How precise a [`PartialDate`] is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Precision {
    Year,
    Month,
    Day,
}

/// A Gregorian year, optionally refined by a month, and then by a day.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PartialDate {
    year: i32,
    month: Option<u8>,
    day: Option<u8>,
}

impl PartialDate {
    pub const MIN_YEAR: i32 = 1;
    pub const MAX_YEAR: i32 = 9999;

    pub fn new(year: i32, month: Option<u8>, day: Option<u8>) -> Result<Self, DateError> {
        if !(Self::MIN_YEAR..=Self::MAX_YEAR).contains(&year) {
            return Err(DateError::YearOutOfRange(year));
        }
        match (month, day) {
            (None, Some(_)) => return Err(DateError::DayWithoutMonth),
            (Some(month), _) if !(1..=12).contains(&month) => {
                return Err(DateError::InvalidMonth(month));
            }
            (Some(month), Some(day)) if day == 0 || day > days_in_month(year, month) => {
                return Err(DateError::InvalidDay { year, month, day });
            }
            _ => {}
        }
        Ok(Self { year, month, day })
    }

    pub fn year_only(year: i32) -> Result<Self, DateError> {
        Self::new(year, None, None)
    }

    pub fn month_year(year: i32, month: u8) -> Result<Self, DateError> {
        Self::new(year, Some(month), None)
    }

    pub fn exact(year: i32, month: u8, day: u8) -> Result<Self, DateError> {
        Self::new(year, Some(month), Some(day))
    }

    pub fn year(&self) -> i32 {
        self.year
    }

    pub fn month(&self) -> Option<u8> {
        self.month
    }

    pub fn day(&self) -> Option<u8> {
        self.day
    }

    /// Day number of the first day covered by this date, counted from
    /// 1970-01-01 (see [`days_from_civil`]). Exact dates cover one day.
    pub fn day_number(&self) -> i64 {
        self.first_day()
    }

    /// The exact date of a day number, or `None` outside the supported years.
    pub fn from_day_number(day: i64) -> Option<Self> {
        let (year, month, day) = civil_from_days(day);
        Self::exact(i32::try_from(year).ok()?, month, day).ok()
    }

    pub fn precision(&self) -> Precision {
        match (self.month, self.day) {
            (Some(_), Some(_)) => Precision::Day,
            (Some(_), None) => Precision::Month,
            _ => Precision::Year,
        }
    }

    /// Day number of the first day covered by this date.
    fn first_day(&self) -> i64 {
        days_from_civil(self.year, self.month.unwrap_or(1), self.day.unwrap_or(1))
    }

    /// Day number of the last day covered by this date.
    fn last_day(&self) -> i64 {
        let month = self.month.unwrap_or(12);
        let day = self.day.unwrap_or_else(|| days_in_month(self.year, month));
        days_from_civil(self.year, month, day)
    }

    fn encode_into(&self, out: &mut String) {
        use fmt::Write as _;
        // Writing to a String cannot fail.
        let _ = write!(out, "{:04}", self.year);
        if let Some(month) = self.month {
            let _ = write!(out, "-{month:02}");
        }
        if let Some(day) = self.day {
            let _ = write!(out, "-{day:02}");
        }
    }

    fn decode(text: &str) -> Result<Self, DateError> {
        let malformed = || DateError::Malformed(text.to_owned());
        let mut parts = text.split('-');
        let year = parse_number::<i32>(parts.next(), 4).ok_or_else(malformed)?;
        let month = match parts.next() {
            Some(part) => Some(parse_number::<u8>(Some(part), 2).ok_or_else(malformed)?),
            None => None,
        };
        let day = match parts.next() {
            Some(part) => Some(parse_number::<u8>(Some(part), 2).ok_or_else(malformed)?),
            None => None,
        };
        if parts.next().is_some() {
            return Err(malformed());
        }
        Self::new(year, month, day)
    }
}

/// Parses a fixed-width, ASCII-digit-only number.
fn parse_number<T: FromStr>(text: Option<&str>, width: usize) -> Option<T> {
    let text = text?;
    if text.len() != width || !text.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    text.parse().ok()
}

/// A qualifier applied to a single [`PartialDate`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Qualifier {
    About,
    Before,
    After,
}

/// A date as known by the genealogist: exact, vague or unknown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Date {
    #[default]
    Unknown,
    /// On the given day, month or year.
    On(PartialDate),
    Qualified(Qualifier, PartialDate),
    /// Between two dates, both included. Built with [`Date::between`].
    Between(PartialDate, PartialDate),
}

impl Date {
    pub fn exact(year: i32, month: u8, day: u8) -> Result<Self, DateError> {
        PartialDate::exact(year, month, day).map(Self::On)
    }

    pub fn between(start: PartialDate, end: PartialDate) -> Result<Self, DateError> {
        if start.first_day() > end.first_day() {
            return Err(DateError::InvertedRange);
        }
        Ok(Self::Between(start, end))
    }

    pub fn is_unknown(&self) -> bool {
        matches!(self, Self::Unknown)
    }

    /// Returns the date when it is exact: a day, a month and a year, with no
    /// qualifier. Only exact dates are placed on the timeline.
    pub fn as_exact(&self) -> Option<PartialDate> {
        match self {
            Self::On(date) if date.precision() == Precision::Day => Some(*date),
            _ => None,
        }
    }

    /// Key used to sort dates chronologically, including vague ones.
    /// Unknown dates have no key; callers decide where they go.
    pub fn sort_key(&self) -> Option<DateSortKey> {
        // Within a single day, the rank orders: "before", then the most
        // precise dates first, then "about", ranges, and finally "after".
        let (day, rank) = match self {
            Self::Unknown => return None,
            Self::Qualified(Qualifier::Before, date) => (date.first_day(), 0),
            Self::On(date) => (
                date.first_day(),
                match date.precision() {
                    Precision::Day => 1,
                    Precision::Month => 2,
                    Precision::Year => 3,
                },
            ),
            Self::Qualified(Qualifier::About, date) => (date.first_day(), 4),
            Self::Between(start, _) => (start.first_day(), 5),
            Self::Qualified(Qualifier::After, date) => (date.last_day(), 6),
        };
        Some(DateSortKey(day * DateSortKey::RANKS + rank))
    }

    /// Earliest and latest day this date can denote, as day numbers.
    /// `None` for unknown dates and for open-ended qualifiers.
    pub fn bounds(&self) -> (Option<i64>, Option<i64>) {
        match self {
            Self::Unknown => (None, None),
            Self::On(date) => (Some(date.first_day()), Some(date.last_day())),
            Self::Qualified(Qualifier::About, _) => (None, None),
            Self::Qualified(Qualifier::Before, date) => (None, Some(date.first_day() - 1)),
            Self::Qualified(Qualifier::After, date) => (Some(date.last_day() + 1), None),
            Self::Between(start, end) => (Some(start.first_day()), Some(end.last_day())),
        }
    }

    /// Canonical text form, used by storage.
    pub fn encode(&self) -> String {
        let mut out = String::new();
        match self {
            Self::Unknown => {}
            Self::On(date) => date.encode_into(&mut out),
            Self::Qualified(qualifier, date) => {
                out.push_str(match qualifier {
                    Qualifier::About => "ABT ",
                    Qualifier::Before => "BEF ",
                    Qualifier::After => "AFT ",
                });
                date.encode_into(&mut out);
            }
            Self::Between(start, end) => {
                out.push_str("BET ");
                start.encode_into(&mut out);
                out.push_str(" AND ");
                end.encode_into(&mut out);
            }
        }
        out
    }
}

impl FromStr for Date {
    type Err = DateError;

    /// Parses the canonical text form produced by [`Date::encode`].
    fn from_str(text: &str) -> Result<Self, Self::Err> {
        if text.is_empty() {
            return Ok(Self::Unknown);
        }
        if let Some(range) = text.strip_prefix("BET ") {
            let (start, end) = range
                .split_once(" AND ")
                .ok_or_else(|| DateError::Malformed(text.to_owned()))?;
            return Self::between(PartialDate::decode(start)?, PartialDate::decode(end)?);
        }
        for (prefix, qualifier) in [
            ("ABT ", Qualifier::About),
            ("BEF ", Qualifier::Before),
            ("AFT ", Qualifier::After),
        ] {
            if let Some(rest) = text.strip_prefix(prefix) {
                return PartialDate::decode(rest).map(|date| Self::Qualified(qualifier, date));
            }
        }
        PartialDate::decode(text).map(Self::On)
    }
}

/// Chronological sort key of a [`Date`]. See [`Date::sort_key`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DateSortKey(i64);

impl DateSortKey {
    const RANKS: i64 = 8;

    pub const fn from_raw(raw: i64) -> Self {
        Self(raw)
    }

    pub const fn raw(self) -> i64 {
        self.0
    }
}

/// Orders dates chronologically, unknown dates last.
pub fn compare_chronologically(a: &Date, b: &Date) -> Ordering {
    match (a.sort_key(), b.sort_key()) {
        (Some(a), Some(b)) => a.cmp(&b),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => Ordering::Equal,
    }
}

/// The day number `years` years after the day number `day`, on the same
/// day of the same month; 29 February gives 28 February of a common year.
pub fn add_years(day: i64, years: u32) -> i64 {
    let (year, month, day_of_month) = civil_from_days(day);
    let year = i32::try_from(year + i64::from(years)).unwrap_or(i32::MAX);
    let day_of_month = if month == 2 && day_of_month == 29 && !is_leap_year(year) {
        28
    } else {
        day_of_month
    };
    days_from_civil(year, month, day_of_month)
}

/// The day number `months` months after the day number `day`, on the same
/// day of the month, or on the last day of a month too short for it: one
/// month after 31 January is 28 (or 29) February.
pub fn add_months(day: i64, months: u32) -> i64 {
    let (year, month, day_of_month) = civil_from_days(day);
    let index = year * 12 + i64::from(month - 1) + i64::from(months);
    let year = i32::try_from(index.div_euclid(12)).unwrap_or(i32::MAX);
    // Within 1..=12 by construction.
    let month = (index.rem_euclid(12) + 1) as u8;
    days_from_civil(year, month, day_of_month.min(days_in_month(year, month)))
}

pub fn is_leap_year(year: i32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

pub fn days_in_month(year: i32, month: u8) -> u8 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap_year(year) => 29,
        2 => 28,
        _ => 0,
    }
}

/// Number of days since 1970-01-01 in the proleptic Gregorian calendar.
/// The month and day are not checked.
pub fn days_from_civil(year: i32, month: u8, day: u8) -> i64 {
    let month = i64::from(month);
    let day = i64::from(day);
    let year = i64::from(year) - i64::from(month <= 2);
    let era = year.div_euclid(400);
    let year_of_era = year.rem_euclid(400);
    let shifted_month = (month + 9) % 12;
    let day_of_year = (153 * shifted_month + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

/// Year, month and day of a day number counted from 1970-01-01, in the
/// proleptic Gregorian calendar: the inverse of [`days_from_civil`]. The year
/// may be outside the range supported by [`PartialDate`].
pub fn civil_from_days(days: i64) -> (i64, u8, u8) {
    let shifted = days + 719_468;
    let era = shifted.div_euclid(146_097);
    let day_of_era = shifted.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted_month + 2) / 5 + 1;
    let month = if shifted_month < 10 {
        shifted_month + 3
    } else {
        shifted_month - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    // Both are within 1..=31 and 1..=12 by construction.
    (year, month as u8, day as u8)
}

impl fmt::Display for Date {
    /// Writes the canonical form; user-facing formatting is localised elsewhere.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.encode())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn on(text: &str) -> Date {
        text.parse().unwrap()
    }

    #[test]
    fn validates_components() {
        assert_eq!(
            PartialDate::new(0, None, None),
            Err(DateError::YearOutOfRange(0))
        );
        assert_eq!(
            PartialDate::new(10_000, None, None),
            Err(DateError::YearOutOfRange(10_000))
        );
        assert_eq!(
            PartialDate::new(1850, Some(13), None),
            Err(DateError::InvalidMonth(13))
        );
        assert_eq!(
            PartialDate::new(1850, None, Some(3)),
            Err(DateError::DayWithoutMonth)
        );
        assert_eq!(
            PartialDate::exact(1850, 4, 31),
            Err(DateError::InvalidDay {
                year: 1850,
                month: 4,
                day: 31
            })
        );
        assert!(PartialDate::exact(1850, 4, 0).is_err());
    }

    #[test]
    fn handles_gregorian_leap_years() {
        assert!(PartialDate::exact(2000, 2, 29).is_ok());
        assert!(PartialDate::exact(1904, 2, 29).is_ok());
        assert!(PartialDate::exact(1900, 2, 29).is_err());
        assert!(PartialDate::exact(1901, 2, 29).is_err());
    }

    #[test]
    fn day_numbers_match_known_values() {
        assert_eq!(days_from_civil(1970, 1, 1), 0);
        assert_eq!(days_from_civil(1969, 12, 31), -1);
        assert_eq!(days_from_civil(2000, 3, 1), 11_017);
        assert_eq!(days_from_civil(1, 1, 1), -719_162);
    }

    #[test]
    fn years_are_added_on_the_calendar() {
        assert_eq!(
            add_years(days_from_civil(1800, 3, 10), 10),
            days_from_civil(1810, 3, 10)
        );
        assert_eq!(
            add_years(days_from_civil(1804, 2, 29), 1),
            days_from_civil(1805, 2, 28)
        );
        assert_eq!(
            add_years(days_from_civil(1804, 2, 29), 4),
            days_from_civil(1808, 2, 29)
        );
        assert_eq!(
            add_years(days_from_civil(1999, 12, 31), 0),
            days_from_civil(1999, 12, 31)
        );
    }

    #[test]
    fn months_are_added_on_the_calendar() {
        let after = |(year, month, day), months| {
            civil_from_days(add_months(days_from_civil(year, month, day), months))
        };
        assert_eq!(after((1850, 3, 15), 1), (1850, 4, 15));
        assert_eq!(after((1850, 12, 20), 1), (1851, 1, 20));
        assert_eq!(after((1850, 11, 30), 14), (1852, 1, 30));
        assert_eq!(after((1850, 6, 1), 0), (1850, 6, 1));
        // A month too short for the day: its last day.
        assert_eq!(after((1850, 1, 31), 1), (1850, 2, 28));
        assert_eq!(after((1852, 1, 31), 1), (1852, 2, 29));
        assert_eq!(after((1850, 3, 31), 1), (1850, 4, 30));
        // Before the common era too.
        assert_eq!(after((-1, 12, 31), 2), (0, 2, 29));
    }

    #[test]
    fn day_numbers_round_trip() {
        for day in (-719_162..=2_932_896)
            .step_by(997)
            .chain([-1, 0, 1, 11_016, 11_017])
        {
            let (year, month, day_of_month) = civil_from_days(day);
            let year = i32::try_from(year).unwrap();
            assert_eq!(days_from_civil(year, month, day_of_month), day, "day {day}");
            let date = PartialDate::from_day_number(day).unwrap();
            assert_eq!(date.precision(), Precision::Day);
            assert_eq!(date.day_number(), day);
        }
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(11_016), (2000, 2, 29));
        // The day before 1 January of year 1, and the day after the last
        // supported day.
        assert_eq!(PartialDate::from_day_number(-719_163), None);
        assert_eq!(
            PartialDate::from_day_number(days_from_civil(9999, 12, 31) + 1),
            None
        );
        assert_eq!(PartialDate::month_year(1850, 3).unwrap().day_number(), {
            days_from_civil(1850, 3, 1)
        });
    }

    #[test]
    fn canonical_form_round_trips() {
        let samples = [
            "",
            "1850",
            "1850-03",
            "1850-03-14",
            "ABT 1850",
            "BEF 1850-03",
            "AFT 0987-03-14",
            "BET 1850 AND 1860-05",
        ];
        for sample in samples {
            let date: Date = sample.parse().unwrap();
            assert_eq!(date.encode(), sample, "round trip of {sample:?}");
        }
    }

    #[test]
    fn rejects_malformed_canonical_forms() {
        for sample in [
            "850",
            "1850-3",
            "1850-03-14-01",
            "ABT",
            "BET 1850",
            "BET 1860 AND 1850",
            "about 1850",
            "+850",
            "1850-02-30",
            " 1850",
        ] {
            assert!(sample.parse::<Date>().is_err(), "{sample:?} should fail");
        }
    }

    #[test]
    fn exact_dates_are_detected() {
        assert!(on("1850-03-14").as_exact().is_some());
        assert!(on("1850-03").as_exact().is_none());
        assert!(on("ABT 1850-03-14").as_exact().is_none());
        assert!(Date::Unknown.as_exact().is_none());
    }

    #[test]
    fn vague_dates_sort_chronologically() {
        let ordered = [
            "BEF 1850",
            "1850-01-01",
            "1850",
            "ABT 1850",
            "BET 1850 AND 1852",
            "1850-02",
            "1850-02-10",
            "1850-12-31",
            "AFT 1850",
            "1851",
            "",
        ];
        let mut dates: Vec<Date> = ordered.iter().rev().map(|text| on(text)).collect();
        dates.sort_by(compare_chronologically);
        let sorted: Vec<String> = dates.iter().map(Date::encode).collect();
        assert_eq!(sorted, ordered);
    }

    #[test]
    fn bounds_cover_the_whole_period() {
        let (start, end) = on("1850-02").bounds();
        assert_eq!(start, Some(days_from_civil(1850, 2, 1)));
        assert_eq!(end, Some(days_from_civil(1850, 2, 28)));
        assert_eq!(
            on("BEF 1850").bounds(),
            (None, Some(days_from_civil(1849, 12, 31)))
        );
        assert_eq!(
            on("AFT 1850").bounds(),
            (Some(days_from_civil(1851, 1, 1)), None)
        );
    }
}
