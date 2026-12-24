//! The calendar converters of the Tools menu, in a band at the top of the
//! page, in its tone with a line under it: a republican or Julian date on
//! one side, the Gregorian date on the other, centred.
//!
//! Both sides can be edited, and each follows the other at once. A
//! republican date is chosen in three lists (day, month, year I to XIV);
//! Julian and Gregorian dates are typed and written `DD/MM/YYYY`.

use geneiced_core::calendar::CalendarError;
use geneiced_core::date_input::{self, DateInputError};
use geneiced_core::{Date, JulianDate, PartialDate, RepublicanDate};
use geneiced_i18n::{Localizer, MessageId, msg};
use iced::widget::{button, column, container, row, rule, space, text, text_input, tooltip};
use iced::{Alignment, Element, Length};

use crate::band::Band;
use crate::select::select;
use crate::{icons, theme};

/// The field where a Julian date is typed.
pub const JULIAN_INPUT: &str = "converter-julian";
/// The field where a Gregorian date is typed.
pub const GREGORIAN_INPUT: &str = "converter-gregorian";
/// Height of the band, fixed so that the pages can place what floats over
/// them under it.
const HEIGHT: f32 = 44.0;
const FIELD_TEXT_SIZE: f32 = 14.0;
const DATE_WIDTH: f32 = 120.0;
/// Space between the parts of the band.
const SPACING: f32 = 12.0;

/// The calendar converted to and from the Gregorian calendar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Calendar {
    /// The French republican calendar.
    Republican,
    Julian,
}

#[derive(Debug, Clone)]
pub enum Message {
    /// A day of the republican date was chosen.
    Day(u8),
    /// A month of the republican date, or its complementary days.
    Month(u8),
    Year(u16),
    /// The Julian date was typed.
    Julian(String),
    /// The Gregorian date was typed.
    Gregorian(String),
    Close,
}

/// What the application does after a message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    None,
    Close,
}

/// Why the side edited last gives no date on the other side.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Problem {
    /// The text is not a full date yet.
    Incomplete,
    /// The text is not a date.
    Invalid(DateInputError),
    /// The day has no equivalent in the other calendar.
    NoEquivalent,
    /// The Gregorian day is outside the years of the republican lists.
    OutsideLists,
}

/// A converter and the dates of its two sides.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Converter {
    calendar: Calendar,
    /// The republican date of the lists, kept while they are blank.
    republican: RepublicanDate,
    /// Whether the lists are blank: the Gregorian date typed has no
    /// republican date they offer.
    lists_blank: bool,
    /// The Julian date, typed or converted.
    julian: String,
    /// The Gregorian date, typed or converted.
    gregorian: String,
    /// Why the side edited last gives no date on the other side.
    problem: Option<Problem>,
}

impl Converter {
    pub fn new(calendar: Calendar) -> Self {
        let mut converter = Self {
            calendar,
            republican: RepublicanDate::FIRST,
            lists_blank: false,
            julian: String::new(),
            gregorian: String::new(),
            problem: None,
        };
        if calendar == Calendar::Republican {
            converter.follow_lists();
        }
        converter
    }

    pub fn calendar(&self) -> Calendar {
        self.calendar
    }

    /// The field to focus when the converter opens: the Julian date, the
    /// republican one being chosen in lists.
    pub fn first_input(&self) -> Option<&'static str> {
        match self.calendar {
            Calendar::Julian => Some(JULIAN_INPUT),
            Calendar::Republican => None,
        }
    }

    pub fn update(&mut self, message: Message) -> Action {
        let date = self.republican;
        match message {
            Message::Day(day) => self.choose(date.year(), date.month(), day),
            Message::Month(month) => self.choose(date.year(), month, date.day()),
            Message::Year(year) => self.choose(year, date.month(), date.day()),
            Message::Julian(text) => self.type_julian(text),
            Message::Gregorian(text) => self.type_gregorian(text),
            Message::Close => return Action::Close,
        }
        Action::None
    }

    /// Chooses a republican date, its day kept within the month. Blank
    /// lists show the date chosen before, with this change.
    fn choose(&mut self, year: u16, month: u8, day: u8) {
        let day = day.clamp(1, RepublicanDate::days_in_month(year, month).max(1));
        if let Ok(date) = RepublicanDate::new(year, month, day) {
            self.republican = date;
        }
        self.lists_blank = false;
        self.follow_lists();
    }

    /// Writes the Gregorian date of the lists.
    fn follow_lists(&mut self) {
        match self.republican.to_gregorian() {
            Some(date) => {
                self.gregorian = written(&date);
                self.problem = None;
            }
            None => {
                self.gregorian.clear();
                self.problem = Some(Problem::NoEquivalent);
            }
        }
    }

    fn type_julian(&mut self, text: String) {
        let gregorian = read(&text).and_then(|numbers| {
            numbers
                .map(|(year, month, day)| {
                    JulianDate::new(year, month, day)
                        .map_err(|error| Problem::Invalid(input_error(error)))?
                        .to_gregorian()
                        .ok_or(Problem::NoEquivalent)
                })
                .transpose()
        });
        self.julian = text;
        self.problem = gregorian.as_ref().err().copied();
        self.gregorian = match gregorian {
            Ok(Some(date)) => written(&date),
            Ok(None) | Err(_) => String::new(),
        };
    }

    fn type_gregorian(&mut self, text: String) {
        let date = read(&text).and_then(|numbers| {
            numbers
                .map(|(year, month, day)| {
                    PartialDate::exact(year, month, day)
                        .map_err(|error| Problem::Invalid(error.into()))
                })
                .transpose()
        });
        self.gregorian = text;
        match self.calendar {
            Calendar::Julian => {
                let julian = date.and_then(|date| {
                    date.map(|date| JulianDate::from_gregorian(&date).ok_or(Problem::NoEquivalent))
                        .transpose()
                });
                self.problem = julian.as_ref().err().copied();
                self.julian = match julian {
                    Ok(Some(date)) => numbers(date.year(), date.month(), date.day()),
                    Ok(None) | Err(_) => String::new(),
                };
            }
            Calendar::Republican => {
                let republican = date.and_then(|date| {
                    date.map(|date| {
                        RepublicanDate::from_gregorian(&date)
                            .filter(|date| RepublicanDate::OFFICIAL_YEARS.contains(&date.year()))
                            .ok_or(Problem::OutsideLists)
                    })
                    .transpose()
                });
                self.problem = republican.as_ref().err().copied();
                match republican {
                    Ok(Some(date)) => {
                        self.republican = date;
                        self.lists_blank = false;
                    }
                    Ok(None) | Err(_) => self.lists_blank = true,
                }
            }
        }
    }

    /// The band of the converter, with `wrap` turning its messages into the
    /// application's.
    pub fn band<'a, M: Clone + 'a>(
        &'a self,
        l: &'a Localizer,
        wrap: fn(Message) -> M,
    ) -> Band<'a, M> {
        let content: Element<'a, Message> = self.view(l);
        Band {
            content: content.map(wrap),
            height: HEIGHT,
        }
    }

    fn view<'a>(&'a self, l: &'a Localizer) -> Element<'a, Message> {
        let (label, other) = match self.calendar {
            Calendar::Republican => (msg::CONVERTER_REPUBLICAN, self.republican_lists(l)),
            Calendar::Julian => (
                msg::CONVERTER_JULIAN,
                date_field(l, JULIAN_INPUT, &self.julian, Message::Julian),
            ),
        };
        let gregorian = date_field(l, GREGORIAN_INPUT, &self.gregorian, Message::Gregorian);
        let close = tooltip(
            button(icons::close(theme::muted_text))
                .padding(6)
                .style(button::text)
                .on_press(Message::Close),
            container(text(l.text(msg::CONVERTER_CLOSE)).size(13))
                .padding(6)
                .style(theme::panel),
            tooltip::Position::Bottom,
        );
        let sides = row![
            side(l, label, other),
            text("↔").size(15).style(theme::muted),
            side(l, msg::CONVERTER_GREGORIAN, gregorian),
        ]
        .spacing(SPACING)
        .align_y(Alignment::Center);
        // What follows the sides takes as much room as what is before them,
        // so that they stay centred whatever the message says.
        let mut after = row![]
            .spacing(SPACING)
            .width(Length::Fill)
            .align_y(Alignment::Center);
        if let Some(problem) = self.problem {
            let style = match problem {
                Problem::Incomplete => theme::muted,
                Problem::Invalid(_) | Problem::NoEquivalent | Problem::OutsideLists => {
                    theme::error_text
                }
            };
            after = after.push(text(explain(l, problem)).size(13).style(style));
        }
        let after = after.push(space::horizontal()).push(close);
        column![
            container(
                row![space::horizontal(), sides, after]
                    .spacing(SPACING)
                    .align_y(Alignment::Center)
            )
            .padding([6, 12])
            .height(Length::Fill)
            .width(Length::Fill)
            .align_y(Alignment::Center)
            .style(theme::band),
            rule::horizontal(1).style(theme::separator),
        ]
        .height(Length::Fixed(HEIGHT))
        .into()
    }

    /// The day, month and year lists of a republican date, blank when the
    /// Gregorian date typed has none.
    fn republican_lists<'a>(&self, l: &Localizer) -> Element<'a, Message> {
        let date = self.republican;
        let days: Vec<Choice<u8>> = (1..=RepublicanDate::days_in_month(date.year(), date.month()))
            .map(|day| Choice::new(day, day.to_string()))
            .collect();
        let months: Vec<Choice<u8>> = (1..=RepublicanDate::COMPLEMENTARY)
            .map(|month| Choice::new(month, l.republican_month(month)))
            .collect();
        let years: Vec<Choice<u16>> = RepublicanDate::OFFICIAL_YEARS
            .map(|year| Choice::new(year, l.republican_year(year)))
            .collect();
        let shown = |choices: &[Choice<u8>], value: u8| {
            choices
                .iter()
                .find(|choice| choice.value == value && !self.lists_blank)
                .cloned()
        };
        let day = shown(&days, date.day());
        let month = shown(&months, date.month());
        let year = years
            .iter()
            .find(|choice| choice.value == date.year() && !self.lists_blank)
            .cloned();
        row![
            select(days, day, |choice: Choice<u8>| Message::Day(choice.value))
                .padding([4, 8])
                .text_size(FIELD_TEXT_SIZE)
                .width(Length::Fixed(64.0)),
            select(months, month, |choice: Choice<u8>| Message::Month(
                choice.value
            ))
            .padding([4, 8])
            .text_size(FIELD_TEXT_SIZE)
            .width(Length::Fixed(190.0)),
            select(years, year, |choice: Choice<u16>| Message::Year(
                choice.value
            ))
            .padding([4, 8])
            .text_size(FIELD_TEXT_SIZE)
            .width(Length::Fixed(110.0)),
        ]
        .spacing(6)
        .into()
    }
}

/// An entry of a list, shown with a label.
#[derive(Debug, Clone, PartialEq)]
struct Choice<T> {
    value: T,
    label: String,
}

impl<T> Choice<T> {
    fn new(value: T, label: String) -> Self {
        Self { value, label }
    }
}

impl<T> std::fmt::Display for Choice<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.label)
    }
}

/// A side of the converter: the name of its calendar, then its date.
fn side<'a>(l: &Localizer, label: MessageId, date: Element<'a, Message>) -> Element<'a, Message> {
    row![text(l.text(label)).size(13).style(theme::muted), date]
        .spacing(8)
        .align_y(Alignment::Center)
        .into()
}

fn date_field<'a>(
    l: &Localizer,
    id: &'static str,
    value: &'a str,
    on_input: fn(String) -> Message,
) -> Element<'a, Message> {
    text_input(&l.text(msg::DATE_INPUT_PLACEHOLDER), value)
        .id(id)
        .on_input(on_input)
        .padding([4, 8])
        .size(FIELD_TEXT_SIZE)
        .width(Length::Fixed(DATE_WIDTH))
        .style(theme::list_input)
        .into()
}

/// The day of a typed date, `None` for an empty text.
fn read(text: &str) -> Result<Option<(i32, u8, u8)>, Problem> {
    date_input::parse_day(text).map_err(|error| match error {
        DateInputError::Format => Problem::Incomplete,
        error => Problem::Invalid(error),
    })
}

/// A day written `DD/MM/YYYY`.
fn numbers(year: i32, month: u8, day: u8) -> String {
    format!("{day:02}/{month:02}/{year:04}")
}

/// A Gregorian day written `DD/MM/YYYY`.
fn written(date: &PartialDate) -> String {
    numbers(
        date.year(),
        date.month().unwrap_or(1),
        date.day().unwrap_or(1),
    )
}

fn input_error(error: CalendarError) -> DateInputError {
    match error {
        CalendarError::Year => DateInputError::Year,
        CalendarError::Month => DateInputError::Month,
        CalendarError::Day => DateInputError::Day,
    }
}

fn explain(l: &Localizer, problem: Problem) -> String {
    match problem {
        Problem::Incomplete => l.text(msg::CONVERTER_FULL_DATE),
        Problem::Invalid(error) => crate::tree_page::date_error(l, error),
        Problem::NoEquivalent => l.text(msg::CONVERTER_NO_EQUIVALENT),
        Problem::OutsideLists => {
            // From 1 Vendémiaire of the first year to the eve of the year
            // after the last.
            let first = *RepublicanDate::OFFICIAL_YEARS.start();
            let after = RepublicanDate::OFFICIAL_YEARS.end() + 1;
            let day = |number: Option<i64>| {
                number
                    .and_then(PartialDate::from_day_number)
                    .map_or_else(String::new, |date| l.date(&Date::On(date)))
            };
            l.format(
                msg::CONVERTER_OUTSIDE_REPUBLICAN,
                &[
                    ("start", day(RepublicanDate::year_start(first)).into()),
                    (
                        "end",
                        day(RepublicanDate::year_start(after).map(|day| day - 1)).into(),
                    ),
                ],
            )
        }
    }
}

#[cfg(test)]
impl Converter {
    pub fn gregorian(&self) -> &str {
        &self.gregorian
    }
}

#[cfg(test)]
mod tests {
    use geneiced_core::Language;

    use super::*;

    fn typed(calendar: Calendar, message: fn(String) -> Message, text: &str) -> Converter {
        let mut converter = Converter::new(calendar);
        converter.update(message(text.to_owned()));
        converter
    }

    #[test]
    fn republican_dates_become_gregorian_dates() {
        let mut converter = Converter::new(Calendar::Republican);
        assert_eq!(converter.first_input(), None);
        assert_eq!(converter.gregorian, "22/09/1792");
        converter.update(Message::Year(2));
        converter.update(Message::Month(11));
        converter.update(Message::Day(9));
        assert_eq!(converter.gregorian, "27/07/1794");
        assert_eq!(converter.problem, None);
    }

    #[test]
    fn the_day_stays_within_the_complementary_days() {
        let mut converter = Converter::new(Calendar::Republican);
        converter.update(Message::Day(30));
        converter.update(Message::Month(RepublicanDate::COMPLEMENTARY));
        // Year I has five complementary days.
        assert_eq!(converter.republican.day(), 5);
        converter.update(Message::Year(3));
        converter.update(Message::Day(6));
        assert_eq!(converter.gregorian, "22/09/1795");
        converter.update(Message::Year(4));
        assert_eq!(converter.republican.day(), 5);
    }

    #[test]
    fn gregorian_dates_become_republican_dates() {
        let mut converter = typed(Calendar::Republican, Message::Gregorian, "9/11/1799");
        assert_eq!(converter.republican, RepublicanDate::new(8, 2, 18).unwrap());
        assert!(!converter.lists_blank);
        // The typed text stays as it is.
        assert_eq!(converter.gregorian, "9/11/1799");

        // The last day of year XIV, then the first of year XV.
        converter.update(Message::Gregorian("22/09/1806".into()));
        assert_eq!(
            converter.republican,
            RepublicanDate::new(14, 13, 5).unwrap()
        );
        converter.update(Message::Gregorian("23/09/1806".into()));
        assert!(converter.lists_blank);
        assert_eq!(converter.problem, Some(Problem::OutsideLists));
        converter.update(Message::Gregorian("21/09/1792".into()));
        assert_eq!(converter.problem, Some(Problem::OutsideLists));

        // A choice in a list shows the date chosen before, changed.
        converter.update(Message::Day(1));
        assert!(!converter.lists_blank);
        assert_eq!(
            converter.republican,
            RepublicanDate::new(14, 13, 1).unwrap()
        );
        assert_eq!(converter.gregorian, "18/09/1806");
        assert_eq!(converter.problem, None);

        // Nothing typed: blank lists and no message.
        converter.update(Message::Gregorian(String::new()));
        assert!(converter.lists_blank);
        assert_eq!(converter.problem, None);
    }

    #[test]
    fn julian_dates_convert_both_ways() {
        let mut converter = typed(Calendar::Julian, Message::Julian, "29.2.1700");
        assert_eq!(converter.first_input(), Some(JULIAN_INPUT));
        assert_eq!(converter.gregorian, "11/03/1700");
        converter.update(Message::Gregorian("14/10/1582".into()));
        assert_eq!(converter.julian, "04/10/1582");
        assert_eq!(converter.gregorian, "14/10/1582");

        // Year 16 is a Julian leap year, two days ahead of the Gregorian one.
        converter.update(Message::Julian("29/02/16".into()));
        assert_eq!(converter.gregorian, "27/02/0016");
        converter.update(Message::Gregorian(converter.gregorian.clone()));
        assert_eq!(converter.julian, "29/02/0016");

        converter.update(Message::Julian("1/1/1".into()));
        assert_eq!(converter.gregorian, "");
        assert_eq!(converter.problem, Some(Problem::NoEquivalent));
    }

    #[test]
    fn incomplete_or_impossible_dates_clear_the_other_side() {
        let cases = [
            (Message::Julian as fn(String) -> Message, "", None),
            (Message::Julian, "02/1700", Some(Problem::Incomplete)),
            (
                Message::Julian,
                "30/02/1700",
                Some(Problem::Invalid(DateInputError::Day)),
            ),
            (
                Message::Julian,
                "01/13/1700",
                Some(Problem::Invalid(DateInputError::Month)),
            ),
            (
                Message::Gregorian,
                "29/02/1700",
                Some(Problem::Invalid(DateInputError::Day)),
            ),
        ];
        for (message, text, problem) in cases {
            let mut converter = typed(Calendar::Julian, Message::Julian, "25/10/1917");
            converter.update(Message::Gregorian("07/11/1917".into()));
            converter.update(message(text.to_owned()));
            assert_eq!(converter.problem, problem, "{text}");
            assert!(
                converter.julian.is_empty() || converter.gregorian.is_empty(),
                "{text}"
            );
        }
    }

    #[test]
    fn problems_are_explained() {
        let l = Localizer::new(Language::English);
        assert_eq!(
            explain(&l, Problem::Incomplete),
            "Type a full date: DD/MM/YYYY."
        );
        assert_eq!(
            explain(&l, Problem::OutsideLists),
            "Only the years I to XIV (22 September 1792 to 22 September 1806) can be converted."
        );
        let fr = Localizer::new(Language::French);
        assert_eq!(
            explain(&fr, Problem::OutsideLists),
            "Seules les années I à XIV (du 22 septembre 1792 au 22 septembre 1806) peuvent être converties."
        );
    }

    #[test]
    fn close_is_handed_to_the_application() {
        let mut converter = Converter::new(Calendar::Julian);
        assert_eq!(converter.update(Message::Julian("1".into())), Action::None);
        assert_eq!(converter.update(Message::Close), Action::Close);
    }
}
