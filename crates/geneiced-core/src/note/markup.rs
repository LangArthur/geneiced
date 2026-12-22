//! The Markdown of a note, styled line by line as it is typed: the editor
//! shows the source, its headings, emphasis, code and links in their style
//! and the characters of the syntax set apart.
//!
//! Only the common syntax is recognised, line by line, the fenced code
//! blocks being the only state carried from a line to the next.

use std::ops::Range;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Markup {
    /// Characters of the syntax: heading and quote marks, list bullets,
    /// emphasis and code delimiters, code fences, link brackets and
    /// targets, rules, escapes.
    Syntax,
    Heading,
    Strong,
    Emphasis,
    StrongEmphasis,
    /// Inline code, and the lines of a code block.
    Code,
    /// The text of a link.
    Link,
    /// The text of a quote.
    Quote,
}

/// What a line starts inside of.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LineState {
    /// The fenced code block the line is in.
    fence: Option<Fence>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Fence {
    marker: u8,
    length: usize,
}

/// The styled parts of `line` (a line without its line ending), as byte
/// ranges in order and apart; the rest is plain text. `state` is what the
/// line starts inside of, and becomes what the next line starts inside of.
pub fn style_line(line: &str, state: &mut LineState) -> Vec<(Range<usize>, Markup)> {
    let mut spans = Spans::default();
    let bytes = line.as_bytes();
    if let Some(fence) = state.fence {
        if closes(bytes, fence) {
            state.fence = None;
            spans.push(0..bytes.len(), Markup::Syntax);
        } else {
            spans.push(0..bytes.len(), Markup::Code);
        }
        return spans.0;
    }
    if let Some(fence) = opening_fence(bytes) {
        state.fence = Some(fence);
        spans.push(0..bytes.len(), Markup::Syntax);
        return spans.0;
    }
    if is_rule(bytes) {
        spans.push(0..bytes.len(), Markup::Syntax);
        return spans.0;
    }
    if let Some(content) = heading(bytes) {
        spans.push(0..content, Markup::Syntax);
        spans.push(content..bytes.len(), Markup::Heading);
        return spans.0;
    }
    let mut start = 0;
    let mut quote = false;
    while let Some(marker) = quote_marker(bytes, start) {
        spans.push(marker.clone(), Markup::Syntax);
        start = marker.end;
        quote = true;
    }
    if let Some(marker) = list_marker(bytes, start) {
        spans.push(marker.clone(), Markup::Syntax);
        start = marker.end;
        if let Some(task) = task_box(bytes, start) {
            spans.push(task.clone(), Markup::Syntax);
            start = task.end;
        }
    }
    let content_start = start;
    inline(bytes, start, &mut spans);
    if quote {
        spans.fill(content_start..bytes.len(), Markup::Quote);
    }
    spans.0
}

/// Styled ranges, in order and apart.
#[derive(Debug, Default)]
struct Spans(Vec<(Range<usize>, Markup)>);

impl Spans {
    fn push(&mut self, range: Range<usize>, markup: Markup) {
        if !range.is_empty() {
            self.0.push((range, markup));
        }
    }

    /// Gives the parts of `range` left plain the style `markup`.
    fn fill(&mut self, range: Range<usize>, markup: Markup) {
        let mut filled = Vec::with_capacity(self.0.len() * 2 + 1);
        let mut at = range.start;
        for (span, style) in self.0.drain(..) {
            if span.start > at && span.start <= range.end {
                filled.push((at..span.start, markup));
            }
            at = at.max(span.end);
            filled.push((span, style));
        }
        if at < range.end {
            filled.push((at..range.end, markup));
        }
        self.0 = filled;
    }
}

/// The number of spaces `bytes` starts with.
fn indent(bytes: &[u8]) -> usize {
    bytes.iter().take_while(|byte| **byte == b' ').count()
}

/// The number of `byte` in a row from `at`.
fn run(bytes: &[u8], at: usize, byte: u8) -> usize {
    bytes[at.min(bytes.len())..]
        .iter()
        .take_while(|b| **b == byte)
        .count()
}

fn is_blank(bytes: &[u8]) -> bool {
    bytes.iter().all(u8::is_ascii_whitespace)
}

fn opening_fence(bytes: &[u8]) -> Option<Fence> {
    let at = indent(bytes);
    let marker = *bytes.get(at)?;
    if at > 3 || !matches!(marker, b'`' | b'~') {
        return None;
    }
    let length = run(bytes, at, marker);
    // The language named after a backtick fence has no backtick.
    let info = &bytes[at + length..];
    (length >= 3 && !(marker == b'`' && info.contains(&b'`'))).then_some(Fence { marker, length })
}

fn closes(bytes: &[u8], fence: Fence) -> bool {
    let at = indent(bytes);
    at <= 3
        && run(bytes, at, fence.marker) >= fence.length
        && is_blank(&bytes[at + run(bytes, at, fence.marker)..])
}

/// A thematic break: three or more `-`, `*` or `_`, maybe with spaces.
fn is_rule(bytes: &[u8]) -> bool {
    if indent(bytes) > 3 {
        return false;
    }
    let marks: Vec<u8> = bytes
        .iter()
        .copied()
        .filter(|byte| !byte.is_ascii_whitespace())
        .collect();
    marks.len() >= 3
        && matches!(marks[0], b'-' | b'*' | b'_')
        && marks.iter().all(|mark| *mark == marks[0])
}

/// Where the text of a heading starts, after its `#` marks and spaces.
fn heading(bytes: &[u8]) -> Option<usize> {
    let at = indent(bytes);
    let level = run(bytes, at, b'#');
    if at > 3 || !(1..=6).contains(&level) {
        return None;
    }
    let after = at + level;
    match bytes.get(after) {
        None => Some(after),
        Some(b' ' | b'\t') => Some(after + indent(&bytes[after..]).max(1)),
        Some(_) => None,
    }
}

/// The `>` of a quote at `start`, with the space after it.
fn quote_marker(bytes: &[u8], start: usize) -> Option<Range<usize>> {
    let at = start + indent(&bytes[start..]);
    if at - start > 3 || bytes.get(at) != Some(&b'>') {
        return None;
    }
    let end = if bytes.get(at + 1) == Some(&b' ') {
        at + 2
    } else {
        at + 1
    };
    Some(at..end)
}

/// The bullet or number of a list item at `start`, with the space after it.
fn list_marker(bytes: &[u8], start: usize) -> Option<Range<usize>> {
    let at = start + indent(&bytes[start..]);
    let marker_end = match bytes.get(at)? {
        b'-' | b'*' | b'+' => at + 1,
        byte if byte.is_ascii_digit() => {
            let digits = bytes[at..]
                .iter()
                .take_while(|byte| byte.is_ascii_digit())
                .count();
            if digits > 9 || !matches!(bytes.get(at + digits), Some(b'.' | b')')) {
                return None;
            }
            at + digits + 1
        }
        _ => return None,
    };
    match bytes.get(marker_end) {
        None => Some(at..marker_end),
        Some(b' ' | b'\t') => Some(at..marker_end + 1),
        Some(_) => None,
    }
}

/// The box of a task list item at `start`: `[ ]` or `[x]`, with the space
/// after it.
fn task_box(bytes: &[u8], start: usize) -> Option<Range<usize>> {
    let rest = &bytes[start..];
    let boxed = rest.len() >= 3
        && rest[0] == b'['
        && matches!(rest[1], b' ' | b'x' | b'X')
        && rest[2] == b']';
    if !boxed {
        return None;
    }
    match rest.get(3) {
        None => Some(start..start + 3),
        Some(b' ') => Some(start..start + 4),
        Some(_) => None,
    }
}

/// Styles the inline syntax of `bytes` from `start`: escapes, code spans,
/// emphasis and links.
fn inline(bytes: &[u8], start: usize, spans: &mut Spans) {
    let mut at = start;
    while at < bytes.len() {
        match bytes[at] {
            b'\\' if bytes.get(at + 1).is_some_and(u8::is_ascii_punctuation) => {
                spans.push(at..at + 1, Markup::Syntax);
                at += 2;
            }
            b'`' => {
                let length = run(bytes, at, b'`');
                match closing_run(bytes, at + length, b'`', length) {
                    Some(close) => {
                        spans.push(at..at + length, Markup::Syntax);
                        spans.push(at + length..close, Markup::Code);
                        spans.push(close..close + length, Markup::Syntax);
                        at = close + length;
                    }
                    None => at += length,
                }
            }
            marker @ (b'*' | b'_') => {
                let length = run(bytes, at, marker);
                match emphasis(bytes, at, marker, length) {
                    Some(close) => {
                        let style = match length {
                            1 => Markup::Emphasis,
                            2 => Markup::Strong,
                            _ => Markup::StrongEmphasis,
                        };
                        spans.push(at..at + length, Markup::Syntax);
                        spans.push(at + length..close, style);
                        spans.push(close..close + length, Markup::Syntax);
                        at = close + length;
                    }
                    None => at += length,
                }
            }
            b'!' if bytes.get(at + 1) == Some(&b'[') => match link(bytes, at + 1) {
                Some(link) => {
                    spans.push(at..at + 1, Markup::Syntax);
                    at = link.push(spans);
                }
                None => at += 2,
            },
            b'[' => match link(bytes, at) {
                Some(link) => at = link.push(spans),
                None => at += 1,
            },
            _ => at += 1,
        }
    }
}

/// Where a run of exactly `length` `byte` starts after `from`.
fn closing_run(bytes: &[u8], from: usize, byte: u8, length: usize) -> Option<usize> {
    let mut at = from;
    while at < bytes.len() {
        if bytes[at] == byte {
            let found = run(bytes, at, byte);
            if found == length {
                return Some(at);
            }
            at += found;
        } else {
            at += 1;
        }
    }
    None
}

/// Where the closing delimiter of the emphasis opened by `length` `marker`
/// at `at` starts, when it is one. Words joined by `_` are not emphasis.
fn emphasis(bytes: &[u8], at: usize, marker: u8, length: usize) -> Option<usize> {
    if length > 3 {
        return None;
    }
    let opens = bytes
        .get(at + length)
        .is_some_and(|byte| !byte.is_ascii_whitespace())
        && !(marker == b'_' && at > 0 && bytes[at - 1].is_ascii_alphanumeric());
    if !opens {
        return None;
    }
    let mut from = at + length + 1;
    loop {
        let close = closing_run(bytes, from, marker, length)?;
        let after_word = marker == b'_'
            && bytes
                .get(close + length)
                .is_some_and(u8::is_ascii_alphanumeric);
        if !bytes[close - 1].is_ascii_whitespace() && !after_word {
            return Some(close);
        }
        from = close + length;
    }
}

/// A link: `[text](target)`.
struct Link {
    open: usize,
    close: usize,
    end: usize,
}

impl Link {
    /// Styles the link, and gives where it ends.
    fn push(self, spans: &mut Spans) -> usize {
        spans.push(self.open..self.open + 1, Markup::Syntax);
        spans.push(self.open + 1..self.close, Markup::Link);
        spans.push(self.close..self.end, Markup::Syntax);
        self.end
    }
}

/// The link whose `[` is at `open`.
fn link(bytes: &[u8], open: usize) -> Option<Link> {
    let close = open + 1 + bytes[open + 1..].iter().position(|byte| *byte == b']')?;
    if bytes.get(close + 1) != Some(&b'(') {
        return None;
    }
    let end = close + 2 + bytes[close + 2..].iter().position(|byte| *byte == b')')? + 1;
    Some(Link { open, close, end })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The styled parts of `line`, as text.
    fn styled(line: &str, state: &mut LineState) -> Vec<(&'static str, String)> {
        style_line(line, state)
            .into_iter()
            .map(|(range, markup)| {
                let name = match markup {
                    Markup::Syntax => "syntax",
                    Markup::Heading => "heading",
                    Markup::Strong => "strong",
                    Markup::Emphasis => "emphasis",
                    Markup::StrongEmphasis => "strong emphasis",
                    Markup::Code => "code",
                    Markup::Link => "link",
                    Markup::Quote => "quote",
                };
                (name, line[range].to_owned())
            })
            .collect()
    }

    fn one(line: &str) -> Vec<(&'static str, String)> {
        styled(line, &mut LineState::default())
    }

    fn parts(expected: &[(&'static str, &str)]) -> Vec<(&'static str, String)> {
        expected
            .iter()
            .map(|(name, text)| (*name, (*text).to_owned()))
            .collect()
    }

    #[test]
    fn plain_text_is_not_styled() {
        assert!(one("Born in Lyon, 3 children.").is_empty());
        assert!(one("").is_empty());
        assert!(one("2 * 3 = 6 and a_b_c").is_empty());
    }

    #[test]
    fn headings() {
        assert_eq!(
            one("## Sources"),
            parts(&[("syntax", "## "), ("heading", "Sources")])
        );
        assert_eq!(one("#"), parts(&[("syntax", "#")]));
        // Not a heading: no space, or too many marks.
        assert!(one("#hashtag").is_empty());
        assert!(one("####### seven").is_empty());
    }

    #[test]
    fn emphasis_strong_and_code() {
        assert_eq!(
            one("a **b** *c* ***d*** `e`"),
            parts(&[
                ("syntax", "**"),
                ("strong", "b"),
                ("syntax", "**"),
                ("syntax", "*"),
                ("emphasis", "c"),
                ("syntax", "*"),
                ("syntax", "***"),
                ("strong emphasis", "d"),
                ("syntax", "***"),
                ("syntax", "`"),
                ("code", "e"),
                ("syntax", "`"),
            ])
        );
        assert_eq!(
            one("__bold__ _it_"),
            parts(&[
                ("syntax", "__"),
                ("strong", "bold"),
                ("syntax", "__"),
                ("syntax", "_"),
                ("emphasis", "it"),
                ("syntax", "_"),
            ])
        );
        // Unclosed, or around blanks: left as typed.
        assert!(one("**open and * spaced *").is_empty());
        assert!(one("`unclosed").is_empty());
        // The emphasis inside code is code.
        assert_eq!(
            one("``a *b* c``"),
            parts(&[("syntax", "``"), ("code", "a *b* c"), ("syntax", "``")])
        );
    }

    #[test]
    fn escapes_and_words_joined_by_underscores() {
        assert_eq!(
            one(r"\*not\*"),
            parts(&[("syntax", "\\"), ("syntax", "\\")])
        );
        assert!(one("snake_case_name").is_empty());
    }

    #[test]
    fn lists_tasks_and_quotes() {
        assert_eq!(
            one("- [x] **done**"),
            parts(&[
                ("syntax", "- "),
                ("syntax", "[x] "),
                ("syntax", "**"),
                ("strong", "done"),
                ("syntax", "**"),
            ])
        );
        assert_eq!(one("  12. item"), parts(&[("syntax", "12. ")]));
        assert!(one("-not a list").is_empty());
        assert_eq!(
            one("> said *so*"),
            parts(&[
                ("syntax", "> "),
                ("quote", "said "),
                ("syntax", "*"),
                ("emphasis", "so"),
                ("syntax", "*"),
            ])
        );
        assert_eq!(
            one("> > deep"),
            parts(&[("syntax", "> "), ("syntax", "> "), ("quote", "deep")])
        );
    }

    #[test]
    fn links_and_images() {
        assert_eq!(
            one("see [the register](https://example.org) ![scan](a.png)"),
            parts(&[
                ("syntax", "["),
                ("link", "the register"),
                ("syntax", "](https://example.org)"),
                ("syntax", "!"),
                ("syntax", "["),
                ("link", "scan"),
                ("syntax", "](a.png)"),
            ])
        );
        assert!(one("[not a link] (here)").is_empty());
    }

    #[test]
    fn rules() {
        assert_eq!(one("---"), parts(&[("syntax", "---")]));
        assert_eq!(one("* * *"), parts(&[("syntax", "* * *")]));
        assert_eq!(one("- item"), parts(&[("syntax", "- ")]));
    }

    #[test]
    fn code_blocks_carry_over_lines() {
        let mut state = LineState::default();
        assert_eq!(
            styled("```rust", &mut state),
            parts(&[("syntax", "```rust")])
        );
        assert_eq!(
            styled("# not a heading", &mut state),
            parts(&[("code", "# not a heading")])
        );
        assert!(styled("", &mut state).is_empty());
        // A shorter fence or another marker does not close it.
        assert_eq!(styled("~~~", &mut state), parts(&[("code", "~~~")]));
        assert_eq!(styled("````", &mut state), parts(&[("syntax", "````")]));
        assert_eq!(state, LineState::default());
        assert_eq!(
            styled("**after**", &mut state),
            parts(&[("syntax", "**"), ("strong", "after"), ("syntax", "**")])
        );
    }

    #[test]
    fn styles_never_split_characters() {
        let mut state = LineState::default();
        for line in ["**été**", "> à *é* `ü`", "- [ç](ñ)", "# ß"] {
            for (range, _) in style_line(line, &mut state) {
                assert!(line.is_char_boundary(range.start) && line.is_char_boundary(range.end));
            }
        }
    }
}
