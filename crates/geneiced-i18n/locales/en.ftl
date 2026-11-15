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
person-married-name = Married name
person-nicknames = Nicknames
person-nicknames-placeholder = Separated by commas
sex-male = M
sex-female = F
sex-unknown = Unknown
sex-male-long = Male
sex-female-long = Female
sex-unknown-long = Unknown

## Pages

page-not-available = This page will be available in a future version.

## Family tree page

tree-search-placeholder = Search a person…
tree-search-no-results = No person found.
tree-search-more-results = Only the first { $count } matches are listed: refine the search.
tree-search-result-birth = Birth: { $date }
tree-generations = Generations
tree-generations-all = All
tree-fit = Fit to screen
tree-show-root = Root person
tree-view-tree = Tree view
tree-view-fan = Fan chart
# Birth and death years in a fan chart cell, for example "1850 – 1921".
fan-years = { $birth } – { $death }
tree-truncated = { $count ->
    [one] The tree is too large to show completely: 1 generation is shown.
   *[other] The tree is too large to show completely: { $count } generations are shown.
}
tree-unavailable = The tree cannot be shown.

## Timeline page

timeline-count = { $count ->
    [one] { $count } event
   *[other] { $count } events
}
timeline-exact-only = Only events with an exact date (day, month and year) are shown.
timeline-types = Event types
timeline-types-hidden = { $count ->
    [one] { $count } type hidden
   *[other] { $count } types hidden
}
timeline-types-all = Show all
timeline-types-none = Hide all
timeline-fit = Fit to screen
timeline-empty = No event has an exact date yet.
timeline-empty-filtered = No event of the chosen types has an exact date.
timeline-chip = { $event } · { $names }
timeline-couple = { $first } & { $second }
timeline-card-help = Click a name to show the person in the family tree.

## Summary and full cards

card-sosa = Sosa { $number }
card-birth = b. { $date }
card-death = d. { $date }
full-card-profession = Profession
full-card-parents = Parents
full-card-partners = { $count ->
    [one] Partner
   *[other] Partners
}
full-card-children = { $count ->
    [one] Child
   *[other] Children
}
full-card-events = Events
full-card-notes = Notes
full-card-notes-placeholder = Notes about this person
full-card-warnings = Data warnings
full-card-duplicates = Possible duplicates
warning-death-before-birth = The death is dated before the birth.
warning-event-before-birth = The event “{ $event }” is dated before the birth.
warning-event-after-death = The event “{ $event }” is dated after the death.
warning-born-after-child = Born after their child { $name }.
warning-parent-born-after = Their parent { $name } was born after them.
event-birth = Birth
event-baptism = Baptism
event-marriage = Marriage
event-death = Death

## Editing

menu-add-parent = Add parent
menu-delete = Delete
date-mode-exact = Exact
date-mode-about = About
date-mode-before = Before
date-mode-after = After
date-mode-between = Between
date-mode-and = and
date-input-placeholder = DD/MM/YYYY
date-input-format = Type the date as DD/MM/YYYY, MM/YYYY or YYYY.
date-input-year = The year must be between 1 and 9999.
date-input-month = This month does not exist.
date-input-day = This day does not exist in this month.
date-input-missing-bound = Type both dates of the range.
date-input-inverted = The first date of the range must be before the second one.
event-field-date = Date
event-field-place = Place
event-field-description = Description
event-field-source = Source
event-field-partner = With
event-source-placeholder = Where this information comes from
event-type-other = Other…
event-type-name-placeholder = Name of the new type, then Enter
event-remove = Remove
event-partner-none = Nobody (alone)
event-add = Add an event…
place-placeholder = Town, village, parish…
place-new = New place: { $name }
place-free-text = “{ $name }” for this event only
picture-choose = Choose a picture…
picture-remove = Remove the picture
picture-dialog-title = Choose a profile picture
picture-dialog-filter = Pictures (PNG, JPEG)
duplicate-merge = Merge into this person
duplicate-distinct = Not the same person
parent-form-title = New parent of { $name }
parent-form-copy = Copy an existing person
parent-form-copy-help = Choose a person of the tree: they become this parent and appear at both places in the tree.
parent-form-copy-placeholder = Search a person…
parent-form-new = Or enter a new person
parent-form-save = Add the parent
parent-form-fix-errors = Correct the highlighted fields first.
delete-title = Delete { $name }?
delete-summary = { $count ->
    [one] { $name } will be deleted.
   *[other] { $count } persons will be deleted: { $name } and { $ancestors ->
        [one] one of their ancestors
       *[other] { $ancestors } of their ancestors
    }.
}
delete-kept = Ancestors still linked to the root person through another line are kept. You can undo the deletion.
delete-confirm = Delete
edit-error-both-parents = This person already has two parents.
edit-error-already-parent = This person is already a parent of the child.
edit-error-cycle = A person can never be their own ancestor.
edit-error-unique-event = This person already has an event of type “{ $event }”.
edit-error-empty-type = Give the new event type a name.
edit-error-partner = This event cannot be shared with a partner.
edit-error-parents-differ = These two persons have different parents: merge their parents first.
edit-error-shared-child = These two persons are parents of the same child and cannot be merged.
edit-error-same-person = A person cannot be merged with themselves.
edit-error-root = The root person cannot be deleted.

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
notify-tree-settings-failed = The view options could not be saved: { $error }
notify-parent-added = The parent was added.
notify-parent-copied = The person was added as a parent.
notify-persons-deleted = { $count ->
    [one] 1 person was deleted.
   *[other] { $count } persons were deleted.
}
notify-merged = The two persons were merged.
notify-both-parents = This person already has two parents.
notify-picture-failed = The picture could not be added: { $error }
notify-date-not-saved = A date was not saved. { $error }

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
error-unsupported-picture = { $path } is not a PNG or JPEG picture
error-picture-too-large = { $path } is too large for a profile picture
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
command-merge-persons = merge
command-mark-distinct = marking as different persons

## Dates

date-unknown = Unknown
date-day-month-year = { $day } { $month } { $year }
date-month-year = { $month } { $year }
date-year = { $year }
date-about = about { $date }
date-before = before { $date }
date-after = after { $date }
date-between = between { $start } and { $end }
# Short forms showing only years, for example in the fan chart.
date-short-unknown = ?
date-short-about = c. { $year }
date-short-before = bef. { $year }
date-short-after = aft. { $year }
date-short-between = { $start }/{ $end }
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
