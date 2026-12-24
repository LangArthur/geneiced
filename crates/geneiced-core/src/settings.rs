//! User preferences, shared by all the trees of the library, and the view
//! options of each tree.

use std::collections::BTreeSet;

use crate::completeness::CompletenessChecks;
use crate::event::EventKind;
use crate::history::History;
use crate::tree::FamilyTree;
use crate::warnings::{ParentAges, WarningChecks, WarningKinds};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Language {
    #[default]
    English,
    French,
}

impl Language {
    pub const ALL: [Language; 2] = [Language::English, Language::French];

    /// BCP 47 language code.
    pub fn code(self) -> &'static str {
        match self {
            Language::English => "en",
            Language::French => "fr",
        }
    }

    pub fn from_code(code: &str) -> Option<Language> {
        Language::ALL
            .into_iter()
            .find(|language| language.code() == code)
    }

    /// The supported language matching an operating system locale such as
    /// `fr-FR`, English otherwise.
    pub fn from_locale(locale: &str) -> Language {
        let primary = locale
            .split(['-', '_'])
            .next()
            .unwrap_or_default()
            .to_ascii_lowercase();
        Language::from_code(&primary).unwrap_or_default()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ThemePreference {
    Light,
    Dark,
}

impl ThemePreference {
    pub const ALL: [ThemePreference; 2] = [ThemePreference::Light, ThemePreference::Dark];
}

/// How a summary card showing every first name makes room for those too
/// long for one line: they are never cut.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum LongNames {
    /// The first names wrap onto as many lines as needed, and the card of
    /// that person grows taller.
    #[default]
    GrowCard,
    /// The card keeps its size, and the first names get a smaller font
    /// until they fit on one line.
    ShrinkText,
}

impl LongNames {
    pub const ALL: [LongNames; 2] = [LongNames::GrowCard, LongNames::ShrinkText];

    /// The value saved in the library.
    pub fn code(self) -> &'static str {
        match self {
            LongNames::GrowCard => "grow_card",
            LongNames::ShrinkText => "shrink_text",
        }
    }

    pub fn from_code(code: &str) -> Option<LongNames> {
        LongNames::ALL.into_iter().find(|mode| mode.code() == code)
    }
}

/// Which of the last name and the first names comes first on a summary
/// card, the other on the line under it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum NameOrder {
    #[default]
    LastNameFirst,
    FirstNamesFirst,
}

impl NameOrder {
    pub const ALL: [NameOrder; 2] = [NameOrder::LastNameFirst, NameOrder::FirstNamesFirst];

    /// The value saved in the library.
    pub fn code(self) -> &'static str {
        match self {
            NameOrder::LastNameFirst => "last_name_first",
            NameOrder::FirstNamesFirst => "first_names_first",
        }
    }

    pub fn from_code(code: &str) -> Option<NameOrder> {
        NameOrder::ALL
            .into_iter()
            .find(|order| order.code() == code)
    }
}

/// What the cards of the persons show.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CardDisplay {
    /// Whether the full card and the person form show the married name
    /// field. Hidden, a married name already recorded is kept.
    pub married_name: bool,
    /// Whether the summary cards (tree view and outside persons) show every
    /// first name, separated by spaces, rather than the first one only.
    pub all_first_names: bool,
    /// How every first name fits on a summary card, when they are shown.
    pub long_names: LongNames,
    /// Which name comes first on the summary cards.
    pub name_order: NameOrder,
    /// Whether a person older than
    /// [`OLDEST_ALIVE`](crate::warnings::OLDEST_ALIVE) cannot be marked as
    /// alive on the full card and the person form. One who already is still
    /// can be unmarked.
    pub hide_alive_when_too_old: bool,
}

impl CardDisplay {
    /// Whether some summary cards may be taller than the others: every first
    /// name is shown, on as many lines as needed.
    pub fn grows_cards(self) -> bool {
        self.all_first_names && self.long_names == LongNames::GrowCard
    }
}

impl Default for CardDisplay {
    fn default() -> Self {
        Self {
            married_name: true,
            all_first_names: false,
            long_names: LongNames::default(),
            name_order: NameOrder::default(),
            hide_alive_when_too_old: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Settings {
    pub language: Language,
    /// `None` follows the operating system's theme, or light when it cannot
    /// be detected.
    pub theme: Option<ThemePreference>,
    /// What the cards of the persons show.
    pub card_display: CardDisplay,
    /// Whether the navigation bar shows the pages' names beside their icons;
    /// reduced, it shows the icons only.
    pub navigation_expanded: bool,
    undo_history_size: usize,
    /// The kinds of data warnings turned on.
    pub warning_kinds: WarningKinds,
    /// The ages checked by the data warnings about parents.
    pub parent_ages: ParentAges,
    /// Whether a complete card needs exact birth, death and marriage dates;
    /// otherwise vague dates count as known.
    pub strict_completion: bool,
    /// Whether Geneiced asks GitHub for its latest version when it starts:
    /// its only access to the network.
    pub check_for_updates: bool,
}

impl Settings {
    pub const UNDO_HISTORY_SIZE_RANGE: std::ops::RangeInclusive<usize> = 1..=500;

    pub fn new(language: Language) -> Self {
        Self {
            language,
            theme: None,
            card_display: CardDisplay::default(),
            navigation_expanded: true,
            undo_history_size: History::DEFAULT_CAPACITY,
            warning_kinds: WarningKinds::ALL,
            parent_ages: ParentAges::default(),
            strict_completion: false,
            check_for_updates: true,
        }
    }

    pub fn undo_history_size(&self) -> usize {
        self.undo_history_size
    }

    /// What the data warnings check on `today`, a day number.
    pub fn warning_checks(&self, today: i64) -> WarningChecks {
        WarningChecks {
            kinds: self.warning_kinds,
            ages: self.parent_ages,
            today,
        }
    }

    /// What a complete card needs.
    pub fn completeness_checks(&self) -> CompletenessChecks {
        CompletenessChecks {
            exact_dates: self.strict_completion,
        }
    }

    /// Sets the undo history size, clamped to [`Self::UNDO_HISTORY_SIZE_RANGE`].
    pub fn set_undo_history_size(&mut self, size: usize) {
        self.undo_history_size = size.clamp(
            *Self::UNDO_HISTORY_SIZE_RANGE.start(),
            *Self::UNDO_HISTORY_SIZE_RANGE.end(),
        );
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self::new(Language::default())
    }
}

/// View options of one tree, saved in the tree's file. They are not part of
/// the tree's data: changing them is not an undoable action.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TreeSettings {
    pub tree_view: TreeViewSettings,
    pub timeline: TimelineSettings,
}

/// Options of the tree view.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TreeViewSettings {
    /// Maximum number of ancestor generations shown above the selected
    /// person in the tree view; `None` shows them all.
    max_generations: Option<u32>,
    /// Whether the selected person's close relatives are shown: their
    /// siblings, and their uncles and aunts.
    show_close_relatives: bool,
}

impl TreeViewSettings {
    pub const MAX_GENERATIONS_RANGE: std::ops::RangeInclusive<u32> = 1..=999;

    pub fn max_generations(&self) -> Option<u32> {
        self.max_generations
    }

    /// Sets the generation limit, clamped to [`Self::MAX_GENERATIONS_RANGE`].
    pub fn set_max_generations(&mut self, limit: Option<u32>) {
        self.max_generations = limit.map(|limit| {
            limit.clamp(
                *Self::MAX_GENERATIONS_RANGE.start(),
                *Self::MAX_GENERATIONS_RANGE.end(),
            )
        });
    }

    pub fn show_close_relatives(&self) -> bool {
        self.show_close_relatives
    }

    pub fn set_show_close_relatives(&mut self, shown: bool) {
        self.show_close_relatives = shown;
    }
}

/// Options of the timeline: the event types it does not show. Types are
/// hidden one by one, so that a new custom type is shown.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TimelineSettings {
    hidden: BTreeSet<EventKind>,
    /// Whether the events of outside persons only are shown.
    include_outside: bool,
}

impl TimelineSettings {
    pub fn is_shown(&self, kind: EventKind) -> bool {
        !self.hidden.contains(&kind)
    }

    pub fn set_shown(&mut self, kind: EventKind, shown: bool) {
        if shown {
            self.hidden.remove(&kind);
        } else {
            self.hidden.insert(kind);
        }
    }

    pub fn include_outside(&self) -> bool {
        self.include_outside
    }

    pub fn set_include_outside(&mut self, included: bool) {
        self.include_outside = included;
    }

    /// The hidden types, in [`EventKind`] order.
    pub fn hidden(&self) -> impl Iterator<Item = EventKind> + '_ {
        self.hidden.iter().copied()
    }

    /// Forgets the hidden custom types that are not in `tree`. Identifiers of
    /// removed types may be given to new types once the tree is reopened, so
    /// this is done when a tree opens. Returns whether something changed.
    pub fn retain_existing(&mut self, tree: &FamilyTree) -> bool {
        let before = self.hidden.len();
        self.hidden.retain(|kind| match kind {
            EventKind::Custom(id) => tree.event_type(*id).is_some(),
            _ => true,
        });
        self.hidden.len() != before
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn language_follows_the_locale() {
        assert_eq!(Language::from_locale("fr-FR"), Language::French);
        assert_eq!(Language::from_locale("FR_ca"), Language::French);
        assert_eq!(Language::from_locale("fr"), Language::French);
        assert_eq!(Language::from_locale("en-US"), Language::English);
        assert_eq!(Language::from_locale("de-DE"), Language::English);
        assert_eq!(Language::from_locale(""), Language::English);
    }

    #[test]
    fn language_codes_round_trip() {
        for language in Language::ALL {
            assert_eq!(Language::from_code(language.code()), Some(language));
        }
        assert_eq!(Language::from_code("de"), None);
    }

    #[test]
    fn undo_history_size_is_clamped() {
        let mut settings = Settings::default();
        assert_eq!(settings.undo_history_size(), 20);
        settings.set_undo_history_size(0);
        assert_eq!(settings.undo_history_size(), 1);
        settings.set_undo_history_size(10_000);
        assert_eq!(settings.undo_history_size(), 500);
        settings.set_undo_history_size(42);
        assert_eq!(settings.undo_history_size(), 42);
    }

    #[test]
    fn updates_are_checked_by_default() {
        assert!(Settings::default().check_for_updates);
    }

    #[test]
    fn completion_is_not_strict_by_default() {
        let mut settings = Settings::default();
        assert_eq!(
            settings.completeness_checks(),
            CompletenessChecks::default()
        );
        settings.strict_completion = true;
        assert!(settings.completeness_checks().exact_dates);
    }

    #[test]
    fn the_navigation_bar_is_expanded_by_default() {
        assert!(Settings::default().navigation_expanded);
    }

    #[test]
    fn cards_show_the_married_name_and_one_first_name_by_default() {
        let display = Settings::default().card_display;
        assert!(display.married_name);
        assert!(!display.all_first_names);
        assert_eq!(display.name_order, NameOrder::LastNameFirst);
        assert_eq!(display.long_names, LongNames::GrowCard);
        assert!(display.hide_alive_when_too_old);
        assert!(!display.grows_cards());
        let all = CardDisplay {
            all_first_names: true,
            ..display
        };
        assert!(all.grows_cards());
        let shrunk = CardDisplay {
            long_names: LongNames::ShrinkText,
            ..all
        };
        assert!(!shrunk.grows_cards());
    }

    #[test]
    fn long_names_codes_round_trip() {
        for mode in LongNames::ALL {
            assert_eq!(LongNames::from_code(mode.code()), Some(mode));
        }
        assert_eq!(LongNames::from_code("cut"), None);
    }

    #[test]
    fn name_order_codes_round_trip() {
        for order in NameOrder::ALL {
            assert_eq!(NameOrder::from_code(order.code()), Some(order));
        }
        assert_eq!(NameOrder::from_code("first_name_first"), None);
    }

    #[test]
    fn every_warning_is_checked_by_default() {
        let mut settings = Settings::default();
        assert_eq!(settings.warning_checks(20_810), WarningChecks::on(20_810));
        settings
            .warning_kinds
            .set(crate::WarningKind::ParentTooOld, false);
        settings.parent_ages = ParentAges::new(16, 60).unwrap();
        let checks = settings.warning_checks(20_810);
        assert!(!checks.kinds.contains(crate::WarningKind::ParentTooOld));
        assert_eq!(checks.ages, settings.parent_ages);
    }

    #[test]
    fn generation_limit_is_clamped() {
        let mut settings = TreeViewSettings::default();
        assert_eq!(settings.max_generations(), None);
        settings.set_max_generations(Some(0));
        assert_eq!(settings.max_generations(), Some(1));
        settings.set_max_generations(Some(5_000));
        assert_eq!(settings.max_generations(), Some(999));
        settings.set_max_generations(Some(12));
        assert_eq!(settings.max_generations(), Some(12));
        settings.set_max_generations(None);
        assert_eq!(settings.max_generations(), None);
    }

    #[test]
    fn timeline_types_are_shown_unless_hidden() {
        let custom = EventKind::Custom(crate::id::EventTypeId::from_raw(3));
        let mut settings = TimelineSettings::default();
        assert!(settings.is_shown(EventKind::Birth) && settings.is_shown(custom));
        settings.set_shown(custom, false);
        settings.set_shown(EventKind::Death, false);
        settings.set_shown(EventKind::Death, false);
        assert!(!settings.is_shown(custom));
        assert_eq!(
            settings.hidden().collect::<Vec<_>>(),
            [EventKind::Death, custom]
        );
        settings.set_shown(EventKind::Death, true);
        assert_eq!(settings.hidden().collect::<Vec<_>>(), [custom]);
    }

    #[test]
    fn hidden_types_of_removed_custom_types_are_forgotten() {
        use crate::event::CustomEventType;
        use crate::operation::Operation;
        use crate::person::Person;

        let mut tree = FamilyTree::new("Tree", Person::new(crate::id::PersonId::from_raw(1)));
        let kept = tree.new_event_type_id();
        tree.apply(&Operation::InsertEventType(CustomEventType {
            id: kept,
            name: "Census".into(),
        }))
        .unwrap();
        let removed = crate::id::EventTypeId::from_raw(kept.raw() + 1);
        let mut settings = TimelineSettings::default();
        settings.set_shown(EventKind::Baptism, false);
        settings.set_shown(EventKind::Custom(kept), false);
        settings.set_shown(EventKind::Custom(removed), false);
        assert!(settings.retain_existing(&tree));
        assert_eq!(
            settings.hidden().collect::<Vec<_>>(),
            [EventKind::Baptism, EventKind::Custom(kept)]
        );
        assert!(!settings.retain_existing(&tree));
    }
}
