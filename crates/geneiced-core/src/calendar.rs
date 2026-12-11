//! The Julian and French republican calendars, converted to and from the
//! Gregorian calendar that every date of a tree uses.
//!
//! Days are counted as in [`crate::date`]: day numbers since 1970-01-01 in
//! the proleptic Gregorian calendar. Each calendar here turns its dates into
//! day numbers and back, so that any two of them convert through it.

use std::ops::RangeInclusive;

use thiserror::Error;

use crate::date::{PartialDate, days_from_civil};

/// Why a day does not exist in a calendar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum CalendarError {
    #[error("the year is outside the supported range")]
    Year,
    #[error("the month does not exist")]
    Month,
    #[error("the day does not exist in this month")]
    Day,
}

/// The Julian day number of 1970-01-01, day 0 of the day numbers.
const UNIX_EPOCH_JULIAN_DAY: i64 = 2_440_588;

/// A day of the Julian calendar, which differs from the Gregorian one by its
/// leap years only: every fourth year is one, 1700 included.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct JulianDate {
    year: i32,
    month: u8,
    day: u8,
}

impl JulianDate {
    /// The years written as Gregorian dates are ([`PartialDate`]).
    pub const YEARS: RangeInclusive<i32> = PartialDate::MIN_YEAR..=PartialDate::MAX_YEAR;

    pub fn new(year: i32, month: u8, day: u8) -> Result<Self, CalendarError> {
        if !Self::YEARS.contains(&year) {
            return Err(CalendarError::Year);
        }
        if !(1..=12).contains(&month) {
            return Err(CalendarError::Month);
        }
        if day == 0 || day > julian_days_in_month(year, month) {
            return Err(CalendarError::Day);
        }
        Ok(Self { year, month, day })
    }

    pub fn year(&self) -> i32 {
        self.year
    }

    pub fn month(&self) -> u8 {
        self.month
    }

    pub fn day(&self) -> u8 {
        self.day
    }

    /// The day number of this day (see [`crate::date::days_from_civil`]).
    pub fn day_number(&self) -> i64 {
        // Julian day number (valid after the year -4800), then the days
        // since 1970-01-01.
        let (year, month, day) = (
            i64::from(self.year),
            i64::from(self.month),
            i64::from(self.day),
        );
        let shift = (14 - month) / 12;
        let shifted_year = year + 4800 - shift;
        let shifted_month = month + 12 * shift - 3;
        let julian_day =
            day + (153 * shifted_month + 2) / 5 + 365 * shifted_year + shifted_year / 4 - 32_083;
        julian_day - UNIX_EPOCH_JULIAN_DAY
    }

    /// The Julian date of a day number, or `None` outside [`Self::YEARS`].
    pub fn from_day_number(day: i64) -> Option<Self> {
        let c = day + UNIX_EPOCH_JULIAN_DAY + 32_082;
        let d = (4 * c + 3).div_euclid(1461);
        let e = c - (1461 * d).div_euclid(4);
        let m = (5 * e + 2).div_euclid(153);
        let day = e - (153 * m + 2).div_euclid(5) + 1;
        let month = m + 3 - 12 * (m / 10);
        let year = d - 4800 + m / 10;
        Self::new(
            i32::try_from(year).ok()?,
            u8::try_from(month).ok()?,
            u8::try_from(day).ok()?,
        )
        .ok()
    }

    /// The same day in the Gregorian calendar, or `None` when it falls
    /// outside the Gregorian years supported.
    pub fn to_gregorian(&self) -> Option<PartialDate> {
        PartialDate::from_day_number(self.day_number())
    }

    /// The Julian date of an exact Gregorian date; `None` for a date known to
    /// the month or year only, or outside [`Self::YEARS`].
    pub fn from_gregorian(date: &PartialDate) -> Option<Self> {
        date.day()?;
        Self::from_day_number(date.day_number())
    }
}

pub fn is_julian_leap_year(year: i32) -> bool {
    year % 4 == 0
}

fn julian_days_in_month(year: i32, month: u8) -> u8 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_julian_leap_year(year) => 29,
        2 => 28,
        _ => 0,
    }
}

/// A day of the French republican calendar: twelve months of 30 days, then
/// five or six complementary days ([`RepublicanDate::COMPLEMENTARY`], the
/// thirteenth "month"). Year I began on 22 September 1792.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RepublicanDate {
    year: u16,
    month: u8,
    day: u8,
}

impl RepublicanDate {
    /// 1 Vendémiaire, Year I (22 September 1792), the first day of the
    /// calendar.
    pub const FIRST: RepublicanDate = RepublicanDate {
        year: 1,
        month: 1,
        day: 1,
    };
    /// The month number of the complementary days.
    pub const COMPLEMENTARY: u8 = 13;
    /// The years accepted, the calendar having none before year I. Its
    /// official use ended in year XIV (see [`RepublicanDate::official_days`]).
    pub const YEARS: RangeInclusive<u16> = 1..=2000;
    /// The years of its official use.
    pub const OFFICIAL_YEARS: RangeInclusive<u16> = 1..=14;

    pub fn new(year: u16, month: u8, day: u8) -> Result<Self, CalendarError> {
        if !Self::YEARS.contains(&year) {
            return Err(CalendarError::Year);
        }
        if !(1..=Self::COMPLEMENTARY).contains(&month) {
            return Err(CalendarError::Month);
        }
        if day == 0 || day > Self::days_in_month(year, month) {
            return Err(CalendarError::Day);
        }
        Ok(Self { year, month, day })
    }

    pub fn year(&self) -> u16 {
        self.year
    }

    /// The month, from 1 (Vendémiaire) to 12 (Fructidor), or
    /// [`Self::COMPLEMENTARY`].
    pub fn month(&self) -> u8 {
        self.month
    }

    pub fn day(&self) -> u8 {
        self.day
    }

    /// Whether a year has six complementary days. Years III, VII and XI
    /// were leap years while the calendar was in use; later years (the
    /// Paris Commune used year LXXIX) follow the rule proposed by Romme,
    /// like the Gregorian one.
    pub fn is_leap_year(year: u16) -> bool {
        if year <= 14 {
            matches!(year, 3 | 7 | 11)
        } else {
            year.is_multiple_of(4)
                && (!year.is_multiple_of(100) || year.is_multiple_of(400))
                && !year.is_multiple_of(4000)
        }
    }

    /// The days of a month: 30, or 5 or 6 complementary days. 0 for a month
    /// that does not exist.
    pub fn days_in_month(year: u16, month: u8) -> u8 {
        match month {
            1..=12 => 30,
            Self::COMPLEMENTARY if Self::is_leap_year(year) => 6,
            Self::COMPLEMENTARY => 5,
            _ => 0,
        }
    }

    /// The day number of the first day of a year (1 Vendémiaire).
    pub fn year_start(year: u16) -> Option<i64> {
        if !Self::YEARS.contains(&year) {
            return None;
        }
        let before = i64::from(year) - 1;
        Some(days_from_civil(1792, 9, 22) + 365 * before + leap_years_through(before))
    }

    /// The day number of this day.
    pub fn day_number(&self) -> i64 {
        // Within its year by construction.
        let start = Self::year_start(self.year).unwrap_or_default();
        start + i64::from(self.month - 1) * 30 + i64::from(self.day) - 1
    }

    /// The republican date of a day number, or `None` before year I or after
    /// the last year accepted.
    pub fn from_day_number(day: i64) -> Option<Self> {
        let first = Self::year_start(*Self::YEARS.start())?;
        if day < first {
            return None;
        }
        // A first guess of the year, then the exact one: a year is 365 or
        // 366 days, so the guess is at most one year late.
        let guess = u16::try_from((day - first) / 366 + 1).ok()?;
        let mut year = guess;
        while Self::year_start(year + 1).is_some_and(|next| next <= day) {
            year += 1;
        }
        let offset = day - Self::year_start(year)?;
        let month = u8::try_from(offset / 30 + 1).ok()?;
        let day = u8::try_from(offset % 30 + 1).ok()?;
        Self::new(year, month, day).ok()
    }

    /// The same day in the Gregorian calendar.
    pub fn to_gregorian(&self) -> Option<PartialDate> {
        PartialDate::from_day_number(self.day_number())
    }

    /// The republican date of an exact Gregorian date; `None` for a date
    /// known to the month or year only, or outside the calendar.
    pub fn from_gregorian(date: &PartialDate) -> Option<Self> {
        date.day()?;
        Self::from_day_number(date.day_number())
    }

    /// The day numbers of the official use of the calendar: from 1
    /// Vendémiaire I (22 September 1792) to 10 Nivôse XIV (31 December
    /// 1805), the eve of the return to the Gregorian calendar.
    pub fn official_days() -> RangeInclusive<i64> {
        days_from_civil(1792, 9, 22)..=days_from_civil(1805, 12, 31)
    }

    /// Whether the day is within [`Self::official_days`].
    pub fn is_official(&self) -> bool {
        Self::official_days().contains(&self.day_number())
    }
}

/// The number of republican leap years from year I to `year` included.
fn leap_years_through(year: i64) -> i64 {
    let early = [3, 7, 11].iter().filter(|leap| **leap <= year).count();
    let early = i64::try_from(early).unwrap_or_default();
    if year <= 14 {
        return early;
    }
    let romme = |year: i64| year / 4 - year / 100 + year / 400 - year / 4000;
    early + romme(year) - romme(14)
}

/// A year written in Roman numerals, as republican years are: "XIV".
pub fn roman_numeral(mut number: u16) -> String {
    const NUMERALS: [(u16, &str); 13] = [
        (1000, "M"),
        (900, "CM"),
        (500, "D"),
        (400, "CD"),
        (100, "C"),
        (90, "XC"),
        (50, "L"),
        (40, "XL"),
        (10, "X"),
        (9, "IX"),
        (5, "V"),
        (4, "IV"),
        (1, "I"),
    ];
    let mut text = String::new();
    for (value, numeral) in NUMERALS {
        while number >= value {
            text.push_str(numeral);
            number -= value;
        }
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gregorian(year: i32, month: u8, day: u8) -> PartialDate {
        PartialDate::exact(year, month, day).unwrap()
    }

    #[test]
    fn julian_dates_convert_both_ways() {
        // The last Julian day in Rome, and the first Gregorian one after it.
        let julian = JulianDate::new(1582, 10, 4).unwrap();
        assert_eq!(julian.to_gregorian(), Some(gregorian(1582, 10, 14)));
        assert_eq!(
            JulianDate::from_gregorian(&gregorian(1582, 10, 15)),
            Some(JulianDate::new(1582, 10, 5).unwrap())
        );
        // A Julian leap day that the Gregorian calendar does not have.
        let leap = JulianDate::new(1700, 2, 29).unwrap();
        assert_eq!(leap.to_gregorian(), Some(gregorian(1700, 3, 11)));
        assert_eq!(
            JulianDate::from_gregorian(&gregorian(1700, 3, 11)),
            Some(leap)
        );
        // Russia's October revolution: 25 October 1917 (Julian).
        assert_eq!(
            JulianDate::new(1917, 10, 25).unwrap().to_gregorian(),
            Some(gregorian(1917, 11, 7))
        );
    }

    #[test]
    fn every_julian_day_comes_back() {
        let start = gregorian(1, 3, 1).day_number();
        let end = gregorian(9999, 12, 31).day_number();
        for day in (start..=end).step_by(97) {
            let julian = JulianDate::from_day_number(day).expect("a Julian date");
            assert_eq!(julian.day_number(), day);
        }
    }

    #[test]
    fn julian_dates_are_checked() {
        assert_eq!(JulianDate::new(1500, 2, 29).map(|_| ()), Ok(()));
        assert_eq!(JulianDate::new(1501, 2, 29), Err(CalendarError::Day));
        assert_eq!(JulianDate::new(1501, 13, 1), Err(CalendarError::Month));
        assert_eq!(JulianDate::new(0, 1, 1), Err(CalendarError::Year));
        // Gregorian years outside the supported ones.
        assert_eq!(JulianDate::new(1, 1, 1).unwrap().to_gregorian(), None);
        assert_eq!(
            JulianDate::from_gregorian(&gregorian(1, 1, 1)),
            Some(JulianDate::new(1, 1, 3).unwrap())
        );
        assert_eq!(
            JulianDate::from_gregorian(&PartialDate::month_year(1850, 3).unwrap()),
            None
        );
    }

    #[test]
    fn republican_dates_convert_both_ways() {
        assert_eq!(RepublicanDate::new(1, 1, 1), Ok(RepublicanDate::FIRST));
        let date = |year, month, day| RepublicanDate::new(year, month, day).unwrap();
        let cases = [
            (date(1, 1, 1), gregorian(1792, 9, 22)),
            // 9 Thermidor II.
            (date(2, 11, 9), gregorian(1794, 7, 27)),
            // 18 Brumaire VIII.
            (date(8, 2, 18), gregorian(1799, 11, 9)),
            // The sixth complementary day of a leap year.
            (date(3, 13, 6), gregorian(1795, 9, 22)),
            (date(4, 1, 1), gregorian(1795, 9, 23)),
            // The last day of official use.
            (date(14, 4, 10), gregorian(1805, 12, 31)),
            // The Paris Commune.
            (date(79, 8, 1), gregorian(1871, 4, 21)),
        ];
        for (republican, gregorian) in cases {
            assert_eq!(republican.to_gregorian(), Some(gregorian), "{republican:?}");
            assert_eq!(
                RepublicanDate::from_gregorian(&gregorian),
                Some(republican),
                "{gregorian:?}"
            );
        }
        assert_eq!(
            RepublicanDate::from_gregorian(&gregorian(1792, 9, 21)),
            None
        );
    }

    #[test]
    fn every_republican_day_comes_back() {
        let first = RepublicanDate::year_start(1).unwrap();
        let last = RepublicanDate::year_start(2000).unwrap() + 364;
        for day in first..=last {
            let date = RepublicanDate::from_day_number(day).expect("a republican date");
            assert_eq!(date.day_number(), day);
        }
        assert_eq!(RepublicanDate::from_day_number(last + 400), None);
    }

    #[test]
    fn republican_leap_years_follow_their_rules() {
        let leap: Vec<u16> = (1..=14)
            .filter(|year| RepublicanDate::is_leap_year(*year))
            .collect();
        assert_eq!(leap, [3, 7, 11]);
        assert!(RepublicanDate::is_leap_year(20));
        assert!(!RepublicanDate::is_leap_year(100));
        assert!(RepublicanDate::is_leap_year(400));
        assert_eq!(RepublicanDate::new(2, 13, 6), Err(CalendarError::Day));
        assert_eq!(RepublicanDate::new(2, 14, 1), Err(CalendarError::Month));
        assert_eq!(RepublicanDate::new(0, 1, 1), Err(CalendarError::Year));
        // The year starts follow the lengths of the years before.
        for year in 1..2000 {
            let length = RepublicanDate::year_start(year + 1).unwrap()
                - RepublicanDate::year_start(year).unwrap();
            let expected = if RepublicanDate::is_leap_year(year) {
                366
            } else {
                365
            };
            assert_eq!(length, expected, "year {year}");
        }
    }

    #[test]
    fn official_use_ends_in_nivose_xiv() {
        assert!(RepublicanDate::new(1, 1, 1).unwrap().is_official());
        assert!(RepublicanDate::new(14, 4, 10).unwrap().is_official());
        assert!(!RepublicanDate::new(14, 4, 11).unwrap().is_official());
    }

    #[test]
    fn roman_numerals() {
        let written: Vec<String> = [1, 4, 9, 14, 40, 79, 1999]
            .into_iter()
            .map(roman_numeral)
            .collect();
        assert_eq!(written, ["I", "IV", "IX", "XIV", "XL", "LXXIX", "MCMXCIX"]);
    }
}
