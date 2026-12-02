//! Default profile pictures, one per sex, drawn as single-colour silhouettes
//! and tinted with the person's sex colour.

use geneiced_core::Sex;
use iced::widget::svg::Handle;

const MALE: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><circle cx="32" cy="24" r="12" fill="black"/><path d="M9 62c0-14 10-21 23-21s23 7 23 21z" fill="black"/></svg>"#;
const FEMALE: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><path d="M17 27c0-10 6-17 15-17s15 7 15 17v13c-3 2-7 2-10 0H27c-3 2-7 2-10 0z" fill="black"/><circle cx="32" cy="26" r="11" fill="black"/><path d="M13 62c0-13 8-20 19-20s19 7 19 20z" fill="black"/></svg>"#;
const UNKNOWN: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><circle cx="32" cy="25" r="11" fill="black"/><path d="M11 62c0-13 9-20 21-20s21 7 21 20z" fill="black"/></svg>"#;

/// Handles of the default pictures, created once: a handle identifies its
/// image in the renderer's cache.
#[derive(Debug, Clone)]
pub struct Pictures {
    male: Handle,
    female: Handle,
    unknown: Handle,
}

impl Pictures {
    pub fn new() -> Self {
        Self {
            male: Handle::from_memory(MALE),
            female: Handle::from_memory(FEMALE),
            unknown: Handle::from_memory(UNKNOWN),
        }
    }

    pub fn default_for(&self, sex: Sex) -> &Handle {
        match sex {
            Sex::Male => &self.male,
            Sex::Female => &self.female,
            Sex::Unknown => &self.unknown,
        }
    }
}

impl Default for Pictures {
    fn default() -> Self {
        Self::new()
    }
}
