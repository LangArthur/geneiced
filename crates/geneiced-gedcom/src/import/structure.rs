//! The structures of a GEDCOM file: its lines, nested by their levels, with
//! the continuation lines joined and the escapes removed.

/// The levels GEDCOM allows have at most two digits.
const MAX_LEVEL_DIGITS: usize = 2;

/// What a structure holds beside its substructures.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) enum Value {
    #[default]
    None,
    Text(String),
    /// The identifier of a record, without its `@`.
    Pointer(String),
}

/// A structure with its substructures; a record at the first level.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Node {
    pub(crate) tag: String,
    /// The identifier of a record, without its `@`.
    pub(crate) xref: Option<String>,
    pub(crate) value: Value,
    pub(crate) children: Vec<Node>,
}

impl Node {
    /// The text of the structure, trimmed; empty for a pointer.
    pub(crate) fn text(&self) -> &str {
        match &self.value {
            Value::Text(text) => text.trim(),
            Value::None | Value::Pointer(_) => "",
        }
    }

    pub(crate) fn pointer(&self) -> Option<&str> {
        match &self.value {
            Value::Pointer(xref) => Some(xref),
            Value::None | Value::Text(_) => None,
        }
    }

    pub(crate) fn all<'n>(&'n self, tag: &'n str) -> impl Iterator<Item = &'n Node> {
        self.children.iter().filter(move |child| child.tag == tag)
    }

    pub(crate) fn child(&self, tag: &str) -> Option<&Node> {
        self.children.iter().find(|child| child.tag == tag)
    }

    /// The text of the first substructure `tag`, empty without one.
    pub(crate) fn child_text(&self, tag: &str) -> &str {
        self.child(tag).map(Node::text).unwrap_or_default()
    }

    /// Whether the structure says nothing at all.
    pub(crate) fn is_empty(&self) -> bool {
        self.children.is_empty() && self.text().is_empty() && self.pointer().is_none()
    }
}

/// The records of a file.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Structure {
    pub(crate) records: Vec<Node>,
    /// Lines that are neither a structure nor the rest of a text.
    pub(crate) stray: Vec<String>,
}

/// Where a payload doubles its `@`: at its start only since GEDCOM 7,
/// everywhere before.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Escapes {
    Leading,
    Everywhere,
}

impl Escapes {
    fn remove(self, payload: &str) -> String {
        match self {
            Escapes::Leading if payload.starts_with("@@") => payload[1..].to_owned(),
            Escapes::Leading => payload.to_owned(),
            Escapes::Everywhere => payload.replace("@@", "@"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Line<'t> {
    level: usize,
    xref: Option<&'t str>,
    tag: &'t str,
    payload: &'t str,
}

impl<'t> Line<'t> {
    /// `level [@identifier@] TAG [payload]`, or `None` for anything else.
    fn parse(line: &'t str) -> Option<Self> {
        let line = line.trim_start();
        let digits = line.bytes().take_while(u8::is_ascii_digit).count();
        if digits == 0 || digits > MAX_LEVEL_DIGITS {
            return None;
        }
        let level = line[..digits].parse().ok()?;
        let rest = &line[digits..];
        let mut rest = rest.strip_prefix([' ', '\t'])?.trim_start();
        let mut xref = None;
        if let Some(after) = rest.strip_prefix('@') {
            let (name, after) = after.split_once('@')?;
            xref = Some(name.trim());
            rest = after.trim_start();
        }
        let (tag, payload) = rest.split_once([' ', '\t']).unwrap_or((rest, ""));
        let valid = !tag.is_empty()
            && tag
                .bytes()
                .all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit() || byte == b'_');
        valid.then_some(Self {
            level,
            xref,
            tag,
            payload,
        })
    }

    fn value(&self, escapes: Escapes) -> Value {
        let payload = self.payload.trim();
        if let Some(xref) = payload
            .strip_prefix('@')
            .and_then(|payload| payload.strip_suffix('@'))
            && !xref.is_empty()
            && !xref.contains('@')
            && !xref.starts_with('#')
        {
            return Value::Pointer(xref.trim().to_owned());
        }
        if self.payload.is_empty() {
            Value::None
        } else {
            Value::Text(escapes.remove(self.payload))
        }
    }
}

fn lines(text: &str) -> impl Iterator<Item = &str> {
    text.trim_start_matches('\u{FEFF}')
        .split(['\r', '\n'])
        .filter(|line| !line.trim().is_empty())
}

/// Whether the text starts like a GEDCOM file.
pub(crate) fn is_gedcom(text: &str) -> bool {
    lines(text)
        .next()
        .and_then(Line::parse)
        .is_some_and(|line| line.level == 0 && line.tag == "HEAD")
}

/// The GEDCOM version the header names, empty without one.
pub(crate) fn version(text: &str) -> &str {
    let mut in_gedc = false;
    for line in lines(text).skip(1).filter_map(Line::parse) {
        match (line.level, line.tag) {
            (0, _) => break,
            (1, tag) => in_gedc = tag == "GEDC",
            (2, "VERS") if in_gedc => return line.payload.trim(),
            _ => {}
        }
    }
    ""
}

/// Reads the records of a file. Nothing is refused: a line that is not a
/// structure continues the text above it, as in the files whose software
/// broke long texts.
pub(crate) fn parse(text: &str) -> Structure {
    let escapes = if version(text).starts_with('7') {
        Escapes::Leading
    } else {
        Escapes::Everywhere
    };
    let mut structure = Structure::default();
    // The open structures, each inside the one before.
    let mut open: Vec<Node> = Vec::new();
    for raw in lines(text) {
        let Some(line) = Line::parse(raw) else {
            continue_text(&mut open, &mut structure.stray, raw);
            continue;
        };
        if matches!(line.tag, "CONT" | "CONC") && line.level > 0 {
            close(&mut open, line.level, &mut structure.records);
            let added = escapes.remove(line.payload);
            let separator = if line.tag == "CONT" { "\n" } else { "" };
            let joined = open
                .last_mut()
                .is_some_and(|node| append(node, separator, &added));
            if !joined {
                structure.stray.push(raw.trim().to_owned());
            }
            continue;
        }
        close(&mut open, line.level, &mut structure.records);
        open.push(Node {
            tag: line.tag.to_owned(),
            xref: line.xref.map(str::to_owned),
            value: line.value(escapes),
            children: Vec::new(),
        });
    }
    close(&mut open, 0, &mut structure.records);
    structure
}

/// Adds a line that is not a structure to the last text.
fn continue_text(open: &mut [Node], stray: &mut Vec<String>, line: &str) {
    let text = line.trim();
    let joined = match open.last_mut() {
        Some(node) if matches!(node.value, Value::Text(_)) => append(node, "\n", text),
        _ => false,
    };
    if !joined {
        stray.push(text.to_owned());
    }
}

/// Adds to the text of a structure, unless it is a pointer.
fn append(node: &mut Node, separator: &str, added: &str) -> bool {
    match &mut node.value {
        Value::Pointer(_) => return false,
        Value::Text(text) => {
            text.push_str(separator);
            text.push_str(added);
        }
        Value::None => node.value = Value::Text(format!("{separator}{added}")),
    }
    true
}

/// Closes the open structures of `level` and deeper.
fn close(open: &mut Vec<Node>, level: usize, records: &mut Vec<Node>) {
    while open.len() > level
        && let Some(node) = open.pop()
    {
        match open.last_mut() {
            Some(parent) => parent.children.push(node),
            None => records.push(node),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn records(text: &str) -> Vec<Node> {
        let structure = parse(text);
        assert_eq!(structure.stray, [] as [&str; 0]);
        structure.records
    }

    #[test]
    fn lines_are_nested_by_their_levels() {
        let records = records(
            "\u{FEFF}0 HEAD\r\n1 GEDC\r\n2 VERS 7.0\r\n0 @I1@ INDI\r\n1 BIRT\r\n2 DATE 1850\r\n\
             1 FAMC @F1@\r\n0 TRLR\r\n",
        );
        assert_eq!(records.len(), 3);
        let person = &records[1];
        assert_eq!(person.xref.as_deref(), Some("I1"));
        assert_eq!(
            person.child("BIRT").map(|birth| birth.child_text("DATE")),
            Some("1850")
        );
        assert_eq!(person.child("FAMC").and_then(Node::pointer), Some("F1"));
        assert_eq!(person.child("BIRT").map(Node::text), Some(""));
    }

    #[test]
    fn every_line_ending_and_indented_lines_are_read() {
        for text in [
            "0 HEAD\n1 NOTE a\n0 TRLR",
            "0 HEAD\r1 NOTE a\r0 TRLR\r",
            "0 HEAD\r\n\r\n  1 NOTE a\r\n0 TRLR",
        ] {
            let records = records(text);
            assert_eq!(records.len(), 2, "{text:?}");
            assert_eq!(records[0].child_text("NOTE"), "a", "{text:?}");
        }
    }

    #[test]
    fn continuations_are_joined() {
        let records = records(
            "0 HEAD\n1 NOTE first\n2 CONT  second\n2 CONT\n2 CONC joi\n2 CONC ned\n1 COPR\n2 CONT x",
        );
        assert_eq!(records[0].child_text("NOTE"), "first\n second\njoined");
        assert_eq!(records[0].child_text("COPR"), "x");
    }

    #[test]
    fn at_signs_are_unescaped_by_version() {
        let old = "0 HEAD\n1 GEDC\n2 VERS 5.5.1\n0 @N1@ NOTE a@@b.example\n1 CONT @@home";
        assert_eq!(version(old), "5.5.1");
        assert_eq!(records(old)[1].text(), "a@b.example\n@home");
        let new = "0 HEAD\n1 GEDC\n2 VERS 7.0\n0 @N1@ SNOTE a@@b.example\n1 CONT @@home";
        assert_eq!(records(new)[1].text(), "a@@b.example\n@home");
    }

    #[test]
    fn calendar_escapes_are_not_pointers() {
        let records = records("0 HEAD\n1 DATE @#DJULIAN@\n1 NOTE @N 1@\n1 NOTE me@home");
        assert_eq!(records[0].child_text("DATE"), "@#DJULIAN@");
        assert_eq!(records[0].children[1].pointer(), Some("N 1"));
        assert_eq!(records[0].children[2].text(), "me@home");
    }

    #[test]
    fn broken_lines_continue_the_text_or_are_kept_aside() {
        let structure = parse(
            "0 HEAD\n0 @I1@ INDI\nnowhere\n1 NOTE Born at home,\n3 rue des Lilas\n1 FAMC @F1@\n\
             2 CONT lost\n123 NOTE too deep",
        );
        let person = &structure.records[1];
        assert_eq!(person.child_text("NOTE"), "Born at home,\n3 rue des Lilas");
        assert_eq!(
            structure.stray,
            ["nowhere", "2 CONT lost", "123 NOTE too deep"]
        );
    }

    #[test]
    fn a_skipped_level_goes_in_the_last_structure() {
        let records = records("0 HEAD\n0 @I1@ INDI\n3 DATE 1850\n1 SEX F");
        assert_eq!(records[1].child_text("DATE"), "1850");
        assert_eq!(records[1].child_text("SEX"), "F");
    }

    #[test]
    fn gedcom_files_start_with_their_header() {
        assert!(is_gedcom("\u{FEFF}0 HEAD\r\n1 GEDC"));
        assert!(!is_gedcom("Dear Ilda,\n0 HEAD"));
        assert!(!is_gedcom(""));
        assert_eq!(version("0 HEAD\n1 SOUR X\n2 VERS 9\n0 @I1@ INDI"), "");
    }
}
