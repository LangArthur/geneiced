//! An open tree with its undo history: the single entry point for edits.

use crate::edit::{Change, ChangeEffect, EditError, plan_edit};
use crate::history::{Command, CommandKind, History};
use crate::id::{EventId, EventTypeId, Ids, ImportWarningId, PersonId, PlaceId};
use crate::import_warning::{plan_dismiss, stale_import_warnings};
use crate::operation::Operation;
use crate::root::{RootChange, plan_change_root};
use crate::tree::{FamilyTree, ModelError};

/// Operations that were applied to the tree and must now be persisted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Applied {
    pub kind: CommandKind,
    pub operations: Vec<Operation>,
}

/// An open tree. Every edit goes through [`Document::execute`], so that it
/// can be undone and persisted.
#[derive(Debug, Clone)]
pub struct Document {
    tree: FamilyTree,
    history: History,
    /// Incremented by every change of the tree.
    revision: u64,
}

impl Document {
    pub fn new(tree: FamilyTree, history_capacity: usize) -> Self {
        Self {
            tree,
            history: History::new(history_capacity),
            revision: 0,
        }
    }

    pub fn tree(&self) -> &FamilyTree {
        &self.tree
    }

    pub fn history(&self) -> &History {
        &self.history
    }

    /// Changes whenever the tree changes (edits, undo and redo), so that
    /// views built from the tree can tell when they are out of date.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn set_history_capacity(&mut self, capacity: usize) {
        self.history.set_capacity(capacity);
    }

    pub fn new_person_id(&mut self) -> PersonId {
        self.tree.new_person_id()
    }

    pub fn new_event_id(&mut self) -> EventId {
        self.tree.new_event_id()
    }

    pub fn new_place_id(&mut self) -> PlaceId {
        self.tree.new_place_id()
    }

    pub fn new_event_type_id(&mut self) -> EventTypeId {
        self.tree.new_event_type_id()
    }

    /// Runs `plan` with read access to the tree and an allocator of new
    /// identifiers. See [`FamilyTree::with_ids`].
    pub fn with_ids<R>(&mut self, plan: impl FnOnce(&FamilyTree, &mut Ids<'_>) -> R) -> R {
        self.tree.with_ids(plan)
    }

    /// Applies a change to a person of the tree, as one undoable command.
    /// Returns `None` when the change does not modify anything.
    pub fn edit(
        &mut self,
        person: PersonId,
        change: Change,
    ) -> Result<Option<(Applied, ChangeEffect)>, EditError> {
        let planned = self.with_ids(|tree, ids| plan_edit(tree, ids, person, change))?;
        let Some((command, effect)) = planned else {
            return Ok(None);
        };
        Ok(Some((self.execute(command)?, effect)))
    }

    /// Makes `person` the root person (see [`plan_change_root`]). Returns
    /// the operations to save and the persons who left the family tree.
    ///
    /// The change cannot be undone, and it clears the history: the commands
    /// in it were planned around the former root person (an undone addition
    /// could remove the new one).
    pub fn change_root(&mut self, person: PersonId) -> Result<(Applied, Vec<PersonId>), EditError> {
        let RootChange { command, leaving } = plan_change_root(&self.tree, person)?;
        self.tree.apply_all(&command.operations)?;
        self.history.clear();
        self.revision += 1;
        let applied = Applied {
            kind: command.kind,
            operations: command.operations,
        };
        Ok((applied, leaving))
    }

    /// Dismisses an import warning, as one undoable command. Returns `None`
    /// when the tree has no such warning.
    pub fn dismiss_import_warning(
        &mut self,
        id: ImportWarningId,
    ) -> Result<Option<Applied>, ModelError> {
        match plan_dismiss(&self.tree, id) {
            Some(command) => self.execute(command).map(Some),
            None => Ok(None),
        }
    }

    /// Applies a command and records it in the history. The import warnings
    /// the command makes stale (about a record it removes, or a value it
    /// changes) are removed first, in the same command.
    pub fn execute(&mut self, mut command: Command) -> Result<Applied, ModelError> {
        let mut operations = stale_import_warnings(&self.tree, &command.operations);
        if !operations.is_empty() {
            operations.append(&mut command.operations);
            command.operations = operations;
        }
        self.tree.apply_all(&command.operations)?;
        let applied = Applied {
            kind: command.kind,
            operations: command.operations.clone(),
        };
        self.history.record(command);
        self.revision += 1;
        Ok(applied)
    }

    /// Cancels the last command, if any.
    pub fn undo(&mut self) -> Result<Option<Applied>, ModelError> {
        let Some(inverse) = self.history.next_undo().map(Command::inverse) else {
            return Ok(None);
        };
        self.tree.apply_all(&inverse.operations)?;
        self.history.mark_undone();
        self.revision += 1;
        Ok(Some(Applied {
            kind: inverse.kind,
            operations: inverse.operations,
        }))
    }

    /// Does the last undone command again, if any.
    pub fn redo(&mut self) -> Result<Option<Applied>, ModelError> {
        let Some(command) = self.history.next_redo().cloned() else {
            return Ok(None);
        };
        self.tree.apply_all(&command.operations)?;
        self.history.mark_redone();
        self.revision += 1;
        Ok(Some(Applied {
            kind: command.kind,
            operations: command.operations,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::person::Person;

    fn rename(old: &str, new: &str) -> Command {
        Command::new(
            CommandKind::RenameTree,
            vec![Operation::RenameTree {
                old: old.to_owned(),
                new: new.to_owned(),
            }],
        )
    }

    fn document() -> Document {
        Document::new(
            FamilyTree::new("Original", Person::new(PersonId::from_raw(1))),
            History::DEFAULT_CAPACITY,
        )
    }

    #[test]
    fn execute_undo_redo() {
        let mut document = document();
        let applied = document.execute(rename("Original", "Renamed")).unwrap();
        assert_eq!(applied.operations, rename("Original", "Renamed").operations);
        assert_eq!(document.tree().name(), "Renamed");

        let undone = document.undo().unwrap().unwrap();
        assert_eq!(undone.kind, CommandKind::RenameTree);
        assert_eq!(undone.operations, rename("Renamed", "Original").operations);
        assert_eq!(document.tree().name(), "Original");

        document.redo().unwrap().unwrap();
        assert_eq!(document.tree().name(), "Renamed");
        assert_eq!(document.redo().unwrap(), None);
    }

    #[test]
    fn every_change_moves_the_revision() {
        let mut document = document();
        assert_eq!(document.revision(), 0);
        document.execute(rename("Original", "Renamed")).unwrap();
        assert_eq!(document.revision(), 1);
        document.undo().unwrap().unwrap();
        document.redo().unwrap().unwrap();
        assert_eq!(document.revision(), 3);
        // Nothing changes: neither failures nor an empty redo.
        assert!(document.execute(rename("Wrong", "Other")).is_err());
        assert_eq!(document.redo().unwrap(), None);
        assert_eq!(document.revision(), 3);
    }

    #[test]
    fn failed_commands_change_nothing() {
        let mut document = document();
        let result = document.execute(rename("Wrong", "Renamed"));
        assert_eq!(result, Err(ModelError::Stale("tree name")));
        assert_eq!(document.tree().name(), "Original");
        assert!(!document.history().can_undo());
    }

    #[test]
    fn undo_with_empty_history_does_nothing() {
        let mut document = document();
        assert_eq!(document.undo().unwrap(), None);
    }

    #[test]
    fn a_new_root_person_cannot_be_undone() {
        let mut document = document();
        let root = document.tree().root();
        let father = document.new_person_id();
        let mut operations = vec![Operation::InsertPerson(Person::new(father))];
        operations.extend(document.with_ids(|tree, ids| {
            crate::families::parent_link_operations(
                tree,
                ids,
                &[(root, crate::ParentSlot::First, father)],
            )
        }));
        document
            .execute(Command::new(CommandKind::AddParent, operations))
            .unwrap();
        document.execute(rename("Original", "Renamed")).unwrap();
        document.undo().unwrap().unwrap();
        assert!(document.history().can_redo());
        let revision = document.revision();

        // Undoing the addition would now remove the root person: the
        // history is cleared.
        let (applied, leaving) = document.change_root(father).unwrap();
        assert_eq!(applied.kind, CommandKind::ChangeRoot);
        assert_eq!(
            applied.operations,
            [Operation::SetRoot {
                old: root,
                new: father,
            }]
        );
        assert!(leaving.is_empty());
        assert_eq!(document.tree().root(), father);
        assert_eq!(document.revision(), revision + 1);
        assert!(!document.history().can_undo());
        assert!(!document.history().can_redo());
        assert_eq!(document.undo().unwrap(), None);

        // A refused change changes nothing.
        assert_eq!(document.change_root(father), Err(EditError::AlreadyRoot));
        assert_eq!(document.revision(), revision + 1);
    }
}
