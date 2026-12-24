//! GEDCOM dates, read into Geneiced dates: the syntax of GEDCOM 5.5.1, also
//! written by Heredis (`@#DJULIAN@ 14 MAR 1700`), and that of GEDCOM 7
//! (`JULIAN 14 MAR 1700`).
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

use geneiced_core::{Date, ImportIssue, JulianDate, PartialDate, Qualifier, RepublicanDate};

/// A date read from an imported file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadDate {
    pub date: Date,
    /// What the import could not read or had to change, each at most once,
    /// in the order met.
    pub issues: Vec<ImportIssue>,
}

/// Reads a GEDCOM date. An empty text is an unknown date, with no issue.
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

/// A date of one calendar: `[calendar] [[day] month] year`.
fn point(tokens: &[&str], issues: &mut Issues) -> Option<Point> {
    let (calendar, tokens) = match tokens.split_first()? {
        (&("@#DGREGORIAN@" | "GREGORIAN"), rest) => (Calendar::Gregorian, rest),
        (&("@#DJULIAN@" | "JULIAN"), rest) => (Calendar::Julian, rest),
        (&("@#DFRENCH_R@" | "FRENCH_R"), rest) => (Calendar::Republican, rest),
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
            let year: u16 = digits(year)?;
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
    JulianDate::new(year, month, day).ok()?.to_gregorian()
}

fn republican(year: u16, month: Option<u8>, day: Option<u8>) -> Option<Point> {
    let exact = |month: u8, day: u8| RepublicanDate::new(year, month, day).ok()?.to_gregorian();
    let last_day = |month: u8| RepublicanDate::days_in_month(year, month);
    match (month, day) {
        (Some(month), Some(day)) => exact(month, day).map(Point::Partial),
        (Some(month), None) => Some(Point::Span(
            exact(month, 1)?,
            exact(month, last_day(month))?,
        )),
        (None, None) => {
            let complementary = RepublicanDate::COMPLEMENTARY;
            Some(Point::Span(
                exact(1, 1)?,
                exact(complementary, last_day(complementary))?,
            ))
        }
        (None, Some(_)) => None,
    }
}

#[cfg(test)]
mod tests;
