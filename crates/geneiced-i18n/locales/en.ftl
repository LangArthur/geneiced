## Application

app-title = Geneiced
window-title-tree = { $tree } — Geneiced
loading-tree = Opening the tree…
loading-library = Opening the library…
unknown = Unknown

## Menu bar

menu-file = File
menu-file-new-tree = New tree…
menu-file-open = Open…
menu-file-open-recent = Open recent
menu-file-save = Save
menu-file-save-as = Save as…
menu-file-export = Export…
menu-file-import = Import…
menu-file-settings = Settings…
menu-file-quit = Quit
menu-edit = Edit
menu-edit-undo = Undo
menu-edit-redo = Redo
menu-undo-hint = Undo (Ctrl+Z)
menu-redo-hint = Redo (Ctrl+Y)
menu-edit-cut = Cut
menu-edit-copy = Copy
menu-edit-paste = Paste
menu-edit-find = Find
menu-edit-change-root = Change the root person…
menu-tools = Tools
menu-tools-republican = Republican calendar converter
menu-tools-julian = Julian calendar converter
menu-help = Help
menu-help-check-updates = Check for updates
menu-help-about = About Geneiced…
menu-reduce-navigation = Reduce the navigation bar
menu-expand-navigation = Expand the navigation bar

## Navigation bar

nav-family-tree = Family tree
nav-outside-persons = Outside persons
nav-timeline = Timeline
nav-statistics = Statistics
nav-relationship = Relationship calculator
nav-notes = Notes

## Start-up

welcome-title = Welcome to Geneiced
welcome-subtitle = Start by creating your first family tree.
welcome-create-tree = Create a new tree
welcome-open-tree = Open an existing tree
library-error-title = The library cannot be opened
library-error-help = Geneiced stores your trees in { $path }. Check that this folder is accessible, then restart the application.

## Dialogs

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
change-root-title = Change the root person
change-root-current = Current root person: { $name }
change-root-help = The root person is the person the tree is built from: Sosa numbers, the generations of the statistics and the order of the cards to complete start from them. Choose the new one among the persons of the family tree.
change-root-new = New root person
change-root-leaving = { $count ->
    [0] Nobody will leave the family tree.
    [one] { $count } person will leave the family tree and become an outside person.
   *[other] { $count } persons will leave the family tree and become outside persons.
}
change-root-irreversible = This change cannot be undone, and it clears the undo history.
change-root-confirm = Change
change-root-done-title = The root person was changed
change-root-done = { $name } is now the root person.
change-root-left = { $count ->
    [0] Nobody left the family tree.
    [one] { $count } person left the family tree and is now an outside person.
   *[other] { $count } persons left the family tree and are now outside persons.
}
change-root-show-list = Show the list
change-root-hide-list = Hide the list

## Persons

person-first-names = First names
person-first-names-placeholder = Separated by commas
person-last-name = Last name (birth name)
person-sex = Sex
person-married-name = Married name
person-nicknames = Nicknames
person-nicknames-placeholder = Separated by commas
person-noble = Noble
person-alive = Is alive
person-title = Title of nobility
sex-male = M
sex-female = F
sex-unknown = Unknown
sex-male-long = Male
sex-female-long = Female
sex-unknown-long = Unknown

## Save as

save-as-title = Save as
save-as-help = A copy of the tree, with its pictures, is saved in the library under a new name, then opens. The tree as it is now stays unchanged.
save-as-name = Name of the copy
save-as-default-name = { $name } (copy)
save-as-name-required = Enter a name for the copy.
save-as-save = Save
save-as-busy = Saving…

## Calendar converters

converter-republican = Republican calendar
converter-julian = Julian calendar
converter-gregorian = Gregorian calendar
converter-close = Close the converter
converter-full-date = Type a full date: DD/MM/YYYY.
converter-no-equivalent = This date has no equivalent in the other calendar.
converter-outside-republican = Only the years I to XIV ({ $start } to { $end }) can be converted.
republican-month-1 = Vendémiaire
republican-month-2 = Brumaire
republican-month-3 = Frimaire
republican-month-4 = Nivôse
republican-month-5 = Pluviôse
republican-month-6 = Ventôse
republican-month-7 = Germinal
republican-month-8 = Floréal
republican-month-9 = Prairial
republican-month-10 = Messidor
republican-month-11 = Thermidor
republican-month-12 = Fructidor
republican-complementary-days = Complementary days
republican-year = Year { $year }
republican-date = { $day } { $month }, Year { $year }
republican-complementary-date = Complementary day { $day }, Year { $year }

## Export dialog

export-title = Export the tree
export-contents = What the export holds
export-persons = Persons
export-families = Families
export-events = Events
export-sources = Sources
export-pictures = Pictures
export-format = Format
export-format-gedcom = GEDCOM 7 (.ged)
export-format-gedcom-help = The standard format read by most genealogy software. The pictures are not exported, only the text.
export-format-gedzip = GEDZIP archive (.gdz)
export-format-gedzip-help = The GEDCOM 7 file and the profile pictures in one zip file. Not all genealogy software can read it yet.
export-button = Export…
export-busy = Exporting…
export-dialog-title = Export the tree
export-dialog-filter-gedcom = GEDCOM 7 file
export-dialog-filter-gedzip = GEDZIP archive

## Family tree page

tree-search-placeholder = Search a person…
tree-search-no-results = No person found.
tree-search-more-results = Only the first { $count } matches are listed: refine the search.
tree-search-result-birth = Birth: { $date }
tree-generations = Generations
tree-generations-all = All
tree-close-relatives = Close relatives
tree-fit = Fit to screen
tree-show-root = Root person
tree-show-previous = Previous person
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

timeline-exact-only = Only events with an exact date (day, month and year) are shown.
timeline-types = Event types
timeline-filters = Filters
timeline-types-value = { $count ->
    [0] All
   *[other] { $count } hidden
}
timeline-persons-value = { $count ->
    [0] Everyone
    [one] { $count } person
   *[other] { $count } persons
}
timeline-types-all = Show all
timeline-types-none = Hide all
timeline-fit = Fit to screen
timeline-empty = No event has an exact date yet.
timeline-empty-filtered = No event of the chosen types has an exact date.
timeline-chip = { $event } · { $names }
timeline-couple = { $first } & { $second }
timeline-include-outside = Include outside persons
timeline-group = { $first } and { $count } others
timeline-card-help = Click a name to show the person in the family tree.
timeline-persons = Persons
timeline-persons-help = Show only the events of some persons.
timeline-persons-chosen = Only the events of these persons are shown.
timeline-remove-person = Remove from the filter
timeline-related-events = All related events
timeline-related-events-help = Also the events where they are listed as other persons (witnesses, godparents…).
timeline-show-everyone = Show everyone
timeline-empty-persons = No event of the chosen persons and types has an exact date.

## Statistics page

stats-overview = Overview
stats-tile-persons = { $count ->
    [one] person
   *[other] persons
}
stats-tile-generations = { $count ->
    [one] generation of ancestors
   *[other] generations of ancestors
}
stats-tile-events = { $count ->
    [one] event
   *[other] events
}
stats-tile-places = { $count ->
    [one] place
   *[other] places
}
stats-tile-lifespan = average lifespan
stats-tile-outside = { $count ->
    [one] outside person, not counted
   *[other] outside persons, not counted
}
stats-tile-birth-dates = with a birth date
stats-tile-complete = { $count ->
    [one] complete card
   *[other] complete cards
}
stats-men = Men
stats-women = Women
stats-unknown-sex = Sex unknown
stats-everyone = Everyone
stats-events-by-type = Events by type
stats-custom-types = Custom event types
stats-places = Places
stats-earliest-date = Earliest date
stats-latest-date = Latest date
stats-quality = Data quality
stats-with-birth-date = With a birth date
stats-with-death-date = With a death date
stats-alive = Alive
stats-with-place = With a place
stats-with-source = With a source
stats-with-warnings = With data warnings
stats-suspected-duplicates = Possible duplicates
stats-incomplete = Incomplete cards
stats-incomplete-help = A card is incomplete without first names, a last name, a sex, a birth date, a death date (unless the person is ticked as alive) or the date of one of their marriages.
stats-incomplete-help-strict = Strict completion is on: a card is incomplete without first names, a last name, a sex, an exact birth date, an exact death date (unless the person is ticked as alive) or the exact date of one of their marriages. An exact date has a day, a month and a year.
stats-incomplete-total = Incomplete cards
stats-missing-first-names = Without first names
stats-missing-last-name = Without a last name
stats-missing-sex = Sex unknown
stats-missing-birth-date = Without a birth date
stats-missing-death-date = Without a death date or “Is alive”
stats-missing-marriage-date = With an undated marriage
stats-missing-birth-date-exact = Without an exact birth date
stats-missing-death-date-exact = Without an exact death date or “Is alive”
stats-missing-marriage-date-exact = With a marriage not exactly dated
stats-incomplete-list = Cards to complete
stats-incomplete-list-help = Closest to the root person first. Click a name to show the person in the family tree.
stats-incomplete-none = Every card is complete.
stats-incomplete-count = { $count ->
    [one] { $value } card to complete
   *[other] { $value } cards to complete
}
stats-incomplete-show = Show the list
stats-incomplete-hide = Hide the list
stats-missing = Missing: { $items }
stats-item-first-names = first names
stats-item-last-name = last name
stats-item-sex = sex
stats-item-birth-date = birth date
stats-item-death-date = death date
stats-item-marriage-date = marriage date
stats-item-birth-date-exact = exact birth date
stats-item-death-date-exact = exact death date
stats-item-marriage-date-exact = exact marriage date
stats-incomplete-shown = { $shown } of { $total } shown
stats-incomplete-more = { $count ->
    [one] Show 1 more
   *[other] Show { $value } more
}
stats-generations = Ancestors by generation
stats-generation = Generation
stats-known = Known / possible
stats-completeness = Completeness
stats-distinct = Distinct persons
stats-collapse = Pedigree collapse
stats-generations-help = Generation 1 holds the root person's parents. An ancestor reached through several lines holds several places.
# $ancestors is the formatted number, $count the same number for plurals.
stats-distinct-ancestors = { $count ->
    [one] { $ancestors } distinct ancestor
   *[other] { $ancestors } distinct ancestors
}
stats-generations-collapse = Pedigree collapse over the listed generations: { $value }
stats-generations-more = { $count ->
    [one] 1 deeper generation is not listed.
   *[other] { $count } deeper generations are not listed.
}
stats-no-ancestors = The root person has no known parent yet.
stats-life = Life figures
stats-life-help = Ages use dates known at least to the year. The first child is the earliest-born child present in the tree.
stats-lifespan = Lifespan
stats-first-child = Age at first child
stats-first-marriage = Age at first marriage
stats-by-century = By century of birth
stats-century = { $start }–{ $end }
stats-longest-lives = Longest lives
stats-no-life-figures = No age can be computed yet: ages need dates known at least to the year.
# An average age; $value is the formatted number.
stats-years = { $value } years
stats-age = { $count ->
    [one] { $count } year
   *[other] { $count } years
}
# $value is the formatted number, $count the same number for plurals.
stats-sample = { $count ->
    [one] 1 person
   *[other] { $value } persons
}
stats-no-value = —
stats-rankings = Names, places and professions
stats-last-names = Last names
stats-first-names = First names
stats-birth-places = Birth places
stats-death-places = Death places
stats-professions = Professions
stats-ranking-empty = None yet.
stats-percent = { $value }%
stats-percent-below = < { $value }%
stats-ratio = { $known } / { $possible }
stats-dates = { $birth } – { $death }

## Relationship calculator page

kinship-first = First person
kinship-second = Second person
kinship-swap = Swap
kinship-choose = Choose two persons of the tree to see how they are related.
kinship-same-person = These are the same person.
# $relation is a relationship name, such as "great-uncle".
kinship-relation = { $second } is the { $relation } of { $first }.
kinship-no-blood = They are not related by blood.
kinship-unrelated = { $first } and { $second } are not related.
kinship-unknown = No relationship is known between { $first } and { $second }.
kinship-common-descendant = Closest common descendant: { $name }
kinship-common-ancestors = { $count ->
    [one] Common ancestor: { $names }
   *[other] Common ancestors: { $names }
}
kinship-couple = { $first } and { $second }
kinship-ties = { $count ->
    [one] They are related in one way.
   *[other] They are related in { $count } ways, the closest first.
}
kinship-omitted = { $count ->
    [one] One more distant relationship is not listed.
   *[other] { $count } more distant relationships are not listed.
}
kinship-chain-help = Click a person to show them in the family tree.

## Relationship names. $sex is male, female or other (unknown).

kin-ancestor = { $generations ->
    [1] { $sex ->
        [male] father
        [female] mother
       *[other] parent
    }
    [2] { $sex ->
        [male] grandfather
        [female] grandmother
       *[other] grandparent
    }
    [3] { $sex ->
        [male] great-grandfather
        [female] great-grandmother
       *[other] great-grandparent
    }
    [4] { $sex ->
        [male] great-great-grandfather
        [female] great-great-grandmother
       *[other] great-great-grandparent
    }
   *[other] { $greats }{ NUMBER($greats, type: "ordinal") ->
        [one] st
        [two] nd
        [few] rd
       *[other] th
    } great-{ $sex ->
        [male] grandfather
        [female] grandmother
       *[other] grandparent
    }
}
kin-descendant = { $generations ->
    [1] { $sex ->
        [male] son
        [female] daughter
       *[other] child
    }
    [2] { $sex ->
        [male] grandson
        [female] granddaughter
       *[other] grandchild
    }
    [3] { $sex ->
        [male] great-grandson
        [female] great-granddaughter
       *[other] great-grandchild
    }
    [4] { $sex ->
        [male] great-great-grandson
        [female] great-great-granddaughter
       *[other] great-great-grandchild
    }
   *[other] { $greats }{ NUMBER($greats, type: "ordinal") ->
        [one] st
        [two] nd
        [few] rd
       *[other] th
    } great-{ $sex ->
        [male] grandson
        [female] granddaughter
       *[other] grandchild
    }
}
kin-sibling = { $sex ->
    [male] brother
    [female] sister
   *[other] sibling
}
# A relationship through a single common ancestor, such as a half-brother.
kin-half = half-{ $relation }
kin-uncle = { $generations ->
    [1] { $sex ->
        [male] uncle
        [female] aunt
       *[other] uncle or aunt
    }
    [2] { $sex ->
        [male] great-uncle
        [female] great-aunt
       *[other] great-uncle or great-aunt
    }
    [3] { $sex ->
        [male] great-great-uncle
        [female] great-great-aunt
       *[other] great-great-uncle or great-great-aunt
    }
   *[other] { $greats }{ NUMBER($greats, type: "ordinal") ->
        [one] st
        [two] nd
        [few] rd
       *[other] th
    } great-{ $sex ->
        [male] uncle
        [female] aunt
       *[other] uncle or aunt
    }
}
kin-nephew = { $generations ->
    [1] { $sex ->
        [male] nephew
        [female] niece
       *[other] nephew or niece
    }
    [2] { $sex ->
        [male] great-nephew
        [female] great-niece
       *[other] great-nephew or great-niece
    }
    [3] { $sex ->
        [male] great-great-nephew
        [female] great-great-niece
       *[other] great-great-nephew or great-great-niece
    }
   *[other] { $greats }{ NUMBER($greats, type: "ordinal") ->
        [one] st
        [two] nd
        [few] rd
       *[other] th
    } great-{ $sex ->
        [male] nephew
        [female] niece
       *[other] nephew or niece
    }
}
kin-cousin = { $degree ->
    [1] first cousin
    [2] second cousin
    [3] third cousin
    [4] fourth cousin
    [5] fifth cousin
    [6] sixth cousin
    [7] seventh cousin
    [8] eighth cousin
    [9] ninth cousin
    [10] tenth cousin
   *[other] { $degree }{ NUMBER($degree, type: "ordinal") ->
        [one] st
        [two] nd
        [few] rd
       *[other] th
    } cousin
}
# A cousin of another generation: $relation is the cousin's name, $older is
# yes when the cousin belongs to the older generation.
kin-removed = { $removed ->
    [1] { $relation } once removed
    [2] { $relation } twice removed
   *[other] { $relation } { $removed } times removed
}
kin-partner = { $married ->
    [yes] { $sex ->
        [male] husband
        [female] wife
       *[other] spouse
    }
   *[no] partner
}
kin-parent-in-law = { $generations ->
    [1] { $sex ->
        [male] father-in-law
        [female] mother-in-law
       *[other] parent-in-law
    }
   *[other] { $ancestor }-in-law
}
kin-child-in-law = { $generations ->
    [1] { $sex ->
        [male] son-in-law
        [female] daughter-in-law
       *[other] child-in-law
    }
   *[other] { $descendant }-in-law
}
kin-sibling-in-law = { $sex ->
    [male] brother-in-law
    [female] sister-in-law
   *[other] sibling-in-law
}
kin-step-parent = { $generations ->
    [1] { $sex ->
        [male] stepfather
        [female] stepmother
       *[other] step-parent
    }
   *[other] step-{ $ancestor }
}
kin-step-child = { $generations ->
    [1] { $sex ->
        [male] stepson
        [female] stepdaughter
       *[other] stepchild
    }
   *[other] step-{ $descendant }
}

## Notes page

notes-new = New note
notes-empty = No notes yet. Keep here your leads, the records to look for and what is left to do.
notes-none-tagged = No note has the selected tags.
notes-tags = Tags
notes-no-tags = No tags yet: give a note its first one.
notes-created = Created on { $date }
notes-empty-note = Empty note
notes-delete = Delete the note
# $name is the name of the tag.
notes-delete-tag = Delete the tag “{ $name }” from every note
notes-filter-placeholder = Filter by tag
notes-no-matching-tag = No tag matches.
notes-unselect-tag = Remove from the filter
note-title = Note
note-placeholder = Write in Markdown: # heading, **bold**, *italic*, - list, `code`, [link](address)
note-add-tag = Add a tag
note-create-tag = Create the tag “{ $name }”
note-remove-tag = Remove the tag
notify-note-deleted = The note was deleted.
notify-tag-deleted = The tag “{ $name }” was deleted.

## Summary and full cards

card-sosa = Sosa { $number }
card-birth = b. { $date }
card-death = d. { $date }
card-alive = alive
full-card-professions = Professions
full-card-professions-placeholder = Separated by commas
full-card-parents = Parents
full-card-replace = Replace
full-card-replace-parent = Replace this parent, for this person only
full-card-remove-parent = Remove this parent, for this person only
full-card-partners = { $count ->
    [one] Partner
   *[other] Partners
}
full-card-siblings = { $count ->
    [one] Sibling
   *[other] Siblings
}
full-card-half-siblings = { $count ->
    [one] Half-sibling
   *[other] Half-siblings
}
full-card-children = { $count ->
    [one] Child
   *[other] Children
}
full-card-notes = Notes
full-card-notes-placeholder = Notes about this person
full-card-warnings = Data warnings
full-card-duplicates = Possible duplicates
warning-death-before-birth = The death is dated before the birth.
warning-alive-too-old = Ticked as alive, but older than 120.
warning-event-before-birth = The event “{ $event }” is dated before the birth.
warning-event-after-death = The event “{ $event }” is dated more than a month after the death.
warning-duplicate-event = The event “{ $event }” is entered { $count ->
        [2] twice
       *[other] { $count } times
    }.
warning-born-after-child = Born after their child { $name }.
warning-parent-born-after = Their parent { $name } was born after them.
warning-too-young-at-birth = Younger than { $age } at the birth of their child { $name }.
warning-too-old-at-birth = Older than { $age } at the birth of their child { $name }.
warning-parent-too-young = Their parent { $name } was younger than { $age } at their birth.
warning-parent-too-old = Their parent { $name } was older than { $age } at their birth.
warning-died-before-child = Died more than a year before the birth of their child { $name }.
warning-parent-died-before = Their parent { $name } died more than a year before their birth.
warning-import-date-not-understood = The date of “{ $event }” could not be read at import: { $original }
warning-import-julian-converted = The date of “{ $event }” was converted from the Julian calendar at import: { $original }
warning-import-julian-kept = The date of “{ $event }” is in the Julian calendar and was kept as it is, so it may be off by a few days: { $original }
warning-import-republican-converted = The date of “{ $event }” was converted from the French republican calendar at import: { $original }
warning-import-qualifier-changed = The date of “{ $event }” was changed into the closest kind of date at import: { $original }
warning-import-picture-thumbnail = The picture was not found at import, so its small copy from the imported file is used: { $original }
warning-import-picture-not-imported = The picture could not be imported: { $original }
event-birth = Birth
event-baptism = Baptism
event-marriage = Marriage
event-death = Death
event-marriage-civil = Civil marriage
event-marriage-religious = Religious marriage

## Editing

menu-add-parent = Add parent
menu-add-child = Add child
menu-add-outside-person = Add an outside person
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
event-field-persons = Other persons
event-add-person = + Add a person
event-person-search-placeholder = Search a person…
event-remove-person = Remove from the event
event-field-linked = Shared with
event-link-person = Link: share the event with this person
event-unlink-person = Unlink: list this person among the other persons again
event-source-placeholder = Where this information comes from
event-type-other = Other…
event-type-name-placeholder = Name of the new type, then Enter
event-remove = Remove
event-duplicate = Entered { $count ->
        [2] twice
       *[other] { $count } times
    }, with the same type, date and persons.
event-duplicate-delete = Delete
event-duplicate-delete-help = Deletes this copy.
event-duplicate-merge = Merge
event-duplicate-merge-help = Keeps this copy and adds the details of the others to it.
event-field-ceremony = Ceremony
ceremony-unknown = Not specified
ceremony-civil = Civil
ceremony-religious = Religious
event-choose-partner = + Choose the partner
event-new-person = New person…
event-remove-partner = Remove the partner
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
parent-form-siblings = Also the parent of the full siblings of { $name }: { $names }.
child-form-title = New child of { $name }
child-form-other-parent = Other parent
child-form-copy-help = Choose a person: they become this child. A person without parents joins the family of the two parents, a person with one parent gets the other one.
child-form-save = Add the child
outside-form-title = New person
outside-form-save = Add the person
spouse-form-title = New spouse of { $name }
spouse-form-note = They share this marriage with { $name }. Without a child in the family tree, they are an outside person.
associate-form-note = They are one of the other persons of an event of { $name }. Without links to the family tree, they are an outside person.
spouse-form-save = Add the spouse
outside-search-placeholder = { $count ->
    [0] Search an outside person…
    [one] Search among { $count } person…
   *[other] Search among { $count } persons…
}
outside-new = New outside person
outside-empty = No outside person yet. Outside persons are related to the family, but nobody knows how yet: add one, describe them in their notes, and give them a parent or a child of the tree once the link is found.
outside-no-match = No outside person matches this search.
parent-form-copy = Copy an existing person
parent-form-copy-help = Choose a person of the tree: they become this parent and appear at both places in the tree.
parent-form-copy-placeholder = Search a person…
parent-form-new = Or enter a new person
parent-form-save = Add the parent
parent-form-fix-errors = Correct the highlighted fields first.
delete-title = Delete { $name }?
delete-summary = { $count ->
    [one] { $name } will be deleted.
   *[other] { $count } persons will be deleted: { $name } and { $others ->
        [one] one relative linked to the root person only through them
       *[other] { $others } relatives linked to the root person only through them
    }.
}
delete-kept = Persons still linked to the root person in another way are kept. You can undo the deletion.
delete-confirm = Delete
edit-error-both-parents = This person already has two parents.
edit-error-already-parent = This person is already a parent of the child.
edit-error-not-parent = This person is no longer a parent of the child.
edit-error-same-parent = The two parents must be different persons.
edit-error-cycle = A person can never be their own ancestor.
edit-error-unique-event = This person already has an event of type “{ $event }”.
edit-error-empty-type = Give the new event type a name.
edit-error-partner = This event cannot be shared with a partner.
edit-error-already-in-event = This person already takes part in this event.
edit-error-link = This event cannot be shared with its other persons.
edit-error-not-in-event = This person no longer takes part in this event in this way.
edit-error-parents-differ = These two persons have different parents: merge their parents first.
edit-error-shared-child = These two persons are parents of the same child and cannot be merged.
edit-error-same-person = A person cannot be merged with themselves.
edit-error-root = The root person cannot be deleted.
edit-error-already-root = This person is already the root person.
edit-error-outside-root = An outside person cannot become the root person.

## Settings

settings-title = Settings
settings-language = Language
settings-theme = Theme
settings-theme-light = Light
settings-theme-dark = Dark
settings-cards = Cards
settings-show-married-name = Show the married name
settings-show-married-name-help = When it is hidden, a married name already entered is kept, and still found by the search and exported.
settings-hide-alive = Hide “Is alive” for persons older than 120
settings-hide-alive-help = A person already ticked as alive keeps the tick, so that it can be removed.
settings-name-order = Order of the names on the cards:
settings-name-order-last-name = Last name first
settings-name-order-first-names = First names first
settings-show-all-first-names = Show every first name on the cards
settings-long-names = When the first names do not fit on one line:
settings-long-names-grow = Make the card taller
settings-long-names-shrink = Make the text smaller
settings-completion = Complete cards
settings-strict-completion = Strict completion
settings-strict-completion-help = A card is marked complete only when its birth, death and marriage dates are exact: a day, a month and a year. Otherwise, vague dates such as “about 1850” count. The statistics follow this choice too.
settings-undo-history = Undo history size
settings-undo-history-help = Number of actions that can be undone, from { $min } to { $max }.
settings-warnings = Warnings
settings-warnings-help = Data warnings point out impossible or unlikely dates with an orange badge on the cards. Untick those you do not want.
settings-warnings-tick-all = Tick all
settings-warnings-untick-all = Untick all
settings-warning-death-before-birth = Death before birth
settings-warning-alive-too-old = Person ticked as alive but older than 120
settings-warning-event-before-birth = Event dated before birth
settings-warning-event-after-death = Event dated more than a month after death
settings-warning-parent-born-after-child = Parent born after their child
settings-warning-parent-too-young = Parent too young at the birth of their child
settings-warning-parent-too-old = Parent too old at the birth of their child
settings-warning-parent-died-before-birth = Parent dead more than a year before the birth of their child
settings-warning-duplicate-event = Event entered more than once
settings-parent-ages = Ages of parents
settings-parent-youngest = Youngest
settings-parent-oldest = Oldest
settings-parent-ages-help = A parent younger or older than these ages at the birth of their child gets a data warning, and so does the child.
settings-parent-ages-missing = Enter both ages. Until then, { $youngest } and { $oldest } stay in use.
settings-parent-ages-order = The youngest age must be lower than the oldest. Until then, { $youngest } and { $oldest } stay in use.
settings-updates = Updates
settings-check-updates = Check for a new version when Geneiced starts

## About

about-title = About Geneiced
about-version = Version { $version }
about-description = A simple genealogy application, made to be used offline.
about-licence = Distributed under the MIT licence.
about-project-page = Project page
about-third-party = Third-party licences
about-third-party-missing = The third-party licences are installed with the program.
about-icons = Icons
about-icon-application = Application icon:
about-icon-fan-chart = Fan chart button:
about-icon-fit = Fit to screen button:
about-icon-tree-view = Tree view button and Family tree page:
about-icon-outside-persons = Outside persons page:
about-icon-timeline = Timeline page:
about-icon-statistics = Statistics page:
about-icon-relationship = Relationship calculator page:
about-icon-notes = Notes page:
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
notify-skip-failed = The skipped version could not be saved: { $error }
notify-update-checking = Checking for updates…
notify-up-to-date = You are using the latest version of Geneiced ({ $version }).
notify-update-check-failed = The update check failed. Check the internet connection, then try again.
notify-copy-saved = The copy “{ $name }” was saved and opened.
notify-copy-failed = The copy could not be saved: { $error }
notify-recent-failed = The recently opened trees could not be read: { $error }
notify-page-not-opened = The page could not be opened in the browser.
notify-licences-not-opened = The third-party licences could not be opened.
update-available = Geneiced { $version } is available. You are using version { $current }.
update-download = Download
update-skip = Skip this version
notify-tree-created = The tree “{ $name }” was created.
notify-tree-settings-failed = The view options could not be saved: { $error }
notify-parent-added = The parent was added.
notify-parent-copied = The person was added as a parent.
notify-child-added = The child was added.
notify-child-copied = The person was added as a child.
notify-outside-added = The outside person was added.
notify-spouse-added = The spouse was added.
notify-joined-tree = { $name } joined the family tree.
notify-joined-tree-count = { $count } persons joined the family tree.
notify-persons-deleted = { $count ->
    [one] 1 person was deleted.
   *[other] { $count } persons were deleted.
}
notify-merged = The two persons were merged.
notify-both-parents = This person already has two parents.
notify-picture-failed = The picture could not be added: { $error }
notify-date-not-saved = A date was not saved. { $error }
notify-exported = The tree was exported to { $path }.
notify-export-failed = The tree could not be exported: { $error }
notify-export-missing-pictures = { $count ->
    [one] 1 picture was not found and was left out.
   *[other] { $count } pictures were not found and were left out.
}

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
error-export-picture = the picture { $path } cannot be read
error-export-archive = the archive could not be built
error-unsupported-picture = { $path } is not a PNG or JPEG picture
error-picture-too-large = { $path } is too large for a profile picture
tree-unavailable-newer-format = created by a newer version of Geneiced
tree-unavailable-wrong-file-type = not a Geneiced file
tree-unavailable-unreadable = the file cannot be read

## Actions, as shown in undo and redo notifications

command-rename-tree = tree rename
command-add-parent = parent addition
command-remove-parent = parent removal
command-replace-parent = parent replacement
command-add-child = child addition
command-add-outside-person = outside person addition
command-add-spouse = spouse addition
command-delete-persons = deletion
command-edit-person = person update
command-add-event = event addition
command-edit-event = event update
command-delete-event = event deletion
command-edit-place = place update
command-edit-event-type = event type update
command-merge-persons = merge
command-merge-events = event merge
command-mark-distinct = marking as different persons
command-dismiss-import-warning = import warning dismissal
command-change-root = root person change
command-add-note = note addition
command-edit-note = note update
command-delete-note = note deletion
command-delete-tag = tag deletion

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

## Heredis import: description lines, roles, sources and the leftover report.

import-line-title = Title: { $value }
import-line-time = Time: { $value }
import-line-precise-place = Precise place: { $value }
import-line-cause = Cause: { $value }
import-line-age = Age on the record: { $value }
import-line-husband-age = Husband’s age on the record: { $value }
import-line-wife-age = Wife’s age on the record: { $value }
import-line-to-search = Record still to be found
import-line-private = Private in Heredis
import-line-union = Union: { $value }
import-line-role = { $role }: { $name }
import-line-role-details = { $role }: { $name } ({ $details })
import-link-age = age { $value }
import-line-prefix = Name prefix: { $value }
import-line-suffix = Name suffix: { $value }
import-role-declarant = Declarant
import-role-registrar = Registrar
import-role-officiant = Officiant
import-role-godparent = { $sex ->
    [male] Godfather
    [female] Godmother
   *[other] Godparent
}
import-role-present = Present
import-role-witness = Witness
import-role-notary = Notary
import-role-father = Father
import-role-mother = Mother
import-role-head = Head of household
import-role-wife = Wife of the head of household
import-role-child = Child of the head of household
import-role-household = Member of the household
import-role-other = Heredis role { $code }
import-source-reference = Reference: { $value }
import-source-archive = Location in the archive: { $value }
import-source-repository = Repository: { $value }
import-source-date = Date: { $value }
import-source-transcription = Transcription: { $value }
import-source-citation = Citation: { $value }
import-report-title = Heredis import report
import-report-file = File: { $name } ({ $version })
import-report-tree = Tree: { $name }
import-report-date = Imported on { $date }
import-report-intro = This report lists what the import could not read, changed or left out. It is a snapshot: it does not follow the edits made afterwards. A copy of the original file is kept beside it.
import-report-counts = { $persons } persons, { $events } events, { $places } places, { $warnings } import warnings.
import-report-section-warnings = Values changed or not understood
import-report-section-persons = Not imported, by person
import-report-section-places = Details of places not imported
import-report-section-other = Other things not imported
import-report-none = Nothing.
import-report-person = { $name } ({ $dates })
import-report-no-descendants = Marked in Heredis as having no descendants
import-report-no-union = Marked in Heredis as having no union
import-report-signature = Heredis signature code: { $code }
import-report-filiation = Heredis filiation code: { $code }
import-report-father-not-found = Father marked in Heredis as not to be found
import-report-mother-not-found = Mother marked in Heredis as not to be found
import-report-confidential = Marked as confidential in Heredis
import-report-link = Link to { $name } (Heredis link type { $code })
import-report-link-comment = Link to { $name } (Heredis link type { $code }): { $comment }
import-report-media = Media not imported: { $path }
import-report-media-event = Media of “{ $event }” not imported: { $path }
import-report-media-union = Media of the union with { $name } not imported: { $path }
import-report-union-note = Note of the union with { $name }: { $note }
import-report-union-kind = Kind of the union with { $name }: { $note }
import-report-second-event = Another “{ $event }” was imported as a custom event of that name
import-report-place = { $name }: { $details }
import-report-region = region { $value }
import-report-place-code = code { $value }
import-report-coordinates = coordinates { $latitude }, { $longitude }
import-report-place-note = note: { $value }
import-report-root-not-found = The root person (de cujus) Heredis names is not in the file: { $name } was taken as the root person.
import-report-unused-place = Place used by no event: { $name }
import-report-unused-source = Source cited by no imported event: { $title }
import-report-source-media = Media of the source “{ $title }” not imported: { $path }
import-report-place-media = Media of the place “{ $name }” not imported: { $path }
import-report-event-without-person = “{ $event }” of nobody in the file, not imported ({ $date })

## GEDCOM import: description and note lines, roles, facts and the leftover report.

import-line-type = Type: { $value }
import-line-address = Address: { $value }
import-line-contact = Contact: { $value }
import-line-agency = Agency: { $value }
import-line-date-phrase = Date as written: { $value }
import-line-source = Source: { $value }
import-line-fact = { $name }: { $value }
import-role-associated = Associated person
import-role-child-of = Child
import-role-clergy = Member of the clergy
import-role-friend = Friend
import-role-multiple = Born together (twin...)
import-role-neighbour = Neighbour
import-role-parent = Parent
import-role-spouse = { $sex ->
    [male] Husband
    [female] Wife
   *[other] Spouse
}
import-pedigree-adopted = adopted
import-pedigree-foster = fostered
import-source-author = Author: { $value }
import-source-publication = Publication: { $value }
import-source-page = Page: { $value }
import-source-quality = Reliability (0 to 3): { $value }
import-fact-adoption = Adoption
import-fact-annulment = Annulment of marriage
import-fact-banns = Marriage banns
import-fact-bar-mitzvah = Bar mitzvah
import-fact-bat-mitzvah = Bat mitzvah
import-fact-blessing = Blessing
import-fact-burial = Burial
import-fact-caste = Caste
import-fact-census = Census
import-fact-children = Number of children
import-fact-confirmation = Confirmation
import-fact-cremation = Cremation
import-fact-description = Physical description
import-fact-divorce = Divorce
import-fact-divorce-filed = Divorce filing
import-fact-education = Education
import-fact-emigration = Emigration
import-fact-engagement = Engagement
import-fact-event = Event
import-fact-first-communion = First communion
import-fact-graduation = Graduation
import-fact-identification = Identification number
import-fact-immigration = Immigration
import-fact-marriages = Number of marriages
import-fact-marriage-contract = Marriage contract
import-fact-marriage-licence = Marriage licence
import-fact-marriage-settlement = Marriage settlement
import-fact-nationality = Nationality
import-fact-naturalisation = Naturalisation
import-fact-occupation = Occupation
import-fact-ordination = Ordination
import-fact-other = Fact
import-fact-probate = Probate
import-fact-property = Property
import-fact-religion = Religion
import-fact-residence = Residence
import-fact-retirement = Retirement
import-fact-social-security = Social security number
import-fact-title = Title
import-fact-will = Will
import-report-title-gedcom = GEDCOM import report
import-report-structure = Not imported: { $text }
import-report-event-structure = Detail of “{ $event }” not imported: { $text }
import-report-union-structure = Detail of the union with { $name } not imported: { $text }
import-report-source-structure = Detail of the source “{ $title }” not imported: { $text }
import-report-other-parents = Other parents not imported: { $names }
import-report-other-parents-kind = Other parents not imported: { $names } ({ $kind })
import-report-parents-kind = The parents were imported without their kind of link: { $kind }
import-report-parents-loop = Parents not imported, since this person would be their own ancestor: { $names }
import-report-encoding = The file says that its text is encoded in “{ $name }”, which could not be followed: check the accented letters
import-report-encoding-unknown = The file does not say how its text is encoded: check the accented letters
import-report-file-note = Note of the file: { $note }
import-report-line = Line not understood: { $text }
import-report-unused-note = Note used by nothing imported: { $note }

## Import dialog, its summary and the import warnings.

import-title = Import a tree
import-intro = Create a new tree from a GEDCOM file (.ged, versions 7 and 5.5), a GEDZIP archive (.gdz) or a Heredis file (.heredis, Heredis 20.2 only).
import-original = The file is not modified. A copy of it is kept with the new tree, beside an import report.
import-warnings-help = Every value the import changed or could not read (calendars, vague dates, pictures) gets an import warning on the card of its person.
import-choose = Choose a file…
import-checking = Checking the file…
import-file = File
import-name = Name of the new tree
import-root = Root person
import-root-help = The person the tree is built from. The first person of the file is proposed, and the root person can be changed later.
import-button = Import
import-busy = Importing…
import-dialog-title = Choose a file to import
import-dialog-filter = GEDCOM, GEDZIP and Heredis files
notify-import-failed = The import failed: { $error }
error-heredis-not-heredis = { $path } is not a Heredis file
error-heredis-version = this Heredis file is of version { $version }, and only files of Heredis 20.2 (version 713) can be imported
error-heredis-read = the Heredis file cannot be read
error-heredis-inconsistent = the Heredis file holds data that cannot be imported
error-heredis-empty = the Heredis file has no person
error-gedcom-not-gedcom = { $path } is not a GEDCOM file
error-gedcom-version = this GEDCOM file is of version { $version }, and only versions 7 and 5.5 can be imported
error-gedcom-read = { $path } cannot be read
error-gedcom-too-large = { $path } is too large to be imported
error-gedcom-inconsistent = the GEDCOM file holds data that cannot be imported
error-gedcom-empty = the GEDCOM file has no person
import-summary-title = Import finished
import-summary-tree = The tree “{ $name }” is open.
import-summary-persons = Persons of the family tree
import-summary-outside = Outside persons
import-summary-events = Events
import-summary-places = Places
import-summary-pictures = Pictures
import-summary-warnings = Import warnings
import-summary-left-out = Things not imported
import-summary-report = The report lists everything that was changed or not imported. It is kept with the tree: { $path }
import-summary-open-report = Open the report
notify-report-not-opened = The report cannot be opened: { $path }
full-card-dismiss = Dismiss
stats-import-warnings = Import warnings
stats-import-warnings-help = Values the import changed or could not read, closest to the root person first. Click a name to show the person and check the value, then dismiss the warning with its ×.
stats-import-warnings-count = { $count ->
    [one] { $value } import warning to check
   *[other] { $value } import warnings to check
}
stats-import-warning-dismiss = Dismiss this warning

## Start-up failures, in a message box

fatal-start-failed = Geneiced could not start.
fatal-graphics-failed = Geneiced could not use the graphics card. It needs a graphics card supporting DirectX 12 or Vulkan; updating its driver may help.
fatal-panic = Geneiced stopped because of an unexpected error.
fatal-log = The log, in { $path }, may tell more.
