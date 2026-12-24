//! Commands and the undo/redo history.

use std::collections::VecDeque;

use crate::operation::{Operation, invert_all};

/// What a command did, used to summarise it in undo and redo notifications.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CommandKind {
    RenameTree,
    AddParent,
    /// A parent of one person removed: their full siblings keep them.
    RemoveParent,
    /// A parent of one person replaced by another existing person.
    ReplaceParent,
    AddChild,
    AddOutsidePerson,
    /// A new person as the partner of a marriage.
    AddSpouse,
    DeletePersons,
    EditPerson,
    AddEvent,
    EditEvent,
    DeleteEvent,
    EditPlace,
    EditEventType,
    MergePersons,
    /// Copies of an event merged into one of them.
    MergeEvents,
    MarkDistinct,
    DismissImportWarning,
    AddNote,
    EditNote,
    DeleteNote,
    /// A tag deleted, and taken off the notes that had it.
    DeleteTag,
    /// Another person became the root person. Never recorded in the
    /// history: see [`Document::change_root`](crate::Document::change_root).
    ChangeRoot,
}

/// One user action: a group of operations that is done and undone as a whole.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Command {
    pub kind: CommandKind,
    pub operations: Vec<Operation>,
}

impl Command {
    pub fn new(kind: CommandKind, operations: Vec<Operation>) -> Self {
        Self { kind, operations }
    }

    /// The command that cancels this one.
    pub fn inverse(&self) -> Command {
        Command {
            kind: self.kind,
            operations: invert_all(&self.operations),
        }
    }
}

/// Bounded undo/redo history, kept in memory only.
#[derive(Debug, Clone)]
pub struct History {
    undo: VecDeque<Command>,
    redo: Vec<Command>,
    capacity: usize,
}

impl History {
    pub const DEFAULT_CAPACITY: usize = 20;

    pub fn new(capacity: usize) -> Self {
        Self {
            undo: VecDeque::with_capacity(capacity.min(64)),
            redo: Vec::new(),
            capacity,
        }
    }

    pub fn capacity(&self) -> usize {
        self.capacity
    }

    /// Changes the number of actions kept, dropping the oldest ones.
    pub fn set_capacity(&mut self, capacity: usize) {
        self.capacity = capacity;
        while self.undo.len() > capacity {
            self.undo.pop_front();
        }
        // The next redo is at the end: drop from the bottom of the stack.
        let excess = self.redo.len().saturating_sub(capacity);
        self.redo.drain(..excess);
    }

    /// Records a command that was just done. Clears the redo stack.
    pub fn record(&mut self, command: Command) {
        self.redo.clear();
        if self.capacity == 0 {
            return;
        }
        if self.undo.len() == self.capacity {
            self.undo.pop_front();
        }
        self.undo.push_back(command);
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// The command the next undo would cancel.
    pub fn next_undo(&self) -> Option<&Command> {
        self.undo.back()
    }

    /// The command the next redo would do again.
    pub fn next_redo(&self) -> Option<&Command> {
        self.redo.last()
    }

    /// Moves the last done command to the redo stack, once it was undone.
    pub fn mark_undone(&mut self) -> Option<Command> {
        let command = self.undo.pop_back()?;
        self.redo.push(command.clone());
        Some(command)
    }

    /// Moves the last undone command back to the undo stack, once it was redone.
    pub fn mark_redone(&mut self) -> Option<Command> {
        let command = self.redo.pop()?;
        self.undo.push_back(command.clone());
        Some(command)
    }

    pub fn clear(&mut self) {
        self.undo.clear();
        self.redo.clear();
    }
}

impl Default for History {
    fn default() -> Self {
        Self::new(Self::DEFAULT_CAPACITY)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn command(name: &str) -> Command {
        Command::new(
            CommandKind::RenameTree,
            vec![Operation::RenameTree {
                old: String::new(),
                new: name.to_owned(),
            }],
        )
    }

    #[test]
    fn undo_then_redo_moves_commands_between_stacks() {
        let mut history = History::new(5);
        history.record(command("a"));
        history.record(command("b"));
        assert_eq!(history.next_undo(), Some(&command("b")));
        assert_eq!(history.mark_undone(), Some(command("b")));
        assert_eq!(history.next_redo(), Some(&command("b")));
        assert_eq!(history.mark_redone(), Some(command("b")));
        assert!(!history.can_redo());
        assert!(history.can_undo());
    }

    #[test]
    fn a_new_command_clears_the_redo_stack() {
        let mut history = History::new(5);
        history.record(command("a"));
        history.mark_undone();
        history.record(command("b"));
        assert!(!history.can_redo());
        assert_eq!(history.mark_undone(), Some(command("b")));
        assert_eq!(history.mark_undone(), None);
    }

    #[test]
    fn capacity_drops_the_oldest_commands() {
        let mut history = History::new(2);
        for name in ["a", "b", "c"] {
            history.record(command(name));
        }
        assert_eq!(history.mark_undone(), Some(command("c")));
        assert_eq!(history.mark_undone(), Some(command("b")));
        assert_eq!(history.mark_undone(), None);

        let mut history = History::new(3);
        for name in ["a", "b", "c"] {
            history.record(command(name));
        }
        history.set_capacity(1);
        assert_eq!(history.mark_undone(), Some(command("c")));
        assert!(!history.can_undo());
    }

    #[test]
    fn shrinking_keeps_the_next_redo() {
        let mut history = History::new(5);
        for name in ["a", "b", "c"] {
            history.record(command(name));
        }
        for _ in 0..3 {
            history.mark_undone();
        }
        history.set_capacity(1);
        assert_eq!(history.next_redo(), Some(&command("a")));
        assert_eq!(history.mark_redone(), Some(command("a")));
        assert!(!history.can_redo());
    }

    #[test]
    fn zero_capacity_keeps_nothing() {
        let mut history = History::new(0);
        history.record(command("a"));
        assert!(!history.can_undo());
    }

    #[test]
    fn inverse_command_keeps_its_kind() {
        let inverse = command("a").inverse();
        assert_eq!(inverse.kind, CommandKind::RenameTree);
        assert_eq!(inverse.operations, [command("a").operations[0].inverse()]);
    }
}
