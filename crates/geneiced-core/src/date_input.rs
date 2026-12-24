//! Numeric entry of dates, as typed in forms and cards.
//!
//! A date is entered as a [`DateMode`] (exact, about, before, after or
//! between) chosen from a list, and one or two numeric dates written
//! `DD/MM/YYYY`, `MM/YYYY` or `YYYY`, in this order in every language. Dots
//! and hyphens are accepted as separators too, and days and months may have
//! a single digit.

use std::ops::RangeInclusive;

use thiserror::Error;

use crate::date::{Date, DateError, PartialDate, Qualifier};

/// The qualifier chosen in a date input.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum DateMode {
    /// On the given day, month or year.
    #[default]
    Exact,
    About,
    Before,
    After,
    /// Between two dates: the input shows a second field.
    Between,
}

impl DateMode {
    pub const ALL: [DateMode; 5] = [
        DateMode::Exact,
        DateMode::About,
        DateMode::Before,
        DateMode::After,
        DateMode::Between,
    ];

    /// The mode that shows `date`.
    pub fn of(date: &Date) -> DateMode {
        match date {
            Date::Unknown | Date::On(_) => DateMode::Exact,
            Date::Qualified(Qualifier::About, _) => DateMode::About,
            Date::Qualified(Qualifier::Before, _) => DateMode::Before,
            Date::Qualified(Qualifier::After, _) => DateMode::After,
            Date::Between(..) => DateMode::Between,
        }
    }

    pub fn is_range(self) -> bool {
        self == DateMode::Between
    }
}

/// Why the text of a date input is not a valid date.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum DateInputError {
    #[error("the date is not written DD/MM/YYYY, MM/YYYY or YYYY")]
    Format,
    #[error("the year is outside the supported range")]
    Year,
    #[error("the month does not exist")]
    Month,
    #[error("the day does not exist in this month")]
    Day,
    #[error("one of the two dates of the range is missing")]
    MissingBound,
    #[error("the start of the range is after its end")]
    InvertedRange,
}

impl From<DateError> for DateInputError {
    fn from(error: DateError) -> Self {
        match error {
            DateError::YearOutOfRange(_) => DateInputError::Year,
            DateError::InvalidMonth(_) => DateInputError::Month,
            DateError::InvalidDay { .. } => DateInputError::Day,
            DateError::InvertedRange => DateInputError::InvertedRange,
            DateError::DayWithoutMonth | DateError::Malformed(_) => DateInputError::Format,
        }
    }
}

/// The numbers of a numeric date, split on its separators: a year, a month
/// and a year, or a day, a month and a year. Days and months have one or two
/// digits, years up to four. Nothing is checked against a calendar.
enum Numbers {
    Year(i32),
    MonthYear(u8, i32),
    DayMonthYear(u8, u8, i32),
}

fn numbers(text: &str) -> Result<Numbers, DateInputError> {
    let parts: Vec<&str> = text.split(['/', '.', '-']).map(str::trim).collect();
    let number = |part: &str, max_digits: usize| -> Result<u32, DateInputError> {
        let valid = !part.is_empty()
            && part.len() <= max_digits
            && part.bytes().all(|byte| byte.is_ascii_digit());
        if !valid {
            return Err(DateInputError::Format);
        }
        part.parse().map_err(|_| DateInputError::Format)
    };
    let small = |part: &str| -> Result<u8, DateInputError> {
        u8::try_from(number(part, 2)?).map_err(|_| DateInputError::Format)
    };
    let year = |part: &str| -> Result<i32, DateInputError> {
        i32::try_from(number(part, 4)?).map_err(|_| DateInputError::Format)
    };
    match parts.as_slice() {
        [y] => Ok(Numbers::Year(year(y)?)),
        [m, y] => Ok(Numbers::MonthYear(small(m)?, year(y)?)),
        [d, m, y] => Ok(Numbers::DayMonthYear(small(d)?, small(m)?, year(y)?)),
        _ => Err(DateInputError::Format),
    }
}

/// Parses one numeric date. Returns `None` for an empty text.
pub fn parse_partial(text: &str) -> Result<Option<PartialDate>, DateInputError> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    let date = match numbers(text)? {
        Numbers::Year(year) => PartialDate::year_only(year)?,
        Numbers::MonthYear(month, year) => PartialDate::month_year(year, month)?,
        Numbers::DayMonthYear(day, month, year) => PartialDate::exact(year, month, day)?,
    };
    Ok(Some(date))
}

/// The year, month and day of a date written in full, `DD/MM/YYYY` with
/// the separators and digits of [`parse_partial`], not checked against any
/// calendar: a day of another calendar, such as the Julian 29 February
/// 1700, is read too. Returns `None` for an empty text; a date without its
/// day is a [`DateInputError::Format`] error.
pub fn parse_day(text: &str) -> Result<Option<(i32, u8, u8)>, DateInputError> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    match numbers(text)? {
        Numbers::DayMonthYear(day, month, year) => Ok(Some((year, month, day))),
        Numbers::Year(_) | Numbers::MonthYear(..) => Err(DateInputError::Format),
    }
}

/// Whether a numeric date is written in full: its parts are a day, a month
/// and a year of four digits, or a month and such a year, or such a year
/// alone. Else it is still being typed, or in another format.
fn in_full(text: &str) -> bool {
    let digits = |part: &str, lengths: RangeInclusive<usize>| {
        lengths.contains(&part.len()) && part.bytes().all(|byte| byte.is_ascii_digit())
    };
    let parts: Vec<&str> = text.trim().split(['/', '.', '-']).map(str::trim).collect();
    parts.split_last().is_some_and(|(year, others)| {
        digits(year, 4..=4) && others.len() <= 2 && others.iter().all(|part| digits(part, 1..=2))
    })
}

/// Why a numeric date written in full does not exist, such as `36/18/1998`.
/// `None` for a date that exists, and for a text that is not written in full,
/// whose errors wait until the date is saved.
pub fn impossible(text: &str) -> Option<DateInputError> {
    if !in_full(text) {
        return None;
    }
    match parse_partial(text) {
        Err(error @ (DateInputError::Year | DateInputError::Month | DateInputError::Day)) => {
            Some(error)
        }
        _ => None,
    }
}

/// Writes a date the way it is typed: `14/11/1850`, `11/1850` or `1850`.
pub fn format_partial(date: &PartialDate) -> String {
    match (date.day(), date.month()) {
        (Some(day), Some(month)) => format!("{day:02}/{month:02}/{:04}", date.year()),
        (None, Some(month)) => format!("{month:02}/{:04}", date.year()),
        _ => format!("{:04}", date.year()),
    }
}

/// Builds the date typed in an input: its mode and the texts of its first
/// and second fields (the second one only counts for ranges). Empty fields
/// give an unknown date.
pub fn build(mode: DateMode, first: &str, second: &str) -> Result<Date, DateInputError> {
    let start = parse_partial(first)?;
    if mode != DateMode::Between {
        let Some(date) = start else {
            return Ok(Date::Unknown);
        };
        return Ok(match mode {
            DateMode::About => Date::Qualified(Qualifier::About, date),
            DateMode::Before => Date::Qualified(Qualifier::Before, date),
            DateMode::After => Date::Qualified(Qualifier::After, date),
            DateMode::Exact | DateMode::Between => Date::On(date),
        });
    }
    match (start, parse_partial(second)?) {
        (None, None) => Ok(Date::Unknown),
        (Some(start), Some(end)) => Ok(Date::between(start, end)?),
        _ => Err(DateInputError::MissingBound),
    }
}

/// The date of an input being typed (see [`build`]), once each of its fields
/// is empty or written in full. `None` before, as a year may still get more
/// digits, and for a date that cannot be saved.
pub fn build_typed(mode: DateMode, first: &str, second: &str) -> Option<Date> {
    let settled = |text: &str| text.trim().is_empty() || in_full(text);
    if !settled(first) || (mode.is_range() && !settled(second)) {
        return None;
    }
    build(mode, first, second).ok()
}

/// What a date input shows for `date`: its mode and the texts of its two
/// fields.
pub fn texts(date: &Date) -> (DateMode, String, String) {
    let mode = DateMode::of(date);
    match date {
        Date::Unknown => (mode, String::new(), String::new()),
        Date::On(date) | Date::Qualified(_, date) => (mode, format_partial(date), String::new()),
        Date::Between(start, end) => (mode, format_partial(start), format_partial(end)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(text: &str) -> Date {
        text.parse().unwrap()
    }

    #[test]
    fn numeric_dates_are_day_month_year() {
        assert_eq!(
            parse_partial("14/11/1850"),
            Ok(Some(PartialDate::exact(1850, 11, 14).unwrap()))
        );
        assert_eq!(
            parse_partial(" 1.3.1850 "),
            Ok(Some(PartialDate::exact(1850, 3, 1).unwrap()))
        );
        assert_eq!(
            parse_partial("03-1850"),
            Ok(Some(PartialDate::month_year(1850, 3).unwrap()))
        );
        assert_eq!(
            parse_partial("987"),
            Ok(Some(PartialDate::year_only(987).unwrap()))
        );
        assert_eq!(parse_partial("   "), Ok(None));
    }

    #[test]
    fn invalid_numeric_dates_say_why() {
        assert_eq!(parse_partial("14/13/1850"), Err(DateInputError::Month));
        assert_eq!(parse_partial("31/04/1850"), Err(DateInputError::Day));
        assert_eq!(parse_partial("29/02/1900"), Err(DateInputError::Day));
        assert_eq!(parse_partial("0"), Err(DateInputError::Year));
        for text in [
            "1850/11/14",
            "14//1850",
            "abc",
            "1/2/3/4",
            "123/1850",
            "18500",
        ] {
            assert_eq!(parse_partial(text), Err(DateInputError::Format), "{text}");
        }
    }

    #[test]
    fn days_of_any_calendar_are_read() {
        assert_eq!(parse_day("29/2/1700"), Ok(Some((1700, 2, 29))));
        assert_eq!(parse_day(" 01.10.1582 "), Ok(Some((1582, 10, 1))));
        assert_eq!(parse_day(""), Ok(None));
        assert_eq!(parse_day("10/1582"), Err(DateInputError::Format));
        assert_eq!(parse_day("1582"), Err(DateInputError::Format));
        assert_eq!(parse_day("1/1/15822"), Err(DateInputError::Format));
    }

    #[test]
    fn impossible_dates_written_in_full_are_found() {
        assert_eq!(impossible("36/18/1998"), Some(DateInputError::Month));
        assert_eq!(impossible("31/04/1850"), Some(DateInputError::Day));
        assert_eq!(impossible(" 29.2.1900 "), Some(DateInputError::Day));
        assert_eq!(impossible("13-1850"), Some(DateInputError::Month));
        assert_eq!(impossible("0000"), Some(DateInputError::Year));
        assert_eq!(impossible("00/1850"), Some(DateInputError::Month));
        for text in [
            // Dates that exist.
            "14/11/1850",
            "29/02/1904",
            "11/1850",
            "1850",
            // Still being typed: the year may get more digits, and 29
            // February exists in 1904.
            "",
            "36/18/",
            "29/02/190",
            "36/18/199",
            // Another format, told when the date is saved.
            "1850/11/14",
            "123/11/1850",
            "14//1850",
            "1/2/3/1850",
            "18500",
            "abc",
        ] {
            assert_eq!(impossible(text), None, "{text:?}");
        }
    }

    #[test]
    fn dates_being_typed_wait_until_they_are_written_in_full() {
        let exact = |text| build_typed(DateMode::Exact, text, "");
        assert_eq!(exact(""), Some(Date::Unknown));
        assert_eq!(exact("1850"), Some(date("1850")));
        assert_eq!(exact("3/1850"), Some(date("1850-03")));
        for text in ["1", "185", "14/", "14/11/185", "31/02/1850", "abc"] {
            assert_eq!(exact(text), None, "{text:?}");
        }
        assert_eq!(
            build_typed(DateMode::After, "1850", ""),
            Some(date("AFT 1850"))
        );

        let range = |first, second| build_typed(DateMode::Between, first, second);
        assert_eq!(range("1850", "1860"), Some(date("BET 1850 AND 1860")));
        assert_eq!(range("", ""), Some(Date::Unknown));
        for (first, second) in [
            ("1850", ""),
            ("1850", "18"),
            ("18", "1860"),
            ("1860", "1850"),
        ] {
            assert_eq!(range(first, second), None, "{first:?}, {second:?}");
        }
        // The second field only counts for ranges.
        assert_eq!(
            build_typed(DateMode::Exact, "1850", "18"),
            Some(date("1850"))
        );
    }

    #[test]
    fn modes_build_qualified_dates() {
        assert_eq!(build(DateMode::Exact, "", ""), Ok(Date::Unknown));
        assert_eq!(build(DateMode::About, "", "1860"), Ok(Date::Unknown));
        assert_eq!(build(DateMode::Exact, "11/1850", ""), Ok(date("1850-11")));
        assert_eq!(build(DateMode::About, "1850", ""), Ok(date("ABT 1850")));
        assert_eq!(
            build(DateMode::Before, "3/1850", ""),
            Ok(date("BEF 1850-03"))
        );
        assert_eq!(
            build(DateMode::After, "2/3/1850", ""),
            Ok(date("AFT 1850-03-02"))
        );
        assert_eq!(
            build(DateMode::Between, "1850", "05/1860"),
            Ok(date("BET 1850 AND 1860-05"))
        );
        assert_eq!(build(DateMode::Between, "", ""), Ok(Date::Unknown));
        assert_eq!(
            build(DateMode::Between, "1850", ""),
            Err(DateInputError::MissingBound)
        );
        assert_eq!(
            build(DateMode::Between, "1860", "1850"),
            Err(DateInputError::InvertedRange)
        );
    }

    #[test]
    fn texts_round_trip_through_build() {
        for canonical in [
            "",
            "1850",
            "1850-03",
            "1850-03-14",
            "ABT 1850",
            "BEF 1850-03",
            "AFT 0987-03-14",
            "BET 1850 AND 1860-05",
        ] {
            let original = date(canonical);
            let (mode, first, second) = texts(&original);
            assert_eq!(build(mode, &first, &second), Ok(original), "{canonical:?}");
        }
        assert_eq!(
            texts(&date("1850-03-04")),
            (DateMode::Exact, "04/03/1850".into(), String::new())
        );
    }
}
