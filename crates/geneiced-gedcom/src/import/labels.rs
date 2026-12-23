//! What the tags of facts, family events and roles are called.

use geneiced_core::search::fold;
use geneiced_core::{Ceremony, EventKind};
use geneiced_i18n::{MessageId, msg};

/// Record-keeping of the software that wrote the file, of no use to the
/// reader: not imported, and not reported either.
const TECHNICAL: [&str; 11] = [
    "CHAN", "CREA", "RIN", "UID", "_UID", "EXID", "AFN", "RFN", "SUBM", "SUBN", "TRLR",
];

pub(crate) fn is_technical(tag: &str) -> bool {
    TECHNICAL.contains(&tag)
}

/// The built-in kind of a person's event.
pub(crate) fn built_in(tag: &str) -> Option<EventKind> {
    match tag {
        "BIRT" => Some(EventKind::Birth),
        "BAPM" | "CHR" | "CHRA" => Some(EventKind::Baptism),
        "DEAT" => Some(EventKind::Death),
        _ => None,
    }
}

/// The name of a fact of a person that Geneiced has no field for.
pub(crate) fn person_fact(tag: &str) -> Option<MessageId> {
    Some(match tag {
        "ADOP" => msg::IMPORT_FACT_ADOPTION,
        "BARM" => msg::IMPORT_FACT_BAR_MITZVAH,
        "BASM" => msg::IMPORT_FACT_BAT_MITZVAH,
        "BLES" => msg::IMPORT_FACT_BLESSING,
        "BURI" => msg::IMPORT_FACT_BURIAL,
        "CAST" => msg::IMPORT_FACT_CASTE,
        "CENS" => msg::IMPORT_FACT_CENSUS,
        "CONF" => msg::IMPORT_FACT_CONFIRMATION,
        "CREM" => msg::IMPORT_FACT_CREMATION,
        "DSCR" => msg::IMPORT_FACT_DESCRIPTION,
        "EDUC" => msg::IMPORT_FACT_EDUCATION,
        "EMIG" => msg::IMPORT_FACT_EMIGRATION,
        "FACT" => msg::IMPORT_FACT_OTHER,
        "FCOM" => msg::IMPORT_FACT_FIRST_COMMUNION,
        "GRAD" => msg::IMPORT_FACT_GRADUATION,
        "IDNO" => msg::IMPORT_FACT_IDENTIFICATION,
        "IMMI" => msg::IMPORT_FACT_IMMIGRATION,
        "NATI" => msg::IMPORT_FACT_NATIONALITY,
        "NATU" => msg::IMPORT_FACT_NATURALISATION,
        "NCHI" => msg::IMPORT_FACT_CHILDREN,
        "NMR" => msg::IMPORT_FACT_MARRIAGES,
        "ORDN" => msg::IMPORT_FACT_ORDINATION,
        "PROB" => msg::IMPORT_FACT_PROBATE,
        "PROP" => msg::IMPORT_FACT_PROPERTY,
        "RELI" => msg::IMPORT_FACT_RELIGION,
        "RESI" => msg::IMPORT_FACT_RESIDENCE,
        "RETI" => msg::IMPORT_FACT_RETIREMENT,
        "SSN" => msg::IMPORT_FACT_SOCIAL_SECURITY,
        "WILL" => msg::IMPORT_FACT_WILL,
        _ => return None,
    })
}

/// The name of an event of a couple, marriages aside.
pub(crate) fn family_event(tag: &str) -> Option<MessageId> {
    Some(match tag {
        "ANUL" => msg::IMPORT_FACT_ANNULMENT,
        "DIV" => msg::IMPORT_FACT_DIVORCE,
        "DIVF" => msg::IMPORT_FACT_DIVORCE_FILED,
        "ENGA" => msg::IMPORT_FACT_ENGAGEMENT,
        "EVEN" => msg::IMPORT_FACT_EVENT,
        "MARB" => msg::IMPORT_FACT_BANNS,
        "MARC" => msg::IMPORT_FACT_MARRIAGE_CONTRACT,
        "MARL" => msg::IMPORT_FACT_MARRIAGE_LICENCE,
        "MARS" => msg::IMPORT_FACT_MARRIAGE_SETTLEMENT,
        _ => return None,
    })
}

/// The name of a fact of a couple.
pub(crate) fn family_fact(tag: &str) -> Option<MessageId> {
    match tag {
        "CENS" | "FACT" | "NCHI" | "RESI" => person_fact(tag),
        _ => None,
    }
}

/// The ceremony named by the type of a marriage.
pub(crate) fn ceremony(marriage_type: &str) -> Option<Ceremony> {
    match fold(marriage_type).as_str() {
        "civil" | "civile" | "civil marriage" | "mariage civil" => Some(Ceremony::Civil),
        "religious" | "religieux" | "religieuse" | "religious marriage" | "mariage religieux"
        | "church" => Some(Ceremony::Religious),
        _ => None,
    }
}

/// How the role of a person is named.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Role<'t> {
    /// Nothing is known of their role.
    Unknown,
    /// A message, which may depend on the sex of the person (`$sex`).
    Message(MessageId),
    /// As the file names it.
    Named(&'t str),
}

/// The role `role` (one of those of GEDCOM 7, or a free text before), with
/// the words the file explains it with.
pub(crate) fn role<'t>(role: &'t str, phrase: &'t str) -> Role<'t> {
    if !phrase.is_empty() {
        return Role::Named(phrase);
    }
    Role::Message(match role {
        "" | "OTHER" => return Role::Unknown,
        "CHIL" => msg::IMPORT_ROLE_CHILD_OF,
        "CLERGY" => msg::IMPORT_ROLE_CLERGY,
        "FATH" => msg::IMPORT_ROLE_FATHER,
        "FRIEND" => msg::IMPORT_ROLE_FRIEND,
        "GODP" => msg::IMPORT_ROLE_GODPARENT,
        "HUSB" | "SPOU" | "WIFE" => msg::IMPORT_ROLE_SPOUSE,
        "MOTH" => msg::IMPORT_ROLE_MOTHER,
        "MULTIPLE" => msg::IMPORT_ROLE_MULTIPLE,
        "NGHBR" => msg::IMPORT_ROLE_NEIGHBOUR,
        "OFFICIATOR" => msg::IMPORT_ROLE_OFFICIANT,
        "PARENT" => msg::IMPORT_ROLE_PARENT,
        "WITN" => msg::IMPORT_ROLE_WITNESS,
        other => return Role::Named(other),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ceremonies_are_read_in_both_languages() {
        assert_eq!(ceremony("Civil"), Some(Ceremony::Civil));
        assert_eq!(ceremony("RELIGIOUS"), Some(Ceremony::Religious));
        assert_eq!(ceremony("Mariage religieux"), Some(Ceremony::Religious));
        assert_eq!(ceremony("Common law"), None);
        assert_eq!(ceremony(""), None);
    }

    #[test]
    fn roles_are_named_by_their_words_first() {
        assert_eq!(role("OTHER", ""), Role::Unknown);
        assert_eq!(role("OTHER", "Neighbour"), Role::Named("Neighbour"));
        assert_eq!(role("WITN", ""), Role::Message(msg::IMPORT_ROLE_WITNESS));
        assert_eq!(role("Parrain", ""), Role::Named("Parrain"));
    }
}
