## Application

app-title = Geneiced
window-title-tree = { $tree } — Geneiced
loading-tree = Opening the tree…
loading-library = Opening the library…
unknown = Unknown

## Menu bar

menu-file = File
menu-file-new-tree = New tree…
menu-file-open-tree = Open tree…
menu-toggle-navigation = Show or hide the navigation

## Navigation bar

nav-family-tree = Family tree
nav-timeline = Timeline
nav-statistics = Statistics
nav-relationship = Relationship calculator
nav-export = Export
nav-settings = Settings

## Start-up

welcome-title = Welcome to Geneiced
welcome-subtitle = Start by creating your first family tree.
welcome-create-tree = Create a new tree
welcome-open-tree = Open an existing tree
library-error-title = The library cannot be opened
library-error-help = Geneiced stores your trees in { $path }. Check that this folder is accessible, then restart the application.

## Dialogs

dialog-cancel = Cancel
dialog-create = Create
dialog-open = Open
dialog-close = Close
new-tree-title = New tree
new-tree-name = Tree name
new-tree-name-placeholder = For example: My family
new-tree-name-required = Enter a name for the tree.
new-tree-root-section = Root person
new-tree-root-help = The person the tree is built from. Every other person of the tree is one of their ancestors.
open-tree-title = Open a tree
open-tree-empty = The library has no tree yet.
open-tree-current = Open now
open-tree-unavailable = Cannot be opened: { $reason }

## Persons

person-first-names = First names
person-first-names-placeholder = Separated by spaces
person-last-name = Last name (birth name)
person-sex = Sex
sex-male = M
sex-female = F
sex-unknown = Unknown
sex-male-long = Male
sex-female-long = Female
sex-unknown-long = Unknown

## Pages

page-not-available = This page will be available in a future version.
tree-page-root = Root person: { $name }
tree-page-persons = { $count ->
    [one] { $count } person
   *[other] { $count } persons
}
tree-page-placeholder = The tree view will be available in a future version.

## Settings

settings-title = Settings
settings-language = Language
settings-theme = Theme
settings-theme-light = Light
settings-theme-dark = Dark
settings-undo-history = Undo history size
settings-undo-history-help = Number of actions that can be undone, from { $min } to { $max }.
language-english = English
language-french = Français

## Notifications

notify-saved = All changes are saved.
notify-save-failed = Changes could not be saved: { $error }
notify-unsaved-banner = Some changes are not saved yet. Press Ctrl+S to try again.
notify-undo = Undo: { $action }
notify-redo = Redo: { $action }
notify-nothing-to-undo = Nothing to undo.
notify-nothing-to-redo = Nothing to redo.
notify-edit-failed = The change could not be applied.
notify-open-failed = The tree could not be opened: { $error }
notify-create-failed = The tree could not be created: { $error }
notify-list-failed = The trees could not be listed: { $error }
notify-settings-failed = The settings could not be saved: { $error }
notify-tree-created = The tree “{ $name }” was created.

## Errors, inserted into notifications

error-database = the database reported an error
error-io = { $path } cannot be accessed
error-wrong-file-type = { $path } is not a Geneiced file
error-newer-format = it was created by a newer version of Geneiced
error-corrupted = the tree file is damaged
error-invalid-content = the tree contains invalid data
error-no-data-directory = the user data folder cannot be found
error-tree-not-found = this tree no longer exists
error-save-failed = earlier changes could not be written to disk
error-interrupted = the operation was interrupted
tree-unavailable-newer-format = created by a newer version of Geneiced
tree-unavailable-wrong-file-type = not a Geneiced file
tree-unavailable-unreadable = the file cannot be read

## Actions, as shown in undo and redo notifications

command-rename-tree = tree rename
command-add-parent = parent addition
command-delete-persons = deletion
command-edit-person = person update
command-add-event = event addition
command-edit-event = event update
command-delete-event = event deletion
command-edit-place = place update
command-edit-event-type = event type update

## Dates

date-unknown = Unknown
date-day-month-year = { $day } { $month } { $year }
date-month-year = { $month } { $year }
date-year = { $year }
date-about = about { $date }
date-before = before { $date }
date-after = after { $date }
date-between = between { $start } and { $end }
month-1 = January
month-2 = February
month-3 = March
month-4 = April
month-5 = May
month-6 = June
month-7 = July
month-8 = August
month-9 = September
month-10 = October
month-11 = November
month-12 = December
