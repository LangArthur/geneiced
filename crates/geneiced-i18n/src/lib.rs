//! English and French localisation of Geneiced.
//!
//! Every user-facing text lives in the Fluent files of `locales/`, embedded in
//! the binary. Code refers to messages through the typed identifiers of
//! [`msg`], and tests check that both languages define exactly these messages.

use std::borrow::Cow;

use fluent_bundle::concurrent::FluentBundle;
use fluent_bundle::{FluentArgs, FluentResource, FluentValue};
use geneiced_core::calendar::roman_numeral;
use geneiced_core::kinship::Relation;
use geneiced_core::search::fold;
use geneiced_core::{
    Ceremony, CommandKind, Date, Event, EventKind, FamilyTree, ImportIssue, ImportSubject,
    ImportWarning, Language, PartialDate, Person, Qualifier, RepublicanDate, Sex,
};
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
        // NUMBER(), for ordinals such as "3rd great-grandfather".
        if let Err(error) = bundle.add_builtins() {
            tracing::error!(?language, ?error, "cannot add the Fluent functions");
        }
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

    /// A day written out like the dates of a tree, "14 November 1850", from
    /// its numbers in any calendar with the Gregorian months (such as the
    /// Julian 29 February 1700).
    pub fn day_month_year(&self, year: i32, month: u8, day: u8) -> String {
        self.format(
            msg::DATE_DAY_MONTH_YEAR,
            &[
                ("day", i64::from(day).into()),
                ("month", self.month(month).into()),
                ("year", year.to_string().into()),
            ],
        )
    }

    /// A day of the republican calendar: "9 Thermidor, Year II", or
    /// "9 thermidor an II" in French.
    pub fn republican_date(&self, date: &RepublicanDate) -> String {
        let year = roman_numeral(date.year());
        if date.month() == RepublicanDate::COMPLEMENTARY {
            return self.format(
                msg::REPUBLICAN_COMPLEMENTARY_DATE,
                &[("day", i64::from(date.day()).into()), ("year", year.into())],
            );
        }
        self.format(
            msg::REPUBLICAN_DATE,
            &[
                ("day", i64::from(date.day()).into()),
                ("month", self.republican_month(date.month()).into()),
                ("year", year.into()),
            ],
        )
    }

    /// The name of a month of the republican calendar, or of its
    /// complementary days ([`RepublicanDate::COMPLEMENTARY`]).
    pub fn republican_month(&self, month: u8) -> String {
        if month == RepublicanDate::COMPLEMENTARY {
            return self.text(msg::REPUBLICAN_COMPLEMENTARY_DAYS);
        }
        usize::from(month)
            .checked_sub(1)
            .and_then(|index| msg::REPUBLICAN_MONTHS.get(index))
            .map_or_else(|| month.to_string(), |id| self.text(*id))
    }

    /// A republican year: "Year II", or "an II" in French.
    pub fn republican_year(&self, year: u16) -> String {
        self.format(
            msg::REPUBLICAN_YEAR,
            &[("year", roman_numeral(year).into())],
        )
    }

    fn partial_date(&self, date: &PartialDate) -> String {
        let year = date.year().to_string();
        match (date.month(), date.day()) {
            (Some(month), Some(day)) => self.day_month_year(date.year(), month, day),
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
            CommandKind::RemoveParent => msg::COMMAND_REMOVE_PARENT,
            CommandKind::ReplaceParent => msg::COMMAND_REPLACE_PARENT,
            CommandKind::AddChild => msg::COMMAND_ADD_CHILD,
            CommandKind::AddOutsidePerson => msg::COMMAND_ADD_OUTSIDE_PERSON,
            CommandKind::AddSpouse => msg::COMMAND_ADD_SPOUSE,
            CommandKind::DeletePersons => msg::COMMAND_DELETE_PERSONS,
            CommandKind::EditPerson => msg::COMMAND_EDIT_PERSON,
            CommandKind::AddEvent => msg::COMMAND_ADD_EVENT,
            CommandKind::EditEvent => msg::COMMAND_EDIT_EVENT,
            CommandKind::DeleteEvent => msg::COMMAND_DELETE_EVENT,
            CommandKind::EditPlace => msg::COMMAND_EDIT_PLACE,
            CommandKind::EditEventType => msg::COMMAND_EDIT_EVENT_TYPE,
            CommandKind::MergePersons => msg::COMMAND_MERGE_PERSONS,
            CommandKind::MergeEvents => msg::COMMAND_MERGE_EVENTS,
            CommandKind::MarkDistinct => msg::COMMAND_MARK_DISTINCT,
            CommandKind::DismissImportWarning => msg::COMMAND_DISMISS_IMPORT_WARNING,
            CommandKind::ChangeRoot => msg::COMMAND_CHANGE_ROOT,
            CommandKind::AddNote => msg::COMMAND_ADD_NOTE,
            CommandKind::EditNote => msg::COMMAND_EDIT_NOTE,
            CommandKind::DeleteNote => msg::COMMAND_DELETE_NOTE,
            CommandKind::DeleteTag => msg::COMMAND_DELETE_TAG,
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

    /// Name of an event: the name of its type, or "Civil marriage" and
    /// "Religious marriage" for a marriage whose ceremony is known.
    /// `custom_name` is the name of its custom type, if any.
    pub fn event_name(&self, event: &Event, custom_name: Option<&str>) -> String {
        match event.ceremony {
            Some(Ceremony::Civil) => self.text(msg::EVENT_MARRIAGE_CIVIL),
            Some(Ceremony::Religious) => self.text(msg::EVENT_MARRIAGE_RELIGIOUS),
            None => self.event_kind(event.kind, custom_name),
        }
    }

    /// Name of an event of `tree`, its custom type looked up there.
    pub fn tree_event_name(&self, tree: &FamilyTree, event: &Event) -> String {
        let custom = match event.kind {
            EventKind::Custom(id) => tree.event_type(id).map(|t| t.name.as_str()),
            _ => None,
        };
        self.event_name(event, custom)
    }

    /// The text of an import warning of `tree`: what the import did, and the
    /// value as it was in the imported file.
    pub fn import_warning(&self, tree: &FamilyTree, warning: &ImportWarning) -> String {
        let message = match warning.issue {
            ImportIssue::DateNotUnderstood => msg::WARNING_IMPORT_DATE_NOT_UNDERSTOOD,
            ImportIssue::JulianDateConverted => msg::WARNING_IMPORT_JULIAN_CONVERTED,
            ImportIssue::JulianDateKept => msg::WARNING_IMPORT_JULIAN_KEPT,
            ImportIssue::RepublicanDateConverted => msg::WARNING_IMPORT_REPUBLICAN_CONVERTED,
            ImportIssue::DateQualifierChanged => msg::WARNING_IMPORT_QUALIFIER_CHANGED,
            ImportIssue::PictureFromThumbnail => msg::WARNING_IMPORT_PICTURE_THUMBNAIL,
            ImportIssue::PictureNotImported => msg::WARNING_IMPORT_PICTURE_NOT_IMPORTED,
        };
        let event = match warning.subject {
            ImportSubject::EventDate(event) => tree
                .event(event)
                .map(|event| self.tree_event_name(tree, event)),
            ImportSubject::Picture(_) => None,
        };
        self.format(
            message,
            &[
                ("event", event.unwrap_or_default().into()),
                ("original", warning.original.as_str().into()),
            ],
        )
    }

    /// Name of a ceremony in the list of a marriage, "Not specified" for
    /// `None`.
    pub fn ceremony(&self, ceremony: Option<Ceremony>) -> String {
        self.text(match ceremony {
            None => msg::CEREMONY_UNKNOWN,
            Some(Ceremony::Civil) => msg::CEREMONY_CIVIL,
            Some(Ceremony::Religious) => msg::CEREMONY_RELIGIOUS,
        })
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

    /// The name of a relationship, for example "great-uncle", in the form
    /// of the sex of the person it describes.
    pub fn relation(&self, relation: Relation, sex: Sex) -> String {
        let sex_key = Arg::from(sex_key(sex));
        let generations = |generations: u32| Arg::from(i64::from(generations));
        // Steps beyond the words with "great-" spelled out, for numbered
        // forms such as "3rd great-grandfather".
        let greats = |generations: u32, spelled: u32| {
            Arg::from(i64::from(generations.saturating_sub(spelled)))
        };
        let lineal = |id: MessageId, count: u32| {
            self.format(
                id,
                &[
                    ("generations", generations(count)),
                    ("greats", greats(count, 2)),
                    ("sex", sex_key.clone()),
                ],
            )
        };
        let half = |text: String, half: bool| {
            if half {
                self.format(msg::KIN_HALF, &[("relation", text.into())])
            } else {
                text
            }
        };
        match relation {
            Relation::Ancestor(count) => lineal(msg::KIN_ANCESTOR, count),
            Relation::Descendant(count) => lineal(msg::KIN_DESCENDANT, count),
            Relation::Sibling { half: is_half } => half(
                self.format(msg::KIN_SIBLING, &[("sex", sex_key.clone())]),
                is_half,
            ),
            Relation::Uncle {
                generations: count,
                half: is_half,
            }
            | Relation::Nephew {
                generations: count,
                half: is_half,
            } => {
                let id = match relation {
                    Relation::Uncle { .. } => msg::KIN_UNCLE,
                    _ => msg::KIN_NEPHEW,
                };
                let name = self.format(
                    id,
                    &[
                        ("generations", generations(count)),
                        ("greats", greats(count, 1)),
                        ("sex", sex_key.clone()),
                    ],
                );
                half(name, is_half)
            }
            Relation::Cousin {
                degree,
                removed,
                older,
                half: is_half,
            } => {
                let cousin = self.format(
                    msg::KIN_COUSIN,
                    &[("degree", generations(degree)), ("sex", sex_key.clone())],
                );
                let name = if removed == 0 {
                    cousin
                } else {
                    self.format(
                        msg::KIN_REMOVED,
                        &[
                            ("relation", cousin.into()),
                            ("removed", generations(removed)),
                            ("degree", generations(degree)),
                            ("older", yes_no(older)),
                            ("sex", sex_key.clone()),
                        ],
                    )
                };
                half(name, is_half)
            }
            Relation::Partner { married } => self.format(
                msg::KIN_PARTNER,
                &[("married", yes_no(married)), ("sex", sex_key)],
            ),
            Relation::SiblingInLaw => self.format(msg::KIN_SIBLING_IN_LAW, &[("sex", sex_key)]),
            Relation::ParentInLaw(count)
            | Relation::StepParent(count)
            | Relation::ChildInLaw(count)
            | Relation::StepChild(count) => {
                let (id, base, name) = match relation {
                    Relation::ParentInLaw(_) => (
                        msg::KIN_PARENT_IN_LAW,
                        Relation::Ancestor(count),
                        "ancestor",
                    ),
                    Relation::StepParent(_) => {
                        (msg::KIN_STEP_PARENT, Relation::Ancestor(count), "ancestor")
                    }
                    Relation::ChildInLaw(_) => (
                        msg::KIN_CHILD_IN_LAW,
                        Relation::Descendant(count),
                        "descendant",
                    ),
                    _ => (
                        msg::KIN_STEP_CHILD,
                        Relation::Descendant(count),
                        "descendant",
                    ),
                };
                let base = self.relation(base, sex);
                self.format(
                    id,
                    &[
                        ("generations", generations(count)),
                        ("sex", sex_key),
                        (name, base.into()),
                    ],
                )
            }
        }
    }

    /// The sentence saying what `second` is to `first`, for example
    /// "Odon Valbrume is the great-uncle of Aube Valbrume". `sex` is the
    /// second person's.
    pub fn relation_sentence(
        &self,
        first: &str,
        second: &str,
        relation: Relation,
        sex: Sex,
    ) -> String {
        let name = self.relation(relation, sex);
        self.format(
            msg::KINSHIP_RELATION,
            &[
                ("vowel", yes_no(starts_with_vowel(&name, false))),
                ("elision", yes_no(starts_with_vowel(first, true))),
                ("relation", name.into()),
                ("first", first.into()),
                ("second", second.into()),
                ("sex", sex_key(sex).into()),
            ],
        )
    }

    /// A whole number with the digits grouped by thousands, for example
    /// "12,345" in English and "12 345" in French.
    pub fn integer(&self, value: u128) -> String {
        self.digits(&value.to_string())
    }

    /// The decimal digits of a whole number of any size (for example a Sosa
    /// number), grouped like [`Self::integer`].
    pub fn digits(&self, digits: &str) -> String {
        group_thousands(digits, self.separators().0)
    }

    /// A number with `digits` decimals, for example "72.5" in English and
    /// "72,5" in French.
    pub fn decimal(&self, value: f64, digits: usize) -> String {
        let (thousands, decimal) = self.separators();
        let text = format!("{:.digits$}", value.abs());
        let (whole, fraction) = text.split_once('.').unwrap_or((&text, ""));
        let mut out = String::new();
        // A value rounded to zero has no sign.
        if value < 0.0 && text.chars().any(|c| c.is_ascii_digit() && c != '0') {
            out.push('-');
        }
        out.push_str(&group_thousands(whole, thousands));
        if !fraction.is_empty() {
            out.push(decimal);
            out.push_str(fraction);
        }
        out
    }

    /// A share from 0 to 1 as a percentage, for example "71%" or "71 %".
    /// Shares close to 0 or 1 keep a decimal, so that they are never shown
    /// as 0 or 100 when they are not.
    pub fn percent(&self, share: f64) -> String {
        let percent = (share * 100.0).clamp(0.0, 100.0);
        if percent > 0.0 && percent < 0.05 {
            let value = self.decimal(0.1, 1);
            return self.format(msg::STATS_PERCENT_BELOW, &[("value", value.into())]);
        }
        let near_ends = (percent > 0.0 && percent < 1.0) || (percent > 99.0 && percent < 100.0);
        let value = if near_ends {
            self.decimal(percent.min(99.94), 1)
        } else {
            self.decimal(percent, 0)
        };
        self.format(msg::STATS_PERCENT, &[("value", value.into())])
    }

    /// Separators of thousands and of decimals. Locale data rather than
    /// text: French groups digits with a narrow no-break space.
    fn separators(&self) -> (&'static str, char) {
        match self.language {
            Language::English => (",", '.'),
            Language::French => ("\u{202F}", ','),
        }
    }
}

/// The value of the `$sex` argument of relationship names.
fn sex_key(sex: Sex) -> &'static str {
    match sex {
        Sex::Male => "male",
        Sex::Female => "female",
        Sex::Unknown => "other",
    }
}

fn yes_no(value: bool) -> Arg<'static> {
    Arg::from(if value { "yes" } else { "no" })
}

/// Whether a text starts with a vowel (or an h, when `h_too`), for the
/// elisions of some languages ("l’oncle", "d’Aube").
fn starts_with_vowel(text: &str, h_too: bool) -> bool {
    let Some(first) = text.trim_start().chars().next() else {
        return false;
    };
    let folded = fold(&first.to_string());
    match folded.chars().next() {
        Some('a' | 'e' | 'i' | 'o' | 'u' | 'y') => true,
        Some('h') => h_too,
        _ => false,
    }
}

/// `digits` grouped by three from the right with `separator`.
fn group_thousands(digits: &str, separator: &str) -> String {
    let mut out = String::with_capacity(digits.len() + digits.len() / 3 * separator.len());
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            out.push_str(separator);
        }
        out.push(digit);
    }
    out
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
            "tree",
            "error",
            "name",
            "action",
            "reason",
            "path",
            "month",
            "year",
            "date",
            "start",
            "end",
            "number",
            "names",
            "place",
            "source",
            "event",
            "first",
            "second",
            "birth",
            "death",
            "relation",
            "sex",
            "married",
            "older",
            "vowel",
            "elision",
            "ancestor",
            "descendant",
            "value",
            "known",
            "possible",
            "original",
            "role",
            "details",
            "version",
            "persons",
            "events",
            "places",
            "warnings",
            "comment",
            "note",
            "latitude",
            "longitude",
            "title",
            "code",
            "dates",
        ]
        .into_iter()
        .map(|name| (name, FluentValue::from("x")))
        .chain([
            ("day", FluentValue::from(1)),
            ("count", FluentValue::from(2)),
            ("ancestors", FluentValue::from(1)),
            ("others", FluentValue::from(1)),
            ("min", FluentValue::from(1)),
            ("max", FluentValue::from(500)),
            ("generations", FluentValue::from(7)),
            ("greats", FluentValue::from(5)),
            ("degree", FluentValue::from(12)),
            ("removed", FluentValue::from(3)),
            ("age", FluentValue::from(80)),
            ("youngest_min", FluentValue::from(1)),
            ("youngest_max", FluentValue::from(40)),
            ("oldest_min", FluentValue::from(20)),
            ("oldest_max", FluentValue::from(120)),
            ("items", FluentValue::from("x")),
            ("shown", FluentValue::from("x")),
            ("total", FluentValue::from("x")),
            ("current", FluentValue::from("x")),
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
    fn days_of_other_calendars_are_written_out() {
        let en = Localizer::new(Language::English);
        let fr = Localizer::new(Language::French);
        assert_eq!(en.day_month_year(1700, 2, 29), "29 February 1700");
        assert_eq!(fr.day_month_year(1700, 2, 1), "1er février 1700");
        let thermidor = RepublicanDate::new(2, 11, 9).unwrap();
        assert_eq!(en.republican_date(&thermidor), "9 Thermidor, Year II");
        assert_eq!(fr.republican_date(&thermidor), "9 thermidor an II");
        let first = RepublicanDate::new(14, 1, 1).unwrap();
        assert_eq!(fr.republican_date(&first), "1er vendémiaire an XIV");
        let complementary = RepublicanDate::new(3, RepublicanDate::COMPLEMENTARY, 6).unwrap();
        assert_eq!(
            en.republican_date(&complementary),
            "Complementary day 6, Year III"
        );
        assert_eq!(
            fr.republican_date(&complementary),
            "6e jour complémentaire an III"
        );
        let first_complementary = RepublicanDate::new(3, RepublicanDate::COMPLEMENTARY, 1).unwrap();
        assert_eq!(
            fr.republican_date(&first_complementary),
            "1er jour complémentaire an III"
        );
        assert_eq!(en.republican_year(8), "Year VIII");
        assert_eq!(fr.republican_year(8), "an VIII");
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
    fn timeline_filter_values_follow_each_language() {
        let en = Localizer::new(Language::English);
        let fr = Localizer::new(Language::French);
        let value = |localizer: &Localizer, id: MessageId, n: usize| {
            localizer.format(id, &[("count", n.into())])
        };
        assert_eq!(value(&en, msg::TIMELINE_TYPES_VALUE, 0), "All");
        assert_eq!(value(&en, msg::TIMELINE_TYPES_VALUE, 3), "3 hidden");
        assert_eq!(value(&fr, msg::TIMELINE_TYPES_VALUE, 1), "1 masqué");
        assert_eq!(value(&fr, msg::TIMELINE_TYPES_VALUE, 3), "3 masqués");
        assert_eq!(value(&en, msg::TIMELINE_PERSONS_VALUE, 0), "Everyone");
        assert_eq!(value(&en, msg::TIMELINE_PERSONS_VALUE, 1), "1 person");
        assert_eq!(value(&fr, msg::TIMELINE_PERSONS_VALUE, 0), "Tout le monde");
        assert_eq!(value(&fr, msg::TIMELINE_PERSONS_VALUE, 2), "2 personnes");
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
    fn marriages_are_named_after_their_ceremony() {
        let (en, fr) = (
            Localizer::new(Language::English),
            Localizer::new(Language::French),
        );
        let person = PersonId::from_raw(1);
        let mut marriage = Event::new(
            geneiced_core::EventId::from_raw(1),
            EventKind::Marriage,
            geneiced_core::Participants::single(person),
        );
        assert_eq!(en.event_name(&marriage, None), "Marriage");
        assert_eq!(en.ceremony(None), "Not specified");
        marriage.ceremony = Some(Ceremony::Religious);
        assert_eq!(en.event_name(&marriage, None), "Religious marriage");
        assert_eq!(fr.event_name(&marriage, None), "Mariage religieux");
        marriage.ceremony = Some(Ceremony::Civil);
        assert_eq!(fr.event_name(&marriage, None), "Mariage civil");
        assert_eq!(fr.ceremony(Some(Ceremony::Civil)), "Civile");
        let census = Event {
            kind: EventKind::Custom(geneiced_core::EventTypeId::from_raw(1)),
            ceremony: None,
            ..marriage
        };
        assert_eq!(fr.event_name(&census, Some("Recensement")), "Recensement");
    }

    #[test]
    fn relationships_are_named_in_each_language() {
        let en = Localizer::new(Language::English);
        let fr = Localizer::new(Language::French);
        let cousin = |degree, removed, older, half| Relation::Cousin {
            degree,
            removed,
            older,
            half,
        };
        let uncle = |generations, half| Relation::Uncle { generations, half };
        let nephew = |generations, half| Relation::Nephew { generations, half };
        let cases = [
            (Relation::Ancestor(1), Sex::Male, "father", "père"),
            (
                Relation::Ancestor(2),
                Sex::Unknown,
                "grandparent",
                "grand-parent",
            ),
            (
                Relation::Ancestor(4),
                Sex::Female,
                "great-great-grandmother",
                "arrière-arrière-grand-mère",
            ),
            (
                Relation::Ancestor(5),
                Sex::Male,
                "3rd great-grandfather",
                "grand-père à la 5e génération",
            ),
            (
                Relation::Ancestor(23),
                Sex::Male,
                "21st great-grandfather",
                "grand-père à la 23e génération",
            ),
            (
                Relation::Ancestor(13),
                Sex::Female,
                "11th great-grandmother",
                "grand-mère à la 13e génération",
            ),
            (Relation::Descendant(1), Sex::Unknown, "child", "enfant"),
            (
                Relation::Descendant(3),
                Sex::Female,
                "great-granddaughter",
                "arrière-petite-fille",
            ),
            (
                Relation::Descendant(6),
                Sex::Male,
                "4th great-grandson",
                "petit-fils à la 6e génération",
            ),
            (
                Relation::Sibling { half: false },
                Sex::Female,
                "sister",
                "sœur",
            ),
            (
                Relation::Sibling { half: true },
                Sex::Male,
                "half-brother",
                "demi-frère",
            ),
            (uncle(1, false), Sex::Female, "aunt", "tante"),
            (uncle(2, false), Sex::Male, "great-uncle", "grand-oncle"),
            (
                uncle(3, true),
                Sex::Male,
                "half-great-great-uncle",
                "demi-arrière-grand-oncle",
            ),
            (
                uncle(4, false),
                Sex::Female,
                "3rd great-aunt",
                "arrière-arrière-grand-tante",
            ),
            (
                uncle(5, false),
                Sex::Male,
                "4th great-uncle",
                "grand-oncle à la 5e génération",
            ),
            (
                nephew(1, false),
                Sex::Unknown,
                "nephew or niece",
                "neveu ou nièce",
            ),
            (nephew(2, false), Sex::Female, "great-niece", "petite-nièce"),
            (
                cousin(1, 0, false, false),
                Sex::Male,
                "first cousin",
                "cousin germain",
            ),
            (
                cousin(1, 0, false, false),
                Sex::Female,
                "first cousin",
                "cousine germaine",
            ),
            (
                cousin(2, 0, false, false),
                Sex::Female,
                "second cousin",
                "cousine issue de germain",
            ),
            (
                cousin(3, 0, false, false),
                Sex::Male,
                "third cousin",
                "cousin au 3e degré",
            ),
            (
                cousin(12, 0, false, false),
                Sex::Male,
                "12th cousin",
                "cousin au 12e degré",
            ),
            (
                cousin(1, 1, true, false),
                Sex::Male,
                "first cousin once removed",
                "oncle à la mode de Bretagne",
            ),
            (
                cousin(1, 1, false, false),
                Sex::Female,
                "first cousin once removed",
                "nièce à la mode de Bretagne",
            ),
            (
                cousin(1, 2, true, false),
                Sex::Male,
                "first cousin twice removed",
                "cousin germain, à 2 générations d’écart",
            ),
            (
                cousin(2, 1, false, false),
                Sex::Male,
                "second cousin once removed",
                "cousin issu de germain, à 1 génération d’écart",
            ),
            (
                cousin(3, 3, false, true),
                Sex::Female,
                "half-third cousin 3 times removed",
                "demi-cousine au 3e degré, à 3 générations d’écart",
            ),
            (
                Relation::Partner { married: true },
                Sex::Female,
                "wife",
                "épouse",
            ),
            (
                Relation::Partner { married: false },
                Sex::Male,
                "partner",
                "conjoint",
            ),
            (
                Relation::ParentInLaw(1),
                Sex::Male,
                "father-in-law",
                "beau-père",
            ),
            (
                Relation::ParentInLaw(2),
                Sex::Female,
                "grandmother-in-law",
                "grand-mère par alliance",
            ),
            (Relation::ChildInLaw(1), Sex::Male, "son-in-law", "gendre"),
            (
                Relation::ChildInLaw(2),
                Sex::Female,
                "granddaughter-in-law",
                "petite-fille par alliance",
            ),
            (
                Relation::SiblingInLaw,
                Sex::Female,
                "sister-in-law",
                "belle-sœur",
            ),
            (
                Relation::StepParent(1),
                Sex::Female,
                "stepmother",
                "belle-mère",
            ),
            (
                Relation::StepParent(2),
                Sex::Male,
                "step-grandfather",
                "grand-père par alliance",
            ),
            (Relation::StepChild(1), Sex::Male, "stepson", "beau-fils"),
            (
                Relation::StepChild(1),
                Sex::Unknown,
                "stepchild",
                "beau-fils ou belle-fille",
            ),
        ];
        for (relation, sex, english, french) in cases {
            assert_eq!(en.relation(relation, sex), english, "{relation:?} {sex:?}");
            assert_eq!(fr.relation(relation, sex), french, "{relation:?} {sex:?}");
        }
    }

    #[test]
    fn relationship_sentences_follow_each_language() {
        let en = Localizer::new(Language::English);
        let fr = Localizer::new(Language::French);
        let uncle = Relation::Uncle {
            generations: 2,
            half: false,
        };
        assert_eq!(
            en.relation_sentence("Aube Valbrume", "Odon Valbrume", uncle, Sex::Male),
            "Odon Valbrume is the great-uncle of Aube Valbrume."
        );
        assert_eq!(
            fr.relation_sentence("Aube Valbrume", "Odon Valbrume", uncle, Sex::Male),
            "Odon Valbrume est le grand-oncle d’Aube Valbrume."
        );
        assert_eq!(
            fr.relation_sentence("Hélène Corbel", "Léa Corbel", uncle, Sex::Female),
            "Léa Corbel est la grand-tante d’Hélène Corbel."
        );
        assert_eq!(
            fr.relation_sentence(
                "Marc Corbel",
                "Odon Valbrume",
                Relation::Ancestor(3),
                Sex::Male
            ),
            "Odon Valbrume est l’arrière-grand-père de Marc Corbel."
        );
        assert_eq!(
            fr.relation_sentence(
                "Marc Corbel",
                "Isaure Corbel",
                Relation::Descendant(1),
                Sex::Unknown
            ),
            "Isaure Corbel est l’enfant de Marc Corbel."
        );
    }

    #[test]
    fn numbers_follow_each_language() {
        let en = Localizer::new(Language::English);
        let fr = Localizer::new(Language::French);
        assert_eq!(en.integer(0), "0");
        assert_eq!(en.integer(999), "999");
        assert_eq!(en.integer(1_284), "1,284");
        assert_eq!(en.integer(12_345_678), "12,345,678");
        assert_eq!(
            en.digits("1606938044258990275541962092341162602522202993782792835301376"),
            "1,606,938,044,258,990,275,541,962,092,341,162,602,522,202,993,782,792,835,301,376"
        );
        assert_eq!(fr.integer(1_284), "1\u{202F}284");
        assert_eq!(en.decimal(72.04, 1), "72.0");
        assert_eq!(fr.decimal(1234.56, 1), "1\u{202F}234,6");
        assert_eq!(en.decimal(-0.01, 1), "0.0");
        assert_eq!(en.decimal(-2.5, 1), "-2.5");
        assert_eq!(en.percent(0.71), "71%");
        assert_eq!(fr.percent(0.71), "71\u{202F}%");
        assert_eq!(en.percent(1.0), "100%");
        assert_eq!(en.percent(0.0), "0%");
        assert_eq!(en.percent(0.9999), "99.9%");
        assert_eq!(en.percent(0.995), "99.5%");
        assert_eq!(en.percent(0.004), "0.4%");
        assert_eq!(en.percent(0.000_01), "< 0.1%");
        assert_eq!(fr.percent(0.004), "0,4\u{202F}%");
    }

    #[test]
    fn missing_messages_fall_back_to_their_identifier() {
        let en = Localizer::new(Language::English);
        assert_eq!(en.text(MessageId("no-such-message")), "no-such-message");
    }
}
