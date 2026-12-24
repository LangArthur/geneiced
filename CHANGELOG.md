# Changelog

The changes of each version of Geneiced. A release is made from the section
of its version: its text becomes the notes of the GitHub release.

## 0.3.0

An update mostly focused on the interface, improving its readability.

- **Interface changes**: the interface has been fully redone.
  - **Menus**:
    - The menu bar has been compacted and reorganised into File, Edit, Tools
      and Help menus. Undo and Redo buttons were added to it.
    - Navigation bar: each page has an icon beside its name. The button at the
      left of the menu bar now reduces the bar to its icons instead of hiding
      it.
  - Several dialogs can be closed with the × at their top right, Escape or a
    click outside them.
  - **Export, import and settings** are now dialogs opened from the File menu
    instead of pages of the navigation bar.
  - **Light theme**: full rework of the color palette.
  - **Tree page**: the different buttons and tools of the family tree were
    reorganised and moved to harmonize the interface. It includes the following
    changes:
    - Titles of nobility are shown on the cards, under the first name, and in
      the fan chart cells that have room for them.
    - A new "is alive" tick, to make a person with no death date still
      considered complete.
    - By default a male parent takes the name of his children.
    - It is now possible to edit parents. When an old parent has no remaining
      link to the tree, they will be moved to the Outside persons page, with all
      their ancestors.
    - New person from an event: the search adding a person to an event offers
      "New person…", which creates an outside person and adds them to the event,
      as for the partner of a marriage.
    - New warning for duplicate events.
    - Professions are always saved in lowercase.
  - **Outside persons**: their cards are drawn like those of the family tree,
    with the check of a complete card and the warning badges. Pointing at a card
    or clicking it opens the full card beside it, as in the family tree, and a
    right-click offers Add parent, Add child and Delete. Like the family tree,
    the tools of this page have been reorganized and reworked.
  - **Timeline**: its toolbar is replaced by a Filters box at the top right,
    where each filter shows its value (for example "3 hidden") and opens its
    list, above the note on exact dates.
  - **Cards settings**: several new settings were added to control cards
    appearance:
    - The married name field of a person's details can be hidden from the full
      cards.
    - A card can show every first name instead of the first one only. A field in
      the settings changes how they are shown for persons with many or long
      first names.
    - The cards can show the first names before the last name.
    - Strict completion: a card gets its complete check only when its birth,
      death and marriage dates are exact (a day, a month and a year). The
      incomplete cards of the statistics follow it too.
    - Warnings about parents' ages can now take any value.
- **Notes**: a new page of the navigation bar keeps notes about the tree,
  written in Markdown.
- **GEDCOM import**: Geneiced can now import a tree from a GEDCOM file (`.ged`,
  versions 7 and 5.5) or a GEDZIP archive (`.gdz`). The root person is chosen
  during the import. Dated facts become events, the others go in the notes of
  the person, and a report lists what was not imported.
- **Calendar converters** (Tools menu): republican and Julian dates converted
  to Gregorian dates and back, centred in a band at the top of the page. Both
  sides can be edited, and each follows the other at once. The converter shown
  is ticked in the Tools menu, and choosing it again closes it.
- **Bug fixes**:
  - Opening another tree while one is open now correctly displays its text.
  - A message is now shown when the parents' ages typed in the settings are
    invalid.
  - First names can now be separated by a comma.
  - The qualifier of a date (about, before, after, between) can be chosen before
    the date is typed, instead of going back to "exact".

## 0.2.0

This update contains several utilities that were missing from the first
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
