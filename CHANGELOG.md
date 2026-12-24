# Changelog

The changes of each version of Geneiced. A release is made from the section
of its version: its text becomes the notes of the GitHub release.

## 0.3.0

- **Menus**: the menu bar is reorganised into File, Edit, Tools and Help
  menus, their entries grouped by kind; pointing at another menu while one is
  open opens it.
- **File**: Open recent lists the last ten trees opened; Save writes the
  pending changes at once; Save as saves a copy of the open tree under a new
  name and opens it; Quit closes Geneiced.
- **GEDCOM import**: the import dialog also creates a tree from a GEDCOM file
  (`.ged`, versions 7 and 5.5) or a GEDZIP archive (`.gdz`, with its
  pictures). The root person is chosen in the dialog, the first person of the
  file being proposed. Dated facts become events, the others go in the notes
  of the person, and a report lists what was not imported.
- **Export, import and settings** are now dialogs opened from the File menu
  instead of pages of the navigation bar.
- **Edit**: Undo, Redo, Cut, Copy and Paste (on text), Find, which puts the
  cursor in the search of the family tree, and "Change the root person…",
  moved from the former Tree menu.
- **Calendar converters** (Tools menu): republican and Julian dates converted
  to Gregorian dates and back, centred in a band at the top of the page. Both
  sides can be edited, and each follows the other at once. The converter shown
  is ticked in the Tools menu, and choosing it again closes it.
- **Check for updates** (Help menu) asks GitHub at once, even when the
  automatic check is turned off, and says when Geneiced is up to date.
- **UI update**: menu bar has been compacted, text in export and import modals
has be rephrased and simplified. menu bar tone has been sets apart from the
navigation bar.
- **Light theme** full rework of the color palette
- **Undo and Redo** buttons in the menu bar.
- **Outside persons**: their cards are drawn like those of the family tree,
  with the check of a complete card and the warning badges. Pointing at a card
  or clicking it opens the full card beside it, as in the family tree, and a
  right-click offers Add parent, Add child and Delete. Like the family tree,
  the tools of this page has been reorganized and reworked.
- **Titles of nobility** are shown on the cards, under the first name, and in
  the fan chart cells that have room for them.
- **Cards settings**: several apperance changes:
- the married name field of a person's details can be
  hidden from the full cards
- A card can show every first name instead of the first one only. A field in
the settings allow to change the way it is rendered for persons with a lot / long
first names.
- The cards can show the first names before the last name, as chosen in the
  settings.
- **Is alive**: a new tick beside the death in the full card, off by default.
  A person without a death date is complete only when ticked as alive. The tick
  is hidden for persons older than 120 (a setting, on by default), and a new 
  warning flags those ticked as alive. The statistics count them too.
- **Opening another tree** while one is open shows the texts of its cards at
  once, instead of empty cards until the window was resized.
- **Strict completion** (settings, off by default): a card gets its complete
  check only when its birth, death and marriage dates are exact (a day, a
  month and a year). The incomplete cards of the statistics follow it too.
- **Ages of parents** (settings): any age is accepted, as long as the youngest
  is below the oldest, and a message says why the ages typed are not used.
- **Duplicate events warning** (can be turned off in the settings): two
  events of the same type, with the same date and the same persons, are each
  flagged in the life of the full card, with buttons to delete that copy or
  to merge the others into it.
- **Add parent**: the new parent starts as a man with the child's last name
  (a woman, without it, from the mother's slot or when the father is already
  there). Changing the sex to female clears the child's name, unless another
  name was typed.
- **New person from an event**: the search adding a person to an event offers
  "New person…", which creates an outside person and adds them to the event,
  as for the partner of a marriage.
- **Notes**: a new page of the navigation bar keeps notes about the tree,
  written in Markdown.
- **Family tree page rework**: reorganised the differents buttons and tools of
the family tree and move them to harmonize the interface. Fit to screen is now
an icon.
- **Timeline**: its toolbar is replaced by a Filters box at the top right,
  where each filter shows its value (for example "3 hidden") and opens its
  list, above the note on exact dates.
- **Relationship calculator**: center the content of the page.
- **Navigation bar**: each page has an icon beside its name, The button at the
  left of the menu bar now reduces the bar to its icons instead of hiding it.
- **Notifications** are shown at the bottom centre of the page instead of the
  bottom right.
- **Dialogs** close with the × at their top right, Escape or a click outside
  them; their Close and Cancel buttons are gone. The form of a new person
  closes with its × or Escape only, so that a stray click does not lose what
  was typed.
- **Parents**: the full card lists each parent with Replace, which opens a
  search of the person taking their place, and ×, which removes them. Only
  that person changes: their brothers and sisters keep their parents.
- **First names** can now be seperated by a comma.
- **Professions** are always saved in lowercase.
- **Dates**: the qualifier of a date (about, before, after, between) can be
  chosen before the date is typed, instead of going back to "exact".

## 0.2.0

This update contains several utilities that was missing from the first
release.

- **Dates**: a date typed in full that does not exist, such as 36/18/1998,
  is pointed out while it is typed. A date that cannot be saved now stays in
  its field with its error when another field is edited, instead of being
  lost.
- **Data warnings**: an event within a month after the death (a burial...)
  is no longer flagged.
- **Statistics**: each import warning of the list can be dismissed with its
  "×".
- **Settings**: a Warnings section turns each kind of data warning on or
  off, or all of them at once; the ages of parents are part of it.
- **Family tree**: a "Previous person" button next to "Root person" selects
  again the persons selected before, one after the other.
- **New child**: a new child takes their father's last name by default.
- **Cards**: the cards of the family tree, the fan chart and the outside
  persons show the last name with the first of the first names only.
- **Professions**: a person can have several professions, typed separated by
  commas. They are counted one by one in the statistics and exported as one
  GEDCOM `OCCU` each.
- **Undo while typing**: in a full card or a person form, Ctrl+Z and Ctrl+Y
  undo and redo what was typed in a field before it is saved, in steps
  separated by pauses. Once the field shows its saved text again, they undo
  and redo the changes of the tree as before. Ctrl+Z no longer undoes an
  earlier change while a field is being typed.

## 0.1.0

The first beta of Geneiced, for Windows 10 and 11 (64-bit), in English and
French.

- **Family tree**: summary and full cards, Sosa-Stradonitz numbers, repeated
  ancestors, search, a generation limit, the selected person's partners and
  children, and their close relatives (siblings, uncles and aunts).
- **Fan chart**: the selected person at the centre of a circle, their
  ancestors in rings around them.
- **Editing**: names, sex, nobility, profession, picture, birth, death and
  other events with dates, places, descriptions and sources, the other
  persons of an event, events shared by several persons, civil and
  religious marriages, notes; adding parents, children and spouses;
  deleting and merging persons; undo and redo.
- **Outside persons**: persons known to be related to the family, but not
  yet how.
- **Data checks**: data warnings, suspected duplicates and incomplete cards.
- **Timeline** of the events with an exact date, filtered by type and by
  person.
- **Statistics** and **relationship calculator**.
- **GEDCOM 7 export**, and GEDZIP with the profile pictures.
- **Heredis import** of Heredis 20.2 files (`.heredis`), with a report of
  what was left out.
- **Updates**: Geneiced tells when a newer version is published; this check
  can be turned off in the settings.
