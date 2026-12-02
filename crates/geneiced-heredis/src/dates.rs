//! Heredis dates: GEDCOM 5.5.1 date text, read into Geneiced dates.
//!
//! Geneiced dates are Gregorian, exact or vague (about, before, after,
//! between). What has no exact equivalent is changed into the closest date
//! and reported as an [`ImportIssue`], so that the user can check it:
//!
//! - `CAL` and `EST` become "about", `FROM … TO …` "between", `FROM` "after"
//!   and `TO` "before"; an interpreted date (`INT … (text)`) keeps its date;
//!   a dual year (`1699/00`) keeps the later year;
//! - a Julian date with a day is converted to the Gregorian calendar; known
//!   to the month or the year only, it is kept as it is;
//! - a French republican date is converted: a day to that day, a month or a
//!   year to the days it covers;
//! - anything else (a date phrase alone, the Hebrew calendar, a year before
//!   the common era, an impossible day) is not understood: the date is
//!   unknown.

use geneiced_core::date::days_from_civil;
use geneiced_core::{Date, ImportIssue, PartialDate, Qualifier};

/// A date read from a Heredis file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadDate {
    pub date: Date,
    /// What the import could not read or had to change, each at most once,
    /// in the order met.
    pub issues: Vec<ImportIssue>,
}

/// Reads a GEDCOM 5.5.1 date as Heredis writes it. An empty text is an
/// unknown date, with no issue.
pub fn read_date(text: &str) -> ReadDate {
    let normalized = text
        .trim()
        .to_uppercase()
        .replace("@#DFRENCH R@", "@#DFRENCH_R@");
    let tokens: Vec<&str> = normalized.split_whitespace().collect();
    if tokens.is_empty() {
        return ReadDate {
            date: Date::Unknown,
            issues: Vec::new(),
        };
    }
    let mut issues = Issues::default();
    match parse_value(&tokens, &mut issues) {
        Some(date) => ReadDate {
            date,
            issues: issues.0,
        },
        None => ReadDate {
            date: Date::Unknown,
            issues: vec![ImportIssue::DateNotUnderstood],
        },
    }
}

#[derive(Debug, Default)]
struct Issues(Vec<ImportIssue>);

impl Issues {
    fn add(&mut self, issue: ImportIssue) {
        if !self.0.contains(&issue) {
            self.0.push(issue);
        }
    }
}

/// A calendar date read as a Gregorian date: a day, month or year, or the
/// exact days a republican month or year covers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Point {
    Partial(PartialDate),
    Span(PartialDate, PartialDate),
}

impl Point {
    fn start(self) -> PartialDate {
        match self {
            Point::Partial(date) | Point::Span(date, _) => date,
        }
    }

    fn end(self) -> PartialDate {
        match self {
            Point::Partial(date) | Point::Span(_, date) => date,
        }
    }
}

fn parse_value(tokens: &[&str], issues: &mut Issues) -> Option<Date> {
    let (first, rest) = tokens.split_first()?;
    match *first {
        "ABT" => qualified(Qualifier::About, rest, issues),
        "CAL" | "EST" => {
            issues.add(ImportIssue::DateQualifierChanged);
            qualified(Qualifier::About, rest, issues)
        }
        "BEF" => qualified(Qualifier::Before, rest, issues),
        "AFT" => qualified(Qualifier::After, rest, issues),
        "BET" => {
            let and = rest.iter().position(|token| *token == "AND")?;
            between(&rest[..and], &rest[and + 1..], issues)
        }
        "FROM" => {
            issues.add(ImportIssue::DateQualifierChanged);
            match rest.iter().position(|token| *token == "TO") {
                Some(to) => between(&rest[..to], &rest[to + 1..], issues),
                None => qualified(Qualifier::After, rest, issues),
            }
        }
        "TO" => {
            issues.add(ImportIssue::DateQualifierChanged);
            qualified(Qualifier::Before, rest, issues)
        }
        "INT" => {
            // The phrase in brackets explains the date: it is dropped.
            issues.add(ImportIssue::DateQualifierChanged);
            let phrase = rest
                .iter()
                .position(|token| token.starts_with('('))
                .unwrap_or(rest.len());
            plain(&rest[..phrase], issues)
        }
        _ => plain(tokens, issues),
    }
}

fn plain(tokens: &[&str], issues: &mut Issues) -> Option<Date> {
    match point(tokens, issues)? {
        Point::Partial(date) => Some(Date::On(date)),
        Point::Span(start, end) => Date::between(start, end).ok(),
    }
}

fn qualified(qualifier: Qualifier, tokens: &[&str], issues: &mut Issues) -> Option<Date> {
    let point = point(tokens, issues)?;
    // A span is before its first day, after its last one, about its start.
    let date = match qualifier {
        Qualifier::After => point.end(),
        Qualifier::About | Qualifier::Before => point.start(),
    };
    Some(Date::Qualified(qualifier, date))
}

fn between(first: &[&str], second: &[&str], issues: &mut Issues) -> Option<Date> {
    let start = point(first, issues)?.start();
    let end = point(second, issues)?.end();
    Date::between(start, end).ok()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Calendar {
    Gregorian,
    Julian,
    Republican,
}

/// A date of one calendar: `[escape] [[day] month] year`.
fn point(tokens: &[&str], issues: &mut Issues) -> Option<Point> {
    let (calendar, tokens) = match tokens.split_first()? {
        (&"@#DGREGORIAN@", rest) => (Calendar::Gregorian, rest),
        (&"@#DJULIAN@", rest) => (Calendar::Julian, rest),
        (&"@#DFRENCH_R@", rest) => (Calendar::Republican, rest),
        (escape, _) if escape.starts_with("@#") => return None,
        _ => (Calendar::Gregorian, tokens),
    };
    let (day, month, year) = match tokens {
        [year] => (None, None, *year),
        [month, year] => (None, Some(*month), *year),
        [day, month, year] => (Some(day_number(day)?), Some(*month), *year),
        _ => return None,
    };
    match calendar {
        Calendar::Gregorian | Calendar::Julian => {
            let month = match month {
                Some(name) => Some(gregorian_month(name)?),
                None => None,
            };
            let year = year_number(year, issues)?;
            match (calendar, month, day) {
                (Calendar::Julian, Some(month), Some(day)) => {
                    // Checked by the Julian rules: 29 February 1500 exists.
                    issues.add(ImportIssue::JulianDateConverted);
                    julian_to_gregorian(year, month, day).map(Point::Partial)
                }
                (Calendar::Julian, ..) => {
                    // Known to the month or the year: off by a few days at
                    // most.
                    issues.add(ImportIssue::JulianDateKept);
                    PartialDate::new(year, month, day).ok().map(Point::Partial)
                }
                _ => PartialDate::new(year, month, day).ok().map(Point::Partial),
            }
        }
        Calendar::Republican => {
            issues.add(ImportIssue::RepublicanDateConverted);
            let year: i64 = digits(year)?;
            let month = match month {
                Some(name) => Some(republican_month(name)?),
                None => None,
            };
            republican(year, month, day)
        }
    }
}

fn digits<T: std::str::FromStr>(text: &str) -> Option<T> {
    if text.is_empty() || !text.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    text.parse().ok()
}

fn day_number(text: &str) -> Option<u8> {
    digits(text)
}

/// A year, or a dual year (`1699/00` or `1699/1700`), whose later year is
/// kept.
fn year_number(text: &str, issues: &mut Issues) -> Option<i32> {
    let Some((year, alternate_digits)) = text.split_once('/') else {
        return digits(text);
    };
    let year: i32 = digits(year)?;
    let alternate: i32 = digits(alternate_digits)?;
    let width = u32::try_from(alternate_digits.len()).ok()?;
    let later = if alternate >= year {
        alternate
    } else {
        // `1699/00`: the last digits of the following year.
        let scale = 10_i32.checked_pow(width)?;
        let later = year - year.rem_euclid(scale) + alternate;
        if later > year { later } else { later + scale }
    };
    issues.add(ImportIssue::DateQualifierChanged);
    Some(later)
}

const GREGORIAN_MONTHS: [&str; 12] = [
    "JAN", "FEB", "MAR", "APR", "MAY", "JUN", "JUL", "AUG", "SEP", "OCT", "NOV", "DEC",
];

/// The twelve months of 30 days, then the complementary days (`COMP`).
const REPUBLICAN_MONTHS: [&str; 13] = [
    "VEND", "BRUM", "FRIM", "NIVO", "PLUV", "VENT", "GERM", "FLOR", "PRAI", "MESS", "THER", "FRUC",
    "COMP",
];

fn gregorian_month(name: &str) -> Option<u8> {
    month_index(&GREGORIAN_MONTHS, name)
}

fn republican_month(name: &str) -> Option<u8> {
    month_index(&REPUBLICAN_MONTHS, name)
}

fn month_index(months: &[&str], name: &str) -> Option<u8> {
    let index = months.iter().position(|month| *month == name)?;
    u8::try_from(index + 1).ok()
}

/// The Gregorian day of a Julian date, or `None` when the day does not exist
/// in the Julian calendar or the result is out of the supported years.
fn julian_to_gregorian(year: i32, month: u8, day: u8) -> Option<PartialDate> {
    let leap = year % 4 == 0;
    let days_in_month = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return None,
    };
    if day == 0 || day > days_in_month {
        return None;
    }
    // Julian day number of the date (valid for years after -4800), then the
    // day number since 1970-01-01, Julian day 2,440,588.
    let (year, month, day) = (i64::from(year), i64::from(month), i64::from(day));
    let shift = (14 - month) / 12;
    let shifted_year = year + 4800 - shift;
    let shifted_month = month + 12 * shift - 3;
    let julian_day =
        day + (153 * shifted_month + 2) / 5 + 365 * shifted_year + shifted_year / 4 - 32_083;
    PartialDate::from_day_number(julian_day - 2_440_588)
}

/// Whether a republican year has six complementary days. The calendar was
/// in use from year I to year XIV, when years III, VII and XI were leap
/// years; later years (the Paris Commune used year LXXIX) follow the rule
/// proposed by Romme, like the Gregorian one.
fn republican_leap(year: i64) -> bool {
    if year <= 14 {
        matches!(year, 3 | 7 | 11)
    } else {
        year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) && year % 4000 != 0
    }
}

/// Day number (since 1970-01-01) of the first day of a republican year.
fn republican_year_start(year: i64) -> Option<i64> {
    // Year I began on 22 September 1792. The calendar has no year before.
    if !(1..=2000).contains(&year) {
        return None;
    }
    let mut start = days_from_civil(1792, 9, 22);
    for earlier in 1..year {
        start += if republican_leap(earlier) { 366 } else { 365 };
    }
    Some(start)
}

fn republican(year: i64, month: Option<u8>, day: Option<u8>) -> Option<Point> {
    let start = republican_year_start(year)?;
    let complementary_days = if republican_leap(year) { 6 } else { 5 };
    let days_in = |month: u8| {
        if month == 13 { complementary_days } else { 30 }
    };
    let day_of_year = |month: u8, day: u8| i64::from(month - 1) * 30 + i64::from(day) - 1;
    let exact = |offset: i64| PartialDate::from_day_number(start + offset);
    match (month, day) {
        (Some(month), Some(day)) => {
            if day == 0 || day > days_in(month) {
                return None;
            }
            exact(day_of_year(month, day)).map(Point::Partial)
        }
        (Some(month), None) => Some(Point::Span(
            exact(day_of_year(month, 1))?,
            exact(day_of_year(month, days_in(month)))?,
        )),
        (None, None) => Some(Point::Span(
            exact(0)?,
            exact(day_of_year(13, complementary_days))?,
        )),
        (None, Some(_)) => None,
    }
}

#[cfg(test)]
mod tests;
