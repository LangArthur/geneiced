//! English and French localisation of Geneiced.
//!
//! Every user-facing text lives in the Fluent files of `locales/`, embedded in
//! the binary. Code refers to messages through the typed identifiers of
//! [`msg`], and tests check that both languages define exactly these messages.

use std::borrow::Cow;

use fluent_bundle::concurrent::FluentBundle;
use fluent_bundle::{FluentArgs, FluentResource, FluentValue};
use geneiced_core::{CommandKind, Date, EventKind, Language, PartialDate, Person, Qualifier, Sex};
use unic_langid::{LanguageIdentifier, langid};

mod messages;

pub use messages::msg;

/// Identifies a message of the Fluent files.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MessageId(&'static str);

impl MessageId {
    pub const fn as_str(self) -> &'static str {
        self.0
    }
}

/// A value inserted into a message.
#[derive(Debug, Clone, PartialEq)]
pub enum Arg<'a> {
    Text(Cow<'a, str>),
    Number(i64),
}

impl<'a> From<&'a str> for Arg<'a> {
    fn from(text: &'a str) -> Self {
        Arg::Text(Cow::Borrowed(text))
    }
}

impl From<String> for Arg<'_> {
    fn from(text: String) -> Self {
        Arg::Text(Cow::Owned(text))
    }
}

impl From<i64> for Arg<'_> {
    fn from(number: i64) -> Self {
        Arg::Number(number)
    }
}

impl From<usize> for Arg<'_> {
    fn from(number: usize) -> Self {
        Arg::Number(i64::try_from(number).unwrap_or(i64::MAX))
    }
}

const ENGLISH: &str = include_str!("../locales/en.ftl");
const FRENCH: &str = include_str!("../locales/fr.ftl");

/// Formats messages, dates and names in one language.
pub struct Localizer {
    language: Language,
    bundle: FluentBundle<FluentResource>,
}

impl std::fmt::Debug for Localizer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Localizer")
            .field("language", &self.language)
            .finish_non_exhaustive()
    }
}

impl Localizer {
    pub fn new(language: Language) -> Self {
        let (source, locale): (&str, LanguageIdentifier) = match language {
            Language::English => (ENGLISH, langid!("en")),
            Language::French => (FRENCH, langid!("fr")),
        };
        let resource =
            FluentResource::try_new(source.to_owned()).unwrap_or_else(|(resource, errors)| {
                // Tests guarantee the embedded files parse; keep what did parse.
                tracing::error!(?language, ?errors, "invalid localisation file");
                resource
            });
        let mut bundle = FluentBundle::new_concurrent(vec![locale]);
        // Unicode isolation marks would show as boxes with some fonts.
        bundle.set_use_isolating(false);
        if let Err(errors) = bundle.add_resource(resource) {
            tracing::error!(?language, ?errors, "duplicate localisation messages");
        }
        Self { language, bundle }
    }

    pub fn language(&self) -> Language {
        self.language
    }

    pub fn text(&self, id: MessageId) -> String {
        self.format(id, &[])
    }

    pub fn format(&self, id: MessageId, args: &[(&str, Arg<'_>)]) -> String {
        let Some(pattern) = self
            .bundle
            .get_message(id.as_str())
            .and_then(|message| message.value())
        else {
            tracing::error!(id = id.as_str(), language = ?self.language, "missing message");
            return id.as_str().to_owned();
        };
        let mut fluent_args = FluentArgs::with_capacity(args.len());
        for (name, value) in args {
            let value = match value {
                Arg::Text(text) => FluentValue::from(text.as_ref()),
                Arg::Number(number) => FluentValue::from(*number),
            };
            fluent_args.set(*name, value);
        }
        let mut errors = Vec::new();
        let text = self
            .bundle
            .format_pattern(pattern, Some(&fluent_args), &mut errors);
        if !errors.is_empty() {
            tracing::error!(id = id.as_str(), ?errors, "message formatting failed");
        }
        text.into_owned()
    }

    /// A date as shown to the user, for example "14 November 1850",
    /// "about 1850" or "Unknown".
    pub fn date(&self, date: &Date) -> String {
        match date {
            Date::Unknown => self.text(msg::DATE_UNKNOWN),
            Date::On(date) => self.partial_date(date),
            Date::Qualified(qualifier, date) => {
                let id = match qualifier {
                    Qualifier::About => msg::DATE_ABOUT,
                    Qualifier::Before => msg::DATE_BEFORE,
                    Qualifier::After => msg::DATE_AFTER,
                };
                self.format(id, &[("date", self.partial_date(date).into())])
            }
            Date::Between(start, end) => self.format(
                msg::DATE_BETWEEN,
                &[
                    ("start", self.partial_date(start).into()),
                    ("end", self.partial_date(end).into()),
                ],
            ),
        }
    }

    /// A date reduced to its years, for example "1850", "c. 1850" or "?".
    pub fn short_date(&self, date: &Date) -> String {
        let year = |date: &PartialDate| date.year().to_string();
        match date {
            Date::Unknown => self.text(msg::DATE_SHORT_UNKNOWN),
            Date::On(date) => year(date),
            Date::Qualified(qualifier, date) => {
                let id = match qualifier {
                    Qualifier::About => msg::DATE_SHORT_ABOUT,
                    Qualifier::Before => msg::DATE_SHORT_BEFORE,
                    Qualifier::After => msg::DATE_SHORT_AFTER,
                };
                self.format(id, &[("year", year(date).into())])
            }
            Date::Between(start, end) if start.year() == end.year() => year(start),
            Date::Between(start, end) => self.format(
                msg::DATE_SHORT_BETWEEN,
                &[("start", year(start).into()), ("end", year(end).into())],
            ),
        }
    }

    fn partial_date(&self, date: &PartialDate) -> String {
        let year = date.year().to_string();
        match (date.month(), date.day()) {
            (Some(month), Some(day)) => self.format(
                msg::DATE_DAY_MONTH_YEAR,
                &[
                    ("day", i64::from(day).into()),
                    ("month", self.month(month).into()),
                    ("year", year.into()),
                ],
            ),
            (Some(month), None) => self.format(
                msg::DATE_MONTH_YEAR,
                &[("month", self.month(month).into()), ("year", year.into())],
            ),
            _ => self.format(msg::DATE_YEAR, &[("year", year.into())]),
        }
    }

    fn month(&self, month: u8) -> String {
        usize::from(month)
            .checked_sub(1)
            .and_then(|index| msg::MONTHS.get(index))
            .map_or_else(|| month.to_string(), |id| self.text(*id))
    }

    /// Short form shown on cards: M / F / Unknown, or H / F / Inconnu.
    pub fn sex(&self, sex: Sex) -> String {
        self.text(match sex {
            Sex::Male => msg::SEX_MALE,
            Sex::Female => msg::SEX_FEMALE,
            Sex::Unknown => msg::SEX_UNKNOWN,
        })
    }

    /// Long form used in forms.
    pub fn sex_long(&self, sex: Sex) -> String {
        self.text(match sex {
            Sex::Male => msg::SEX_MALE_LONG,
            Sex::Female => msg::SEX_FEMALE_LONG,
            Sex::Unknown => msg::SEX_UNKNOWN_LONG,
        })
    }

    /// Name of a language, written in that language.
    pub fn language_name(&self, language: Language) -> String {
        self.text(match language {
            Language::English => msg::LANGUAGE_ENGLISH,
            Language::French => msg::LANGUAGE_FRENCH,
        })
    }

    /// Summary of an action, as shown in undo and redo notifications.
    pub fn command(&self, kind: CommandKind) -> String {
        self.text(match kind {
            CommandKind::RenameTree => msg::COMMAND_RENAME_TREE,
            CommandKind::AddParent => msg::COMMAND_ADD_PARENT,
            CommandKind::DeletePersons => msg::COMMAND_DELETE_PERSONS,
            CommandKind::EditPerson => msg::COMMAND_EDIT_PERSON,
            CommandKind::AddEvent => msg::COMMAND_ADD_EVENT,
            CommandKind::EditEvent => msg::COMMAND_EDIT_EVENT,
            CommandKind::DeleteEvent => msg::COMMAND_DELETE_EVENT,
            CommandKind::EditPlace => msg::COMMAND_EDIT_PLACE,
            CommandKind::EditEventType => msg::COMMAND_EDIT_EVENT_TYPE,
            CommandKind::MergePersons => msg::COMMAND_MERGE_PERSONS,
            CommandKind::MarkDistinct => msg::COMMAND_MARK_DISTINCT,
        })
    }

    /// Name of an event type: built-in types are translated, custom types
    /// keep the name the user gave them (`custom_name`).
    pub fn event_kind(&self, kind: EventKind, custom_name: Option<&str>) -> String {
        match kind {
            EventKind::Birth => self.text(msg::EVENT_BIRTH),
            EventKind::Baptism => self.text(msg::EVENT_BAPTISM),
            EventKind::Marriage => self.text(msg::EVENT_MARRIAGE),
            EventKind::Death => self.text(msg::EVENT_DEATH),
            EventKind::Custom(_) => {
                custom_name.map_or_else(|| self.text(msg::UNKNOWN), str::to_owned)
            }
        }
    }

    /// A person's name on one line: their first names and last name, the
    /// known ones only, or "Unknown" when none is known.
    pub fn person_name(&self, person: &Person) -> String {
        match (person.given_names(), person.surname()) {
            (Some(given), Some(surname)) => format!("{given} {surname}"),
            (Some(given), None) => given,
            (None, Some(surname)) => surname.to_owned(),
            (None, None) => self.text(msg::UNKNOWN),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use geneiced_core::PersonId;

    use super::*;

    fn defined_ids(source: &str) -> BTreeSet<&str> {
        source
            .lines()
            .filter(|line| line.starts_with(|c: char| c.is_ascii_lowercase()))
            .filter_map(|line| line.split_once(" ="))
            .map(|(id, _)| id)
            .collect()
    }

    #[test]
    fn locale_files_parse_without_errors() {
        for source in [ENGLISH, FRENCH] {
            assert!(FluentResource::try_new(source.to_owned()).is_ok());
        }
    }

    #[test]
    fn both_languages_define_exactly_the_known_messages() {
        let known: BTreeSet<&str> = msg::ALL.iter().map(|id| id.as_str()).collect();
        assert_eq!(known.len(), msg::ALL.len(), "duplicate message identifiers");
        assert_eq!(defined_ids(ENGLISH), known, "English messages");
        assert_eq!(defined_ids(FRENCH), known, "French messages");
    }

    #[test]
    fn every_message_formats_without_errors() {
        let args: Vec<(&str, FluentValue<'_>)> = [
            "tree", "error", "name", "action", "reason", "path", "month", "year", "date", "start",
            "end", "number", "names", "place", "source", "event", "first", "second", "birth",
            "death",
        ]
        .into_iter()
        .map(|name| (name, FluentValue::from("x")))
        .chain([
            ("day", FluentValue::from(1)),
            ("count", FluentValue::from(2)),
            ("ancestors", FluentValue::from(1)),
            ("min", FluentValue::from(1)),
            ("max", FluentValue::from(500)),
        ])
        .collect();
        let args = FluentArgs::from_iter(args);
        for language in Language::ALL {
            let localizer = Localizer::new(language);
            for id in msg::ALL {
                let message = localizer.bundle.get_message(id.as_str()).unwrap();
                let mut errors = Vec::new();
                let text = localizer.bundle.format_pattern(
                    message.value().unwrap(),
                    Some(&args),
                    &mut errors,
                );
                assert!(errors.is_empty(), "{language:?} {id:?}: {errors:?}");
                assert!(!text.trim().is_empty(), "{language:?} {id:?} is empty");
            }
        }
    }

    #[test]
    fn dates_are_written_out_in_each_language() {
        let en = Localizer::new(Language::English);
        let fr = Localizer::new(Language::French);
        let cases = [
            ("1850-11-14", "14 November 1850", "14 novembre 1850"),
            ("1850-11-01", "1 November 1850", "1er novembre 1850"),
            ("1850-08", "August 1850", "août 1850"),
            ("0987", "987", "987"),
            ("ABT 1850", "about 1850", "vers 1850"),
            ("BEF 1850-03", "before March 1850", "avant mars 1850"),
            ("AFT 1850-03-02", "after 2 March 1850", "après 2 mars 1850"),
            (
                "BET 1850 AND 1860",
                "between 1850 and 1860",
                "entre 1850 et 1860",
            ),
            ("", "Unknown", "Inconnu"),
        ];
        for (canonical, english, french) in cases {
            let date: Date = canonical.parse().unwrap();
            assert_eq!(en.date(&date), english);
            assert_eq!(fr.date(&date), french);
        }
    }

    #[test]
    fn short_dates_keep_only_the_years() {
        let en = Localizer::new(Language::English);
        let fr = Localizer::new(Language::French);
        let cases = [
            ("1850-11-14", "1850", "1850"),
            ("1850-08", "1850", "1850"),
            ("ABT 1850", "c. 1850", "v. 1850"),
            ("BEF 1850-03", "bef. 1850", "av. 1850"),
            ("AFT 1850-03-02", "aft. 1850", "ap. 1850"),
            ("BET 1850 AND 1860", "1850/1860", "1850/1860"),
            ("BET 1850-02 AND 1850-05", "1850", "1850"),
            ("", "?", "?"),
        ];
        for (canonical, english, french) in cases {
            let date: Date = canonical.parse().unwrap();
            assert_eq!(en.short_date(&date), english);
            assert_eq!(fr.short_date(&date), french);
        }
    }

    #[test]
    fn plurals_follow_each_language() {
        let en = Localizer::new(Language::English);
        let fr = Localizer::new(Language::French);
        let children = |localizer: &Localizer, n: usize| {
            localizer.format(msg::FULL_CARD_CHILDREN, &[("count", n.into())])
        };
        assert_eq!(children(&en, 1), "Child");
        assert_eq!(children(&en, 0), "Children");
        assert_eq!(children(&fr, 0), "Enfant");
        assert_eq!(children(&fr, 3), "Enfants");
    }

    #[test]
    fn timeline_counts_follow_each_language() {
        let en = Localizer::new(Language::English);
        let fr = Localizer::new(Language::French);
        let count = |localizer: &Localizer, n: usize| {
            localizer.format(msg::TIMELINE_COUNT, &[("count", n.into())])
        };
        assert_eq!(count(&en, 1), "1 event");
        assert_eq!(count(&en, 0), "0 events");
        assert_eq!(count(&fr, 0), "0 événement");
        assert_eq!(count(&fr, 2), "2 événements");
    }

    #[test]
    fn sexes_use_the_requested_abbreviations() {
        let en = Localizer::new(Language::English);
        let fr = Localizer::new(Language::French);
        let short = |l: &Localizer| Sex::ALL.map(|sex| l.sex(sex));
        assert_eq!(short(&en), ["M", "F", "Unknown"]);
        assert_eq!(short(&fr), ["H", "F", "Inconnu"]);
    }

    #[test]
    fn person_names_show_known_parts_or_unknown() {
        let fr = Localizer::new(Language::French);
        let mut person = Person::new(PersonId::from_raw(1));
        assert_eq!(fr.person_name(&person), "Inconnu");
        person.last_name = "Valbrume".into();
        assert_eq!(fr.person_name(&person), "Valbrume");
        person.first_names = vec!["Aube".into(), "Line".into()];
        assert_eq!(fr.person_name(&person), "Aube Line Valbrume");
    }

    #[test]
    fn event_kinds_are_translated_except_custom_ones() {
        let fr = Localizer::new(Language::French);
        assert_eq!(fr.event_kind(EventKind::Baptism, None), "Baptême");
        let custom = EventKind::Custom(geneiced_core::EventTypeId::from_raw(1));
        assert_eq!(
            fr.event_kind(custom, Some("Service militaire")),
            "Service militaire"
        );
        assert_eq!(fr.event_kind(custom, None), "Inconnu");
    }

    #[test]
    fn missing_messages_fall_back_to_their_identifier() {
        let en = Localizer::new(Language::English);
        assert_eq!(en.text(MessageId("no-such-message")), "no-such-message");
    }
}
