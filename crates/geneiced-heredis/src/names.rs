//! What the Heredis codes stand for, as far as they are known (see
//! `docs/heredis-format.md`): event types, sexes and the roles of the persons
//! linked to an event.

use geneiced_core::{Ceremony, EventKind, Sex};
use geneiced_i18n::{MessageId, msg};

/// How a Heredis event type is imported.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum KindOf {
    /// A built-in kind of Geneiced, with a ceremony for marriages.
    BuiltIn(EventKind, Option<Ceremony>),
    /// A custom type of this name.
    Custom,
}

/// The kind a Heredis event type becomes.
pub(crate) fn kind_of(code: i64) -> KindOf {
    match code {
        4 => KindOf::BuiltIn(EventKind::Birth, None),
        8 => KindOf::BuiltIn(EventKind::Baptism, None),
        12 => KindOf::BuiltIn(EventKind::Death, None),
        61 => KindOf::BuiltIn(EventKind::Marriage, Some(Ceremony::Civil)),
        68 => KindOf::BuiltIn(EventKind::Marriage, Some(Ceremony::Religious)),
        _ => KindOf::Custom,
    }
}

/// The French name of a Heredis event type, as Heredis shows it. Types not
/// listed keep their sort name (`TriTypeUCD`, in capitals without accents)
/// with only its first letter in capitals.
pub(crate) fn french_type_name(code: i64, sort_name: &str) -> String {
    let known = match code {
        4 => "Naissance",
        5 => "Bénédiction",
        6 => "Inhumation",
        7 => "Recensement",
        8 => "Baptême",
        12 => "Décès",
        13 => "Émigration",
        15 => "Événement",
        17 => "Immigration",
        18 => "Naturalisation",
        19 => "Ordination",
        25 => "Décoration",
        27 => "Service militaire",
        30 => "Domicile",
        31 => "Testament",
        33 => "Titre",
        38 => "Événement après décès",
        58 => "Bans",
        59 => "Contrat de mariage",
        60 => "Certificat de publication des bans",
        61 => "Mariage",
        65 => "Séparation",
        67 => "Annulation du mariage",
        68 => "Mariage religieux",
        87 => "Description physique",
        88 => "Instruction",
        92 => "Nationalité",
        _ => {
            let name = sentence_case(sort_name);
            return if name.is_empty() {
                format!("Événement {code}")
            } else {
                name
            };
        }
    };
    known.to_owned()
}

/// `"AUTRE UNION OFFICIELLE"` → `"Autre union officielle"`.
pub(crate) fn sentence_case(text: &str) -> String {
    let lower = text.trim().to_lowercase();
    let mut chars = lower.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

pub(crate) fn sex(code: i64) -> Sex {
    match code {
        109 => Sex::Male,
        102 => Sex::Female,
        _ => Sex::Unknown,
    }
}

/// The roles of the persons sharing a census or a residence: they are
/// linked to the event, which becomes part of their life.
pub(crate) fn is_sharing_role(role: i64) -> bool {
    matches!(role, 107 | 114 | 120 | 123 | 124)
}

/// How the role of a person linked to an event is named in the event's
/// description.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RoleName {
    /// A message, which may depend on the sex of the person (`$sex`).
    Message(MessageId),
    /// The relationship Heredis writes in the link's title (code 107), or
    /// "member of the household" without one.
    Household,
    /// Persons who only share the event (code 114): no line.
    None,
    /// An unknown code, named by its number.
    Code(i64),
}

pub(crate) fn role_name(role: i64) -> RoleName {
    match role {
        101 => RoleName::Message(msg::IMPORT_ROLE_DECLARANT),
        102 => RoleName::Message(msg::IMPORT_ROLE_REGISTRAR),
        103 => RoleName::Message(msg::IMPORT_ROLE_OFFICIANT),
        104 => RoleName::Message(msg::IMPORT_ROLE_GODPARENT),
        105 => RoleName::Message(msg::IMPORT_ROLE_PRESENT),
        106 => RoleName::Message(msg::IMPORT_ROLE_WITNESS),
        107 => RoleName::Household,
        108 => RoleName::Message(msg::IMPORT_ROLE_NOTARY),
        114 => RoleName::None,
        120 => RoleName::Message(msg::IMPORT_ROLE_HEAD),
        121 => RoleName::Message(msg::IMPORT_ROLE_FATHER),
        122 => RoleName::Message(msg::IMPORT_ROLE_MOTHER),
        123 => RoleName::Message(msg::IMPORT_ROLE_WIFE),
        124 => RoleName::Message(msg::IMPORT_ROLE_CHILD),
        code => RoleName::Code(code),
    }
}

/// The value of `$sex` in messages, as the localiser names sexes.
pub(crate) fn sex_key(sex: Sex) -> &'static str {
    match sex {
        Sex::Male => "male",
        Sex::Female => "female",
        Sex::Unknown => "other",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn type_names_are_french_or_built_from_the_sort_name() {
        assert_eq!(french_type_name(30, "DOMICILE"), "Domicile");
        assert_eq!(french_type_name(13, "EMIGRATION"), "Émigration");
        assert_eq!(french_type_name(99, "SERVICE CIVIQUE"), "Service civique");
        assert_eq!(french_type_name(99, "  "), "Événement 99");
        assert_eq!(sentence_case("ÉTAT CIVIL"), "État civil");
    }

    #[test]
    fn codes_map_to_kinds_sexes_and_roles() {
        assert_eq!(
            kind_of(68),
            KindOf::BuiltIn(EventKind::Marriage, Some(Ceremony::Religious))
        );
        assert_eq!(kind_of(59), KindOf::Custom);
        assert_eq!(sex(109), Sex::Male);
        assert_eq!(sex(102), Sex::Female);
        assert_eq!(sex(63), Sex::Unknown);
        assert!(is_sharing_role(124));
        assert!(!is_sharing_role(106));
        assert_eq!(role_name(114), RoleName::None);
        assert_eq!(role_name(110), RoleName::Code(110));
    }
}
