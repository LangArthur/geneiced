//! User preferences, shared by all the trees of the library.

use crate::history::History;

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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Settings {
    pub language: Language,
    /// `None` follows the operating system's theme, or light when it cannot
    /// be detected.
    pub theme: Option<ThemePreference>,
    undo_history_size: usize,
}

impl Settings {
    pub const UNDO_HISTORY_SIZE_RANGE: std::ops::RangeInclusive<usize> = 1..=500;

    pub fn new(language: Language) -> Self {
        Self {
            language,
            theme: None,
            undo_history_size: History::DEFAULT_CAPACITY,
        }
    }

    pub fn undo_history_size(&self) -> usize {
        self.undo_history_size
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
}
