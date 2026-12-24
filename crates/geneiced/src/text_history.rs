//! Undo and redo of the typing in a field, before it is saved.
//!
//! The text typed in a field is a draft until the field is saved, which
//! makes it one undoable action of the tree. Until then, Ctrl+Z and Ctrl+Y
//! go through its steps. A step is the typing done without a pause: it ends
//! when the user stops typing for [`PAUSE`], deletes after typing (or types
//! after deleting), edits elsewhere in the text or starts a new line. A
//! paste, a cut or a selection replaced is a step of its own.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use unicode_segmentation::UnicodeSegmentation;

/// A pause in the typing at least this long starts a new step.
pub const PAUSE: Duration = Duration::from_secs(1);

/// The steps kept in a field: the oldest are forgotten past this number.
pub const MAX_STEPS: usize = 100;

/// What an edit did, which decides whether it continues the step before it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditKind {
    /// Characters typed.
    Typing,
    /// A new line: it starts a step, continued by the text typed after it.
    NewLine,
    /// Characters deleted (Backspace, Delete).
    Deleting,
    /// A paste, a cut, a selection replaced, or a change made at once (the
    /// qualifier of a date): a step of its own.
    Replacing,
}

/// An edit of a text. `start` is where the cursor was before it, `end`
/// where it is after it; an edit continues the step being typed when it
/// starts where the step ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Edit<L> {
    pub kind: EditKind,
    pub start: L,
    pub end: L,
}

/// The step being typed, which the next edit may continue.
#[derive(Debug, Clone)]
struct OpenStep<L> {
    kind: EditKind,
    /// Where the cursor was after its last edit.
    end: L,
    /// When its last edit was made.
    at: Instant,
}

impl<L: PartialEq> OpenStep<L> {
    fn continued_by(&self, edit: &Edit<L>, now: Instant) -> bool {
        if now.saturating_duration_since(self.at) >= PAUSE {
            return false;
        }
        match (self.kind, edit.kind) {
            (EditKind::Typing, EditKind::Typing) => edit.start == self.end,
            // Backspace moves the cursor back, Delete leaves it in place.
            (EditKind::Deleting, EditKind::Deleting) => {
                edit.start == self.end || edit.end == self.end
            }
            _ => false,
        }
    }
}

/// The steps typed in a field: the states `S` of the field before each
/// step, to go back to, and those undone, to go forward to. `L` is a place
/// of the cursor in the field.
#[derive(Debug, Clone)]
pub struct TextHistory<S, L> {
    undo: VecDeque<S>,
    redo: Vec<S>,
    open: Option<OpenStep<L>>,
}

impl<S, L> Default for TextHistory<S, L> {
    fn default() -> Self {
        Self {
            undo: VecDeque::new(),
            redo: Vec::new(),
            open: None,
        }
    }
}

impl<S, L: PartialEq> TextHistory<S, L> {
    /// Records an edit made at `now`. `before` gives the state of the field
    /// before it, kept when the edit starts a new step. The steps undone
    /// can no longer be redone.
    pub fn record(&mut self, before: impl FnOnce() -> S, edit: Edit<L>, now: Instant) {
        self.redo.clear();
        if let Some(open) = &mut self.open
            && open.continued_by(&edit, now)
        {
            open.end = edit.end;
            open.at = now;
            return;
        }
        if self.undo.len() == MAX_STEPS {
            self.undo.pop_front();
        }
        self.undo.push_back(before());
        self.open = match edit.kind {
            EditKind::Typing | EditKind::NewLine => Some(OpenStep {
                kind: EditKind::Typing,
                end: edit.end,
                at: now,
            }),
            EditKind::Deleting => Some(OpenStep {
                kind: EditKind::Deleting,
                end: edit.end,
                at: now,
            }),
            EditKind::Replacing => None,
        };
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// Goes back one step: the state to restore, `current` being kept to
    /// redo it. `None` when no step is left.
    pub fn undo(&mut self, current: S) -> Option<S> {
        let previous = self.undo.pop_back()?;
        self.redo.push(current);
        self.open = None;
        Some(previous)
    }

    /// Goes forward one step undone: the state to restore, `current` being
    /// kept to undo it again. `None` when no step was undone.
    pub fn redo(&mut self, current: S) -> Option<S> {
        let next = self.redo.pop()?;
        self.undo.push_back(current);
        self.open = None;
        Some(next)
    }
}

/// The edit that turned the one-line text `before` into `after`, located in
/// graphemes like the cursor of iced's text input; `None` when nothing
/// changed.
///
/// A text tells where characters were inserted or deleted, but not always
/// which ones when they repeat ("Anna" typed into "Ana"). `caret`, where
/// the cursor is thought to be before the edit, settles it.
pub fn line_edit(before: &str, after: &str, caret: Option<usize>) -> Option<Edit<usize>> {
    let old: Vec<&str> = before.graphemes(true).collect();
    let new: Vec<&str> = after.graphemes(true).collect();
    if old == new {
        return None;
    }
    let prefix = common_prefix(&old, &new);
    let suffix = common_prefix(
        &old.iter().rev().copied().collect::<Vec<_>>(),
        &new.iter().rev().copied().collect::<Vec<_>>(),
    );
    let (shorter, longer) = (old.len().min(new.len()), old.len().max(new.len()));
    let count = longer - shorter;
    if prefix + suffix >= shorter {
        // Graphemes inserted or deleted at one place, anywhere between
        // `low` and `high` when they repeat.
        let low = shorter - suffix;
        let high = prefix;
        if new.len() > old.len() {
            let at = caret.map_or(high, |caret| caret.clamp(low, high));
            let kind = if count == 1 {
                EditKind::Typing
            } else {
                EditKind::Replacing
            };
            return Some(Edit {
                kind,
                start: at,
                end: at + count,
            });
        }
        // Backspace deletes before the cursor, Delete after it.
        let (start, end) = match caret {
            Some(caret) if caret >= low + count && caret - count <= high => (caret, caret - count),
            Some(caret) if (low..=high).contains(&caret) => (caret, caret),
            _ => (high + count, high),
        };
        let kind = if count == 1 {
            EditKind::Deleting
        } else {
            EditKind::Replacing
        };
        return Some(Edit { kind, start, end });
    }
    // Graphemes replaced: a selection typed over, pasted over or cut.
    let suffix = suffix.min(shorter - prefix);
    Some(Edit {
        kind: EditKind::Replacing,
        start: old.len() - suffix,
        end: new.len() - suffix,
    })
}

/// The number of graphemes of `text`, the length of iced's text input.
pub fn grapheme_count(text: &str) -> usize {
    text.graphemes(true).count()
}

/// The number of leading graphemes `a` and `b` have in common.
fn common_prefix(a: &[&str], b: &[&str]) -> usize {
    a.iter().zip(b).take_while(|(a, b)| a == b).count()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn typing(start: usize) -> Edit<usize> {
        Edit {
            kind: EditKind::Typing,
            start,
            end: start + 1,
        }
    }

    fn backspace(start: usize) -> Edit<usize> {
        Edit {
            kind: EditKind::Deleting,
            start,
            end: start - 1,
        }
    }

    /// Types `text` after `base` at the given times (milliseconds from
    /// `t0`), the states being the texts.
    fn type_text(
        history: &mut TextHistory<String, usize>,
        base: &str,
        text: &str,
        t0: Instant,
        times: &[u64],
    ) -> String {
        let mut current = base.to_owned();
        for (c, ms) in text.chars().zip(times) {
            let start = current.chars().count();
            let before = current.clone();
            history.record(|| before, typing(start), t0 + Duration::from_millis(*ms));
            current.push(c);
        }
        current
    }

    #[test]
    fn fast_typing_is_one_step() {
        let t0 = Instant::now();
        let mut history = TextHistory::default();
        let text = type_text(
            &mut history,
            "",
            "Jean Dupont",
            t0,
            &[0, 120, 240, 360, 480, 600, 720, 840, 960, 1080, 1200],
        );
        assert_eq!(text, "Jean Dupont");
        assert_eq!(history.undo(text.clone()), Some(String::new()));
        assert!(history.undo.is_empty());
        assert_eq!(history.redo(String::new()), Some(text));
        assert!(history.redo.is_empty());
    }

    #[test]
    fn a_pause_starts_a_step() {
        let t0 = Instant::now();
        let mut history = TextHistory::default();
        // Just under the pause, then just over it.
        let pause = u64::try_from(PAUSE.as_millis()).unwrap();
        let text = type_text(
            &mut history,
            "",
            "abcd",
            t0,
            &[0, pause - 1, 2 * pause - 1, 3 * pause - 1],
        );
        assert_eq!(text, "abcd");
        assert_eq!(history.undo(text), Some("abc".to_owned()));
        assert_eq!(history.undo("abc".to_owned()), Some("ab".to_owned()));
        assert_eq!(history.undo("ab".to_owned()), Some(String::new()));
        assert_eq!(history.undo(String::new()), None);
    }

    #[test]
    fn deleting_after_typing_starts_a_step() {
        let t0 = Instant::now();
        let mut history = TextHistory::default();
        let text = type_text(&mut history, "", "Dupp", t0, &[0, 100, 200, 300]);
        let ms = |ms| t0 + Duration::from_millis(ms);
        history.record(|| text.clone(), backspace(4), ms(400));
        history.record(|| "Dup".to_owned(), backspace(3), ms(500));
        let text = type_text(&mut history, "Du", "pont", t0, &[600, 700, 800, 900]);
        assert_eq!(text, "Dupont");
        assert_eq!(history.undo(text), Some("Du".to_owned()));
        assert_eq!(history.undo("Du".to_owned()), Some("Dupp".to_owned()));
        assert_eq!(history.undo("Dupp".to_owned()), Some(String::new()));
    }

    #[test]
    fn delete_key_runs_are_one_step() {
        let t0 = Instant::now();
        let mut history: TextHistory<String, usize> = TextHistory::default();
        // Delete leaves the cursor where it is.
        let delete = Edit {
            kind: EditKind::Deleting,
            start: 2,
            end: 2,
        };
        history.record(|| "abcd".to_owned(), delete, t0);
        history.record(|| "abd".to_owned(), delete, t0 + Duration::from_millis(100));
        assert_eq!(history.undo("ab".to_owned()), Some("abcd".to_owned()));
        assert!(history.undo.is_empty());
    }

    #[test]
    fn typing_elsewhere_starts_a_step() {
        let t0 = Instant::now();
        let mut history = TextHistory::default();
        history.record(|| "ac".to_owned(), typing(2), t0);
        // The cursor was moved to the start.
        history.record(
            || "acd".to_owned(),
            typing(0),
            t0 + Duration::from_millis(50),
        );
        assert_eq!(history.undo("bacd".to_owned()), Some("acd".to_owned()));
        assert_eq!(history.undo("acd".to_owned()), Some("ac".to_owned()));
    }

    #[test]
    fn replacing_and_new_lines_start_steps() {
        let t0 = Instant::now();
        let ms = |ms| t0 + Duration::from_millis(ms);
        let mut history = TextHistory::default();
        history.record(String::new, typing(0), ms(0));
        let paste = Edit {
            kind: EditKind::Replacing,
            start: 1,
            end: 6,
        };
        history.record(|| "a".to_owned(), paste, ms(10));
        // Typing after a paste starts a step too.
        history.record(|| "ahello".to_owned(), typing(6), ms(20));
        let new_line = Edit {
            kind: EditKind::NewLine,
            start: 7,
            end: 8,
        };
        history.record(|| "ahellob".to_owned(), new_line, ms(30));
        // The line typed after it continues its step.
        history.record(|| "ahellob\n".to_owned(), typing(8), ms(40));
        let mut current = "ahellob\nc".to_owned();
        let mut states = Vec::new();
        while let Some(previous) = history.undo(current.clone()) {
            states.push(previous.clone());
            current = previous;
        }
        assert_eq!(states, ["ahellob", "ahello", "a", ""]);
    }

    #[test]
    fn an_edit_after_an_undo_ends_the_redo_and_the_step() {
        let t0 = Instant::now();
        let mut history = TextHistory::default();
        history.record(String::new, typing(0), t0);
        history.record(|| "a".to_owned(), typing(1), t0 + Duration::from_millis(10));
        assert_eq!(history.undo("ab".to_owned()), Some(String::new()));
        assert!(!history.redo.is_empty());
        history.record(String::new, typing(0), t0 + Duration::from_millis(20));
        assert!(history.redo.is_empty());
        // Typing right after an undo is a new step, even without a pause.
        assert_eq!(history.undo("x".to_owned()), Some(String::new()));
        assert!(history.undo.is_empty());
    }

    #[test]
    fn a_redone_step_can_be_undone_again() {
        let t0 = Instant::now();
        let mut history = TextHistory::default();
        history.record(String::new, typing(0), t0);
        assert_eq!(history.undo("a".to_owned()), Some(String::new()));
        assert_eq!(history.redo(String::new()), Some("a".to_owned()));
        // Typing after a redo does not continue the redone step.
        history.record(|| "a".to_owned(), typing(1), t0 + Duration::from_millis(10));
        assert_eq!(history.undo("ab".to_owned()), Some("a".to_owned()));
        assert_eq!(history.undo("a".to_owned()), Some(String::new()));
    }

    #[test]
    fn the_oldest_steps_are_forgotten() {
        let t0 = Instant::now();
        let mut history: TextHistory<usize, usize> = TextHistory::default();
        let replace = Edit {
            kind: EditKind::Replacing,
            start: 0,
            end: 0,
        };
        for step in 0..MAX_STEPS + 5 {
            history.record(|| step, replace, t0);
        }
        let mut undone = 0;
        let mut current = MAX_STEPS + 5;
        while let Some(previous) = history.undo(current) {
            current = previous;
            undone += 1;
        }
        assert_eq!(undone, MAX_STEPS);
        assert_eq!(current, 5);
    }

    #[test]
    fn line_edits_are_located_in_graphemes() {
        assert_eq!(line_edit("Jea", "Jean", None), Some(typing(3)));
        assert_eq!(line_edit("Jen", "Jean", None), Some(typing(2)));
        assert_eq!(line_edit("Jean", "Jan", Some(2)), Some(backspace(2)));
        assert_eq!(line_edit("Jean", "Jean", Some(2)), None);
        // An accent written as a combining character is one grapheme.
        assert_eq!(
            line_edit("Rene", "Rene\u{301}", None),
            Some(Edit {
                kind: EditKind::Replacing,
                start: 4,
                end: 4,
            })
        );
        assert_eq!(line_edit("Ren", "Rene\u{301}", None), Some(typing(3)));
        // Delete leaves the cursor in place.
        assert_eq!(
            line_edit("Jean", "Jan", Some(1)),
            Some(Edit {
                kind: EditKind::Deleting,
                start: 1,
                end: 1,
            })
        );
    }

    #[test]
    fn repeated_letters_are_placed_at_the_cursor() {
        // "Ana" + "n": the insertion could be at 1 or 2.
        assert_eq!(line_edit("Ana", "Anna", None), Some(typing(2)));
        assert_eq!(line_edit("Ana", "Anna", Some(1)), Some(typing(1)));
        assert_eq!(line_edit("Ana", "Anna", Some(2)), Some(typing(2)));
        // A cursor out of the possible places is ignored.
        assert_eq!(line_edit("Ana", "Anna", Some(0)), Some(typing(1)));
        // "Anna" - "n" with Backspace after the first or the second "n".
        assert_eq!(line_edit("Anna", "Ana", Some(2)), Some(backspace(2)));
        assert_eq!(line_edit("Anna", "Ana", Some(3)), Some(backspace(3)));
        assert_eq!(line_edit("Anna", "Ana", None), Some(backspace(3)));
        // "1888" typed at the end.
        assert_eq!(line_edit("188", "1888", Some(3)), Some(typing(3)));
    }

    #[test]
    fn pastes_cuts_and_replaced_selections_are_replacing() {
        let replacing = |start, end| {
            Some(Edit {
                kind: EditKind::Replacing,
                start,
                end,
            })
        };
        // Pasted at the end, pasted in the middle.
        assert_eq!(line_edit("Jean", "Jean Paul", None), replacing(4, 9));
        assert_eq!(
            line_edit("JeanDupont", "Jean Paul Dupont", None),
            replacing(4, 10)
        );
        // A word cut.
        assert_eq!(line_edit("Jean Paul", "Jean", None), replacing(9, 4));
        // A selection typed over.
        assert_eq!(line_edit("Jean", "Jxn", None), replacing(3, 2));
        assert_eq!(line_edit("abc", "x", None), replacing(3, 1));
        assert_eq!(line_edit("abc", "", None), replacing(3, 0));
    }
}
