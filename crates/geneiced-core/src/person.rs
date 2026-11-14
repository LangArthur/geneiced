//! Persons of a tree.

use thiserror::Error;

use crate::id::PersonId;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Sex {
    Male,
    Female,
    #[default]
    Unknown,
}

impl Sex {
    pub const ALL: [Sex; 3] = [Sex::Male, Sex::Female, Sex::Unknown];

    /// The sex suggested for the second parent of a person whose first known
    /// parent has this sex.
    pub fn opposite(self) -> Sex {
        match self {
            Sex::Male => Sex::Female,
            Sex::Female => Sex::Male,
            Sex::Unknown => Sex::Unknown,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("invalid picture file name {0:?}")]
pub struct InvalidPictureFile(String);

/// File name of a profile picture, relative to the picture folder of its tree.
///
/// Pictures are always copied into the tree's storage, so this is a bare file
/// name: path separators and relative components are rejected.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PictureFile(String);

impl PictureFile {
    pub fn new(file_name: impl Into<String>) -> Result<Self, InvalidPictureFile> {
        let file_name = file_name.into();
        let valid = !file_name.is_empty()
            && file_name != "."
            && file_name != ".."
            && !file_name
                .chars()
                .any(|c| matches!(c, '/' | '\\' | ':') || c.is_control());
        if valid {
            Ok(Self(file_name))
        } else {
            Err(InvalidPictureFile(file_name))
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// A person of the tree.
///
/// Names may be empty when they are unknown; the interface shows them as
/// "Unknown". Births, deaths and other facts are stored as events.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Person {
    pub id: PersonId,
    /// Ordered first names. Empty when unknown.
    pub first_names: Vec<String>,
    /// Birth (maiden) name. Empty when unknown.
    pub last_name: String,
    pub married_name: Option<String>,
    pub nicknames: Vec<String>,
    pub sex: Sex,
    pub profession: String,
    pub picture: Option<PictureFile>,
    pub notes: String,
}

impl Person {
    /// A person with unknown names and sex.
    pub fn new(id: PersonId) -> Self {
        Self {
            id,
            first_names: Vec::new(),
            last_name: String::new(),
            married_name: None,
            nicknames: Vec::new(),
            sex: Sex::Unknown,
            profession: String::new(),
            picture: None,
            notes: String::new(),
        }
    }

    /// Trims every text field and drops empty names, so that equivalent input
    /// is always stored the same way. Notes keep their inner layout.
    pub fn normalized(mut self) -> Self {
        fn clean_list(list: Vec<String>) -> Vec<String> {
            list.into_iter()
                .map(|item| item.trim().to_owned())
                .filter(|item| !item.is_empty())
                .collect()
        }

        self.first_names = clean_list(self.first_names);
        self.nicknames = clean_list(self.nicknames);
        self.last_name = self.last_name.trim().to_owned();
        self.married_name = self
            .married_name
            .map(|name| name.trim().to_owned())
            .filter(|name| !name.is_empty());
        self.profession = self.profession.trim().to_owned();
        self.notes = self.notes.trim_end().to_owned();
        self
    }

    /// First names joined by spaces, or `None` when unknown.
    pub fn given_names(&self) -> Option<String> {
        (!self.first_names.is_empty()).then(|| self.first_names.join(" "))
    }

    /// Last name, or `None` when unknown.
    pub fn surname(&self) -> Option<&str> {
        (!self.last_name.is_empty()).then_some(self.last_name.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalization_trims_and_drops_empty_names() {
        let person = Person {
            first_names: vec![" Jeanne ".into(), "".into(), "  ".into(), "Marie".into()],
            last_name: "  Dupont ".into(),
            married_name: Some("   ".into()),
            nicknames: vec![" ".into()],
            profession: " baker ".into(),
            notes: "line one\n  line two  \n\n".into(),
            ..Person::new(PersonId::from_raw(1))
        }
        .normalized();

        assert_eq!(person.first_names, ["Jeanne", "Marie"]);
        assert_eq!(person.last_name, "Dupont");
        assert_eq!(person.married_name, None);
        assert!(person.nicknames.is_empty());
        assert_eq!(person.profession, "baker");
        assert_eq!(person.notes, "line one\n  line two");
    }

    #[test]
    fn unknown_names_are_reported_as_missing() {
        let person = Person::new(PersonId::from_raw(1));
        assert_eq!(person.given_names(), None);
        assert_eq!(person.surname(), None);

        let person = Person {
            first_names: vec!["Jean".into(), "Pierre".into()],
            last_name: "Martin".into(),
            ..person
        };
        assert_eq!(person.given_names().as_deref(), Some("Jean Pierre"));
        assert_eq!(person.surname(), Some("Martin"));
    }

    #[test]
    fn opposite_sex_is_used_for_the_second_parent() {
        assert_eq!(Sex::Male.opposite(), Sex::Female);
        assert_eq!(Sex::Female.opposite(), Sex::Male);
        assert_eq!(Sex::Unknown.opposite(), Sex::Unknown);
    }

    #[test]
    fn picture_files_are_bare_file_names() {
        assert!(PictureFile::new("3f2a.png").is_ok());
        for invalid in ["", ".", "..", "a/b.png", "a\\b.png", "C:x.png", "a\nb"] {
            assert!(PictureFile::new(invalid).is_err(), "{invalid:?}");
        }
    }
}
