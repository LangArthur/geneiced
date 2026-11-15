//! Lines of a GEDCOM 7 data stream: levels, tags, cross-reference
//! identifiers and payloads, with the escaping rules of the format.

use std::borrow::Cow;
use std::fmt::{self, Write as _};

/// Line terminator of every line. GEDCOM 7 accepts CR, LF or CRLF, as long
/// as one of them is used throughout; CRLF is read by the most software.
const NEWLINE: &str = "\r\n";

/// The kinds of records, named by the letter that starts their identifier.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RecordKind {
    Individual,
    Family,
    Source,
    Multimedia,
}

/// A cross-reference identifier, such as `@I1@`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Xref {
    kind: RecordKind,
    /// Numbered from 1 within each kind.
    number: usize,
}

impl Xref {
    /// The identifier of the record at `index` (from 0) among its kind.
    pub(crate) fn new(kind: RecordKind, index: usize) -> Self {
        Self {
            kind,
            number: index.saturating_add(1),
        }
    }
}

impl fmt::Display for Xref {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let letter = match self.kind {
            RecordKind::Individual => 'I',
            RecordKind::Family => 'F',
            RecordKind::Source => 'S',
            RecordKind::Multimedia => 'O',
        };
        write!(f, "@{letter}{}@", self.number)
    }
}

/// Writes the lines of a data stream into a string.
#[derive(Debug)]
pub(crate) struct Lines {
    out: String,
}

impl Lines {
    pub(crate) fn new() -> Self {
        // GEDCOM 7 recommends starting the stream with a byte-order mark.
        Self {
            out: String::from('\u{FEFF}'),
        }
    }

    pub(crate) fn finish(self) -> String {
        self.out
    }

    /// The first line of a record: level 0 with its identifier.
    pub(crate) fn record(&mut self, xref: Xref, tag: &str) {
        // Writing to a String cannot fail.
        let _ = write!(self.out, "0 {xref} {tag}{NEWLINE}");
    }

    /// A structure without payload, such as `HEAD` or `TRLR`.
    pub(crate) fn tag(&mut self, level: u8, tag: &str) {
        self.payload(level, tag, "");
    }

    /// A structure pointing to a record.
    pub(crate) fn pointer(&mut self, level: u8, tag: &str, xref: Xref) {
        let _ = write!(self.out, "{level} {tag} {xref}{NEWLINE}");
    }

    /// A payload kept on one line: line breaks become spaces. Used for
    /// names, places, types and other short values.
    pub(crate) fn line(&mut self, level: u8, tag: &str, value: &str) {
        let value = clean(value);
        let value = if value.contains(['\r', '\n']) {
            Cow::Owned(value.replace("\r\n", " ").replace(['\r', '\n'], " "))
        } else {
            value
        };
        self.payload(level, tag, &value);
    }

    /// A text payload that may span several lines: every line after the
    /// first goes in a `CONT` line one level below.
    pub(crate) fn text(&mut self, level: u8, tag: &str, value: &str) {
        let value = clean(value);
        let value = value.replace("\r\n", "\n").replace('\r', "\n");
        let mut lines = value.split('\n');
        self.payload(level, tag, lines.next().unwrap_or_default());
        for line in lines {
            self.payload(level.saturating_add(1), "CONT", line);
        }
    }

    /// Writes a payload free of banned characters and line breaks. An empty
    /// payload is left out, with no trailing space.
    fn payload(&mut self, level: u8, tag: &str, value: &str) {
        let _ = write!(self.out, "{level} {tag}");
        if !value.is_empty() {
            self.out.push(' ');
            // A payload starting with `@` would read as a pointer: GEDCOM 7
            // doubles that first `@`.
            if value.starts_with('@') {
                self.out.push('@');
            }
            self.out.push_str(value);
        }
        self.out.push_str(NEWLINE);
    }
}

/// Characters GEDCOM 7 forbids in a data stream: C0 controls other than tab,
/// line feed and carriage return, DEL, C1 controls and the two noncharacters
/// U+FFFE and U+FFFF. (Surrogates cannot occur in a Rust string.)
fn is_banned(c: char) -> bool {
    matches!(
        c,
        '\u{0}'..='\u{8}'
            | '\u{B}'
            | '\u{C}'
            | '\u{E}'..='\u{1F}'
            | '\u{7F}'..='\u{9F}'
            | '\u{FFFE}'
            | '\u{FFFF}'
    )
}

/// Removes the characters GEDCOM 7 forbids.
fn clean(value: &str) -> Cow<'_, str> {
    if value.chars().any(is_banned) {
        Cow::Owned(value.chars().filter(|c| !is_banned(*c)).collect())
    } else {
        Cow::Borrowed(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn written(write: impl FnOnce(&mut Lines)) -> String {
        let mut lines = Lines::new();
        write(&mut lines);
        lines
            .finish()
            .trim_start_matches('\u{FEFF}')
            .replace(NEWLINE, "\n")
    }

    #[test]
    fn identifiers_are_numbered_from_one_by_kind() {
        assert_eq!(Xref::new(RecordKind::Individual, 0).to_string(), "@I1@");
        assert_eq!(Xref::new(RecordKind::Family, 9).to_string(), "@F10@");
        assert_eq!(Xref::new(RecordKind::Source, 1).to_string(), "@S2@");
        assert_eq!(Xref::new(RecordKind::Multimedia, 2).to_string(), "@O3@");
    }

    #[test]
    fn the_stream_starts_with_a_byte_order_mark_and_uses_crlf() {
        let mut lines = Lines::new();
        lines.tag(0, "HEAD");
        lines.record(Xref::new(RecordKind::Individual, 0), "INDI");
        lines.pointer(1, "FAMC", Xref::new(RecordKind::Family, 0));
        assert_eq!(
            lines.finish(),
            "\u{FEFF}0 HEAD\r\n0 @I1@ INDI\r\n1 FAMC @F1@\r\n"
        );
    }

    #[test]
    fn empty_payloads_have_no_trailing_space() {
        assert_eq!(
            written(|lines| {
                lines.line(1, "EVEN", "");
                lines.text(2, "NOTE", "");
            }),
            "1 EVEN\n2 NOTE\n"
        );
    }

    #[test]
    fn line_breaks_continue_text_and_flatten_lines() {
        assert_eq!(
            written(|lines| lines.text(1, "NOTE", "first\r\nsecond\n\nfourth\rfifth")),
            "1 NOTE first\n2 CONT second\n2 CONT\n2 CONT fourth\n2 CONT fifth\n"
        );
        assert_eq!(
            written(|lines| lines.line(2, "PLAC", "Lyon\r\nRhône\nFrance")),
            "2 PLAC Lyon Rhône France\n"
        );
    }

    #[test]
    fn a_leading_at_sign_is_doubled_on_every_line() {
        assert_eq!(
            written(|lines| lines.text(1, "NOTE", "@home and @work\n@@twice")),
            "1 NOTE @@home and @work\n2 CONT @@@twice\n"
        );
        assert_eq!(written(|lines| lines.line(1, "OCCU", "@")), "1 OCCU @@\n");
    }

    #[test]
    fn banned_characters_are_removed_but_tabs_are_kept() {
        assert_eq!(
            written(|lines| lines.text(1, "NOTE", "a\u{0}b\u{7}\tc\u{7F}d\u{85}e\u{FFFF}")),
            "1 NOTE ab\tcde\n"
        );
        // A removed character never leaves a stray line break behind.
        assert_eq!(
            written(|lines| lines.line(1, "OCCU", "\u{1B}x")),
            "1 OCCU x\n"
        );
    }
}
