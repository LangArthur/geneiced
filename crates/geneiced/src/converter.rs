//! The calendar converters of the Tools menu: republican and Julian dates
//! to Gregorian dates, and back, in a band under the toolbar of the page.
//!
//! A republican date is chosen in three lists (day, month, year I to XIV);
//! a Julian or Gregorian date is typed `DD/MM/YYYY`. The result follows as
//! the date is chosen or typed, written like the dates of a tree, and can
//! be selected and copied.

use geneiced_core::calendar::CalendarError;
use geneiced_core::date_input::{self, DateInputError};
use geneiced_core::{Date, JulianDate, PartialDate, RepublicanDate};
use geneiced_i18n::{Localizer, msg};
use iced::widget::{button, column, container, row, rule, space, text, text_input, tooltip};
use iced::{Alignment, Element, Length, font};

use crate::band::Band;
use crate::select::select;
use crate::selectable::selectable;
use crate::{icons, theme};

/// The field where a Julian or Gregorian date is typed.
pub const DATE_INPUT: &str = "converter-date";
/// Height of the band, fixed so that the pages can place what floats over
/// them under it.
const HEIGHT: f32 = 72.0;
const LIST_TEXT_SIZE: f32 = 14.0;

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
    /// The Julian or Gregorian date was typed.
    Text(String),
    /// Converts the other way round.
    Swap,
    Close,
}

/// What the application does after a message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    None,
    Close,
}

/// A converter and the date it converts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Converter {
    calendar: Calendar,
    /// Whether dates of `calendar` are converted to Gregorian dates, rather
    /// than Gregorian dates to `calendar`.
    to_gregorian: bool,
    /// The republican date chosen in the lists.
    republican: RepublicanDate,
    /// The date typed: a Julian date, or a Gregorian one when converting
    /// to the other calendar.
    text: String,
}

/// The outcome of a conversion.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Conversion {
    /// The date in the other calendar, written out.
    Date(String),
    /// Nothing to convert yet: what to type.
    Hint(String),
    /// Why the date cannot be converted.
    Error(String),
}

impl Converter {
    pub fn new(calendar: Calendar) -> Self {
        Self {
            calendar,
            to_gregorian: true,
            republican: RepublicanDate::FIRST,
            text: String::new(),
        }
    }

    pub fn calendar(&self) -> Calendar {
        self.calendar
    }

    /// Whether the date is typed, rather than chosen in lists.
    pub fn is_typed(&self) -> bool {
        self.calendar == Calendar::Julian || !self.to_gregorian
    }

    pub fn update(&mut self, message: Message) -> Action {
        let date = self.republican;
        match message {
            Message::Day(day) => self.set_republican(date.year(), date.month(), day),
            Message::Month(month) => self.set_republican(date.year(), month, date.day()),
            Message::Year(year) => self.set_republican(year, date.month(), date.day()),
            Message::Text(text) => self.text = text,
            Message::Swap => self.swap(),
            Message::Close => return Action::Close,
        }
        Action::None
    }

    /// Chooses a republican date, its day kept within the month.
    fn set_republican(&mut self, year: u16, month: u8, day: u8) {
        let day = day.clamp(1, RepublicanDate::days_in_month(year, month).max(1));
        if let Ok(date) = RepublicanDate::new(year, month, day) {
            self.republican = date;
        }
    }

    /// Converts the other way round, starting from the result when there
    /// is one.
    fn swap(&mut self) {
        match (self.calendar, self.to_gregorian) {
            (Calendar::Republican, true) => {
                if let Some(date) = self.republican.to_gregorian() {
                    self.text = gregorian_numbers(&date);
                }
            }
            (Calendar::Republican, false) => {
                let date = self
                    .gregorian()
                    .and_then(|date| RepublicanDate::from_gregorian(&date))
                    .filter(|date| RepublicanDate::OFFICIAL_YEARS.contains(&date.year()));
                if let Some(date) = date {
                    self.republican = date;
                }
            }
            (Calendar::Julian, true) => {
                if let Some(date) = self.julian().and_then(|date| date.to_gregorian()) {
                    self.text = gregorian_numbers(&date);
                }
            }
            (Calendar::Julian, false) => {
                if let Some(date) = self
                    .gregorian()
                    .and_then(|date| JulianDate::from_gregorian(&date))
                {
                    self.text = numbers(date.year(), date.month(), date.day());
                }
            }
        }
        self.to_gregorian = !self.to_gregorian;
    }

    /// The typed date as a Gregorian day.
    fn gregorian(&self) -> Option<PartialDate> {
        let (year, month, day) = date_input::parse_day(&self.text).ok()??;
        PartialDate::exact(year, month, day).ok()
    }

    /// The typed date as a Julian day.
    fn julian(&self) -> Option<JulianDate> {
        let (year, month, day) = date_input::parse_day(&self.text).ok()??;
        JulianDate::new(year, month, day).ok()
    }

    fn convert(&self, l: &Localizer) -> Conversion {
        let no_equivalent = || Conversion::Error(l.text(msg::CONVERTER_NO_EQUIVALENT));
        if self.calendar == Calendar::Republican && self.to_gregorian {
            return self
                .republican
                .to_gregorian()
                .map_or_else(no_equivalent, |date| {
                    Conversion::Date(l.date(&Date::On(date)))
                });
        }
        let (year, month, day) = match date_input::parse_day(&self.text) {
            Ok(Some(numbers)) => numbers,
            Ok(None) | Err(DateInputError::Format) => {
                return Conversion::Hint(l.text(msg::CONVERTER_FULL_DATE));
            }
            Err(error) => return Conversion::Error(crate::tree_page::date_error(l, error)),
        };
        if self.to_gregorian {
            // A Julian date.
            let date = match JulianDate::new(year, month, day) {
                Ok(date) => date,
                Err(error) => return Conversion::Error(calendar_error(l, error)),
            };
            return date.to_gregorian().map_or_else(no_equivalent, |date| {
                Conversion::Date(l.date(&Date::On(date)))
            });
        }
        let date = match PartialDate::exact(year, month, day) {
            Ok(date) => date,
            Err(error) => {
                return Conversion::Error(crate::tree_page::date_error(l, error.into()));
            }
        };
        match self.calendar {
            Calendar::Julian => JulianDate::from_gregorian(&date)
                .map_or_else(no_equivalent, |date| {
                    Conversion::Date(l.day_month_year(date.year(), date.month(), date.day()))
                }),
            Calendar::Republican => RepublicanDate::from_gregorian(&date)
                .map_or_else(no_equivalent, |date| {
                    Conversion::Date(l.republican_date(&date))
                }),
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
        let (title, direction) = match (self.calendar, self.to_gregorian) {
            (Calendar::Republican, true) => (
                msg::CONVERTER_REPUBLICAN,
                msg::CONVERTER_REPUBLICAN_TO_GREGORIAN,
            ),
            (Calendar::Republican, false) => (
                msg::CONVERTER_REPUBLICAN,
                msg::CONVERTER_GREGORIAN_TO_REPUBLICAN,
            ),
            (Calendar::Julian, true) => (msg::CONVERTER_JULIAN, msg::CONVERTER_JULIAN_TO_GREGORIAN),
            (Calendar::Julian, false) => {
                (msg::CONVERTER_JULIAN, msg::CONVERTER_GREGORIAN_TO_JULIAN)
            }
        };
        let swap = tip(
            button(icons::swap(theme::muted_text))
                .padding(6)
                .style(button::text)
                .on_press(Message::Swap),
            l.text(msg::CONVERTER_SWAP),
        );
        let close = tip(
            button(icons::close(theme::muted_text))
                .padding(6)
                .style(button::text)
                .on_press(Message::Close),
            l.text(msg::CONVERTER_CLOSE),
        );
        let input: Element<'a, Message> = if self.is_typed() {
            text_input(&l.text(msg::DATE_INPUT_PLACEHOLDER), &self.text)
                .id(DATE_INPUT)
                .on_input(Message::Text)
                .padding([4, 8])
                .size(LIST_TEXT_SIZE)
                .width(Length::Fixed(140.0))
                .into()
        } else {
            self.republican_lists(l)
        };
        let result: Element<'a, Message> = match self.convert(l) {
            Conversion::Date(date) => selectable(date)
                .size(15)
                .font(iced::Font {
                    weight: font::Weight::Semibold,
                    ..iced::Font::DEFAULT
                })
                .into(),
            Conversion::Hint(hint) => text(hint).size(13).style(theme::muted).into(),
            Conversion::Error(error) => text(error).size(13).style(theme::error_text).into(),
        };
        let controls = row![
            text(l.text(title)).size(14),
            text(l.text(direction)).size(13).style(theme::muted),
            swap,
            input,
            text("=").size(15).style(theme::muted),
            result,
            space::horizontal(),
            close,
        ]
        .spacing(10)
        .align_y(Alignment::Center);
        let help = match self.calendar {
            Calendar::Republican => {
                let official = RepublicanDate::official_days();
                let day = |number| {
                    PartialDate::from_day_number(number)
                        .map_or_else(String::new, |date| l.date(&Date::On(date)))
                };
                l.format(
                    msg::CONVERTER_PERIOD,
                    &[
                        ("start", day(*official.start()).into()),
                        ("end", day(*official.end()).into()),
                    ],
                )
            }
            Calendar::Julian => l.text(msg::CONVERTER_JULIAN_HELP),
        };
        column![
            rule::horizontal(1),
            container(column![controls, text(help).size(12).style(theme::muted)].spacing(4))
                .padding([6, 12])
                .height(Length::Fill)
                .width(Length::Fill)
                .align_y(Alignment::Center)
                .style(theme::bar),
        ]
        .height(Length::Fixed(HEIGHT))
        .into()
    }

    /// The day, month and year lists of a republican date.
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
        let current = |choices: &[Choice<u8>], value: u8| {
            choices.iter().find(|choice| choice.value == value).cloned()
        };
        let day = current(&days, date.day());
        let month = current(&months, date.month());
        let year = years
            .iter()
            .find(|choice| choice.value == date.year())
            .cloned();
        row![
            select(days, day, |choice: Choice<u8>| Message::Day(choice.value))
                .padding([4, 8])
                .text_size(LIST_TEXT_SIZE)
                .width(Length::Fixed(64.0)),
            select(months, month, |choice: Choice<u8>| Message::Month(
                choice.value
            ))
            .padding([4, 8])
            .text_size(LIST_TEXT_SIZE)
            .width(Length::Fixed(190.0)),
            select(years, year, |choice: Choice<u16>| Message::Year(
                choice.value
            ))
            .padding([4, 8])
            .text_size(LIST_TEXT_SIZE)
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

fn tip<'a>(content: impl Into<Element<'a, Message>>, label: String) -> Element<'a, Message> {
    tooltip(
        content,
        container(text(label).size(13))
            .padding(6)
            .style(theme::panel),
        tooltip::Position::Bottom,
    )
    .into()
}

/// A day written `DD/MM/YYYY`, as it is typed.
fn numbers(year: i32, month: u8, day: u8) -> String {
    format!("{day:02}/{month:02}/{year}")
}

fn gregorian_numbers(date: &PartialDate) -> String {
    numbers(
        date.year(),
        date.month().unwrap_or(1),
        date.day().unwrap_or(1),
    )
}

fn calendar_error(l: &Localizer, error: CalendarError) -> String {
    let error = match error {
        CalendarError::Year => DateInputError::Year,
        CalendarError::Month => DateInputError::Month,
        CalendarError::Day => DateInputError::Day,
    };
    crate::tree_page::date_error(l, error)
}

#[cfg(test)]
mod tests {
    use geneiced_core::Language;

    use super::*;

    fn converted(converter: &Converter, l: &Localizer) -> Conversion {
        converter.convert(l)
    }

    fn typed(calendar: Calendar, to_gregorian: bool, text: &str) -> Converter {
        let mut converter = Converter::new(calendar);
        if !to_gregorian {
            converter.update(Message::Swap);
        }
        converter.update(Message::Text(text.to_owned()));
        converter
    }

    #[test]
    fn republican_dates_become_gregorian_dates() {
        let l = Localizer::new(Language::English);
        let mut converter = Converter::new(Calendar::Republican);
        assert!(!converter.is_typed());
        assert_eq!(
            converted(&converter, &l),
            Conversion::Date("22 September 1792".into())
        );
        converter.update(Message::Year(2));
        converter.update(Message::Month(11));
        converter.update(Message::Day(9));
        assert_eq!(
            converted(&converter, &l),
            Conversion::Date("27 July 1794".into())
        );
    }

    #[test]
    fn the_day_stays_within_the_complementary_days() {
        let l = Localizer::new(Language::English);
        let mut converter = Converter::new(Calendar::Republican);
        converter.update(Message::Day(30));
        converter.update(Message::Month(RepublicanDate::COMPLEMENTARY));
        // Year I has five complementary days.
        assert_eq!(converter.republican.day(), 5);
        converter.update(Message::Year(3));
        converter.update(Message::Day(6));
        assert_eq!(
            converted(&converter, &l),
            Conversion::Date("22 September 1795".into())
        );
        converter.update(Message::Year(4));
        assert_eq!(converter.republican.day(), 5);
    }

    #[test]
    fn gregorian_dates_become_republican_dates() {
        let fr = Localizer::new(Language::French);
        let converter = typed(Calendar::Republican, false, "9/11/1799");
        assert!(converter.is_typed());
        assert_eq!(
            converted(&converter, &fr),
            Conversion::Date("18 brumaire an VIII".into())
        );
        let before = typed(Calendar::Republican, false, "21/09/1792");
        assert_eq!(
            converted(&before, &fr),
            Conversion::Error(fr.text(msg::CONVERTER_NO_EQUIVALENT))
        );
    }

    #[test]
    fn julian_dates_convert_both_ways() {
        let l = Localizer::new(Language::English);
        let to_gregorian = typed(Calendar::Julian, true, "29.2.1700");
        assert_eq!(
            converted(&to_gregorian, &l),
            Conversion::Date("11 March 1700".into())
        );
        let to_julian = typed(Calendar::Julian, false, "14/10/1582");
        assert_eq!(
            converted(&to_julian, &l),
            Conversion::Date("4 October 1582".into())
        );
        let first = typed(Calendar::Julian, true, "1/1/1");
        assert_eq!(
            converted(&first, &l),
            Conversion::Error(l.text(msg::CONVERTER_NO_EQUIVALENT))
        );
    }

    #[test]
    fn incomplete_or_impossible_dates_are_explained() {
        let l = Localizer::new(Language::English);
        let hint = Conversion::Hint(l.text(msg::CONVERTER_FULL_DATE));
        assert_eq!(converted(&typed(Calendar::Julian, true, ""), &l), hint);
        assert_eq!(
            converted(&typed(Calendar::Julian, true, "02/1700"), &l),
            hint
        );
        // Year 16 is a Julian leap year, two days ahead of the Gregorian one.
        assert_eq!(
            converted(&typed(Calendar::Julian, true, "29/02/16"), &l),
            Conversion::Date("27 February 16".into())
        );
        assert_eq!(
            converted(&typed(Calendar::Julian, true, "30/02/1700"), &l),
            Conversion::Error(l.text(msg::DATE_INPUT_DAY))
        );
        assert_eq!(
            converted(&typed(Calendar::Julian, false, "29/02/1700"), &l),
            Conversion::Error(l.text(msg::DATE_INPUT_DAY))
        );
        assert_eq!(
            converted(&typed(Calendar::Julian, true, "01/13/1700"), &l),
            Conversion::Error(l.text(msg::DATE_INPUT_MONTH))
        );
    }

    #[test]
    fn swapping_starts_from_the_result() {
        let mut julian = typed(Calendar::Julian, true, "25/10/1917");
        julian.update(Message::Swap);
        assert_eq!(julian.text, "07/11/1917");
        julian.update(Message::Swap);
        assert_eq!(julian.text, "25/10/1917");

        let mut republican = Converter::new(Calendar::Republican);
        republican.update(Message::Year(2));
        republican.update(Message::Month(11));
        republican.update(Message::Day(9));
        republican.update(Message::Swap);
        assert_eq!(republican.text, "27/07/1794");
        republican.update(Message::Text("09/11/1799".into()));
        republican.update(Message::Swap);
        assert_eq!(
            republican.republican,
            RepublicanDate::new(8, 2, 18).unwrap()
        );
        // A date the lists do not offer keeps the date chosen.
        republican.update(Message::Swap);
        republican.update(Message::Text("21/04/1871".into()));
        republican.update(Message::Swap);
        assert_eq!(
            republican.republican,
            RepublicanDate::new(8, 2, 18).unwrap()
        );
    }

    #[test]
    fn close_is_handed_to_the_application() {
        let mut converter = Converter::new(Calendar::Julian);
        assert_eq!(converter.update(Message::Text("1".into())), Action::None);
        assert_eq!(converter.update(Message::Close), Action::Close);
    }
}
