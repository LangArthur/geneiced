//! Personal names: `Given names /Last name/ suffix`, with the pieces the
//! file gives separately.

use geneiced_core::search::fold;

use crate::import::structure::Node;

/// What a name is, from its `TYPE`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NameKind {
    /// The name at birth, or a name without a type.
    Birth,
    Married,
    /// Any other name of the person.
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Name {
    pub(crate) kind: NameKind,
    pub(crate) first_names: Vec<String>,
    pub(crate) last_name: String,
    pub(crate) prefix: String,
    pub(crate) suffix: String,
    pub(crate) nicknames: Vec<String>,
    /// The married name some software writes inside the birth name.
    pub(crate) married_name: Option<String>,
}

impl Name {
    pub(crate) fn read(node: &Node) -> Self {
        let (before, last, after) = split_payload(node.text());
        let prefix = node.child_text("NPFX");
        let given = match node.child_text("GIVN") {
            "" => before.strip_prefix(prefix).unwrap_or(before),
            given => given,
        };
        let surname = node.child_text("SURN");
        let last_name = if last.is_empty() {
            words(&format!("{} {surname}", node.child_text("SPFX")))
        } else if surname.replace('/', crate::SLASH_IN_NAME) == last {
            words(surname)
        } else {
            words(last)
        };
        let suffix = match node.child_text("NSFX") {
            "" => after,
            suffix => suffix,
        };
        Self {
            kind: kind(node.child_text("TYPE")),
            first_names: given
                .split(|c: char| c.is_whitespace() || c == ',')
                .filter(|name| !name.is_empty())
                .map(str::to_owned)
                .collect(),
            last_name,
            prefix: prefix.to_owned(),
            suffix: suffix.to_owned(),
            nicknames: node
                .all("NICK")
                .flat_map(|nickname| split_list(nickname.text()))
                .collect(),
            married_name: node
                .child("_MARNM")
                .map(|married| {
                    let (before, last, _) = split_payload(married.text());
                    words(if last.is_empty() { before } else { last })
                })
                .filter(|name| !name.is_empty()),
        }
    }

    /// The first names, then the last name.
    pub(crate) fn full(&self) -> String {
        words(&format!(
            "{} {}",
            self.first_names.join(" "),
            self.last_name
        ))
    }
}

/// The parts before, between and after the slashes.
fn split_payload(payload: &str) -> (&str, &str, &str) {
    let Some((before, rest)) = payload.split_once('/') else {
        return (payload.trim(), "", "");
    };
    let (last, after) = rest.split_once('/').unwrap_or((rest, ""));
    (before.trim(), last.trim(), after.trim())
}

fn kind(name_type: &str) -> NameKind {
    match fold(name_type).as_str() {
        "" | "birth" | "maiden" | "naissance" => NameKind::Birth,
        "married" | "marie" | "mariee" | "epouse" => NameKind::Married,
        _ => NameKind::Other,
    }
}

/// The text with single spaces.
fn words(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The parts of a comma-separated list.
pub(crate) fn split_list(text: &str) -> Vec<String> {
    text.split(',')
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .map(str::to_owned)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::import::structure::parse;

    fn name(lines: &str) -> Name {
        let records = parse(&format!("0 HEAD\n0 @I1@ INDI\n1 NAME {lines}")).records;
        Name::read(records[1].child("NAME").unwrap())
    }

    #[track_caller]
    fn check(lines: &str, first_names: &[&str], last_name: &str) {
        let name = name(lines);
        assert_eq!(name.first_names, first_names, "{lines:?}");
        assert_eq!(name.last_name, last_name, "{lines:?}");
    }

    #[test]
    fn names_are_read_from_the_payload() {
        check("Jean  Pierre /Martin/", &["Jean", "Pierre"], "Martin");
        check("Jean-Pierre /de  La Tour/", &["Jean-Pierre"], "de La Tour");
        check("/Martin/", &[], "Martin");
        check("Ilda //", &["Ilda"], "");
        check("Ilda", &["Ilda"], "");
        check("Ilda /Corbel", &["Ilda"], "Corbel");
        check("", &[], "");
    }

    #[test]
    fn the_pieces_complete_the_payload() {
        check(
            "Dr. Jean /de La Tour/ Jr.\n2 NPFX Dr.\n2 SPFX de\n2 SURN La Tour",
            &["Jean"],
            "de La Tour",
        );
        check(
            "\n2 GIVN Jean, Pierre\n2 SPFX de\n2 SURN Brume",
            &["Jean", "Pierre"],
            "de Brume",
        );
        // Geneiced replaces the slashes it cannot write in the payload.
        check(
            "Ann\u{2215}e /Bel\u{2215}court/\n2 GIVN Ann/e\n2 SURN Bel/court",
            &["Ann/e"],
            "Bel/court",
        );
        let name = name("Dr. Jean /Brume/ Jr.\n2 NPFX Dr.\n2 NICK Jeannot, Bibi\n2 NICK le Grand");
        assert_eq!((name.prefix.as_str(), name.suffix.as_str()), ("Dr.", "Jr."));
        assert_eq!(name.nicknames, ["Jeannot", "Bibi", "le Grand"]);
    }

    #[test]
    fn types_and_married_names() {
        assert_eq!(name("Ilda /Corbel/").kind, NameKind::Birth);
        assert_eq!(name("Ilda /Morel/\n2 TYPE MARRIED").kind, NameKind::Married);
        assert_eq!(name("Ilda /Morel/\n2 TYPE married").kind, NameKind::Married);
        assert_eq!(name("Hilda /Corbel/\n2 TYPE aka").kind, NameKind::Other);
        for married in ["Morel", "/Morel/", "Ilda /Morel/"] {
            let name = name(&format!("Ilda /Corbel/\n2 _MARNM {married}"));
            assert_eq!(name.married_name.as_deref(), Some("Morel"), "{married}");
        }
        assert_eq!(name("Ilda /Corbel/").full(), "Ilda Corbel");
    }
}
