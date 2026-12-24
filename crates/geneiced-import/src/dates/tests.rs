use super::*;

use ImportIssue::{
    DateNotUnderstood, DateQualifierChanged, JulianDateConverted, JulianDateKept,
    RepublicanDateConverted,
};

fn date(text: &str) -> Date {
    text.parse().unwrap()
}

#[track_caller]
fn check(text: &str, expected: &str, issues: &[ImportIssue]) {
    let read = read_date(text);
    assert_eq!(read.date, date(expected), "{text:?}");
    assert_eq!(read.issues, issues, "{text:?}");
}

#[track_caller]
fn not_understood(text: &str) {
    assert_eq!(
        read_date(text),
        ReadDate {
            date: Date::Unknown,
            issues: vec![DateNotUnderstood],
        },
        "{text:?}"
    );
}

#[test]
fn gregorian_dates_are_read_as_they_are() {
    check("14 NOV 1850", "1850-11-14", &[]);
    check("NOV 1850", "1850-11", &[]);
    check("1850", "1850", &[]);
    check("987", "0987", &[]);
    check("  14   nov 1850 ", "1850-11-14", &[]);
    check("@#DGREGORIAN@ 2 JAN 1900", "1900-01-02", &[]);
    check("ABT 1850", "ABT 1850", &[]);
    check("BEF 3 MAR 1850", "BEF 1850-03-03", &[]);
    check("AFT 1850", "AFT 1850", &[]);
    check("BET 1840 AND 1845", "BET 1840 AND 1845", &[]);
    check(
        "BET JAN 1840 AND 5 JUN 1845",
        "BET 1840-01 AND 1845-06-05",
        &[],
    );
    assert_eq!(
        read_date(""),
        ReadDate {
            date: Date::Unknown,
            issues: Vec::new(),
        }
    );
}

#[test]
fn qualifiers_without_equivalent_take_the_closest_one() {
    check("CAL 1850", "ABT 1850", &[DateQualifierChanged]);
    check("EST JUN 1850", "ABT 1850-06", &[DateQualifierChanged]);
    check(
        "FROM 1840 TO 1845",
        "BET 1840 AND 1845",
        &[DateQualifierChanged],
    );
    check("FROM 1840", "AFT 1840", &[DateQualifierChanged]);
    check("TO 3 MAR 1845", "BEF 1845-03-03", &[DateQualifierChanged]);
    check(
        "INT 14 NOV 1850 (the day after Saint Martin)",
        "1850-11-14",
        &[DateQualifierChanged],
    );
    // A dual year keeps the later year.
    check("1699/00", "1700", &[DateQualifierChanged]);
    check("12 FEB 1709/10", "1710-02-12", &[DateQualifierChanged]);
    check("1699/1700", "1700", &[DateQualifierChanged]);
}

#[test]
fn julian_dates_are_converted_when_they_have_a_day() {
    // The day before the Gregorian reform.
    check(
        "@#DJULIAN@ 4 OCT 1582",
        "1582-10-14",
        &[JulianDateConverted],
    );
    // Ten days apart from March 1500, nine before.
    check(
        "@#DJULIAN@ 1 MAR 1500",
        "1500-03-11",
        &[JulianDateConverted],
    );
    check(
        "@#DJULIAN@ 1 JAN 1500",
        "1500-01-10",
        &[JulianDateConverted],
    );
    // 1500 is a leap year in the Julian calendar only.
    check(
        "@#DJULIAN@ 29 FEB 1500",
        "1500-03-10",
        &[JulianDateConverted],
    );
    check(
        "ABT @#DJULIAN@ 3 MAR 1550",
        "ABT 1550-03-13",
        &[JulianDateConverted],
    );
    check(
        "CAL @#DJULIAN@ 3 MAR 1550",
        "ABT 1550-03-13",
        &[DateQualifierChanged, JulianDateConverted],
    );
    check(
        "BET @#DJULIAN@ 1 JAN 1500 AND @#DJULIAN@ 1 JAN 1510",
        "BET 1500-01-10 AND 1510-01-11",
        &[JulianDateConverted],
    );
}

#[test]
fn julian_months_and_years_are_kept() {
    check("@#DJULIAN@ 1520", "1520", &[JulianDateKept]);
    check("@#DJULIAN@ 987", "0987", &[JulianDateKept]);
    check("@#DJULIAN@ JUN 1520", "1520-06", &[JulianDateKept]);
    check("ABT @#DJULIAN@ 1520", "ABT 1520", &[JulianDateKept]);
    check(
        "BET @#DJULIAN@ 987 AND @#DJULIAN@ 990",
        "BET 0987 AND 0990",
        &[JulianDateKept],
    );
    check(
        "BET @#DJULIAN@ 1500 AND @#DJULIAN@ 2 FEB 1510",
        "BET 1500 AND 1510-02-12",
        &[JulianDateKept, JulianDateConverted],
    );
}

#[test]
fn republican_dates_are_converted() {
    let converted = &[RepublicanDateConverted];
    check("@#DFRENCH R@ 1 VEND 1", "1792-09-22", converted);
    check("@#DFRENCH R@ 9 THER 2", "1794-07-27", converted);
    check("@#DFRENCH R@ 18 BRUM 8", "1799-11-09", converted);
    check("@#DFRENCH R@ 1 VEND 12", "1803-09-24", converted);
    check("@#DFRENCH R@ 1 VEND 14", "1805-09-23", converted);
    // Year III had six complementary days.
    check("@#DFRENCH R@ 1 COMP 3", "1795-09-17", converted);
    check("@#DFRENCH R@ 6 COMP 3", "1795-09-22", converted);
    not_understood("@#DFRENCH R@ 6 COMP 2");
    not_understood("@#DFRENCH R@ 31 VEND 2");
    // A month or a year covers its days.
    check(
        "@#DFRENCH R@ VEND 2",
        "BET 1793-09-22 AND 1793-10-21",
        converted,
    );
    check(
        "@#DFRENCH R@ 12",
        "BET 1803-09-24 AND 1804-09-22",
        converted,
    );
    check("BEF @#DFRENCH R@ VEND 2", "BEF 1793-09-22", converted);
    check("AFT @#DFRENCH R@ VEND 2", "AFT 1793-10-21", converted);
    check("@#dfrench r@ 18 brum 8", "1799-11-09", converted);
}

#[test]
fn calendars_are_read_as_gedcom_7_names_them() {
    check("GREGORIAN 2 JAN 1900", "1900-01-02", &[]);
    check("JULIAN 1 MAR 1500", "1500-03-11", &[JulianDateConverted]);
    check("ABT JULIAN 1520", "ABT 1520", &[JulianDateKept]);
    check(
        "BET JULIAN 1 JAN 1500 AND GREGORIAN 1510",
        "BET 1500-01-10 AND 1510",
        &[JulianDateConverted],
    );
    check(
        "FRENCH_R 18 BRUM 8",
        "1799-11-09",
        &[RepublicanDateConverted],
    );
    not_understood("HEBREW 1 TSH 5600");
    not_understood("JULIAN 44 BCE");
    not_understood("JULIAN 15 MAR 44 BCE");
    not_understood("JULIAN");
}

#[test]
fn other_dates_are_not_understood() {
    not_understood("(the year of the great frost)");
    not_understood("@#DHEBREW@ 1 TSH 5600");
    not_understood("@#DROMAN@ 1 JAN 700");
    not_understood("1850 B.C.");
    not_understood("31 FEB 1850");
    not_understood("14 BRUM 1850");
    not_understood("BET 1850 AND 1840");
    not_understood("BET 1850");
    not_understood("ABT");
    not_understood("14 NOV");
    not_understood("1 2 3 4");
    not_understood("0");
    not_understood("10000");
    not_understood("@#DJULIAN@ 30 FEB 1500");
}
