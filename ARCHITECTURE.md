# Geneiced

Geneiced is a genealogy application focused on simplicity, offline use and ease of use. It is professional-grade software that must be stable, fully tested and deployable in the real world. No hacks, no shortcuts.

This file is the source of truth for requirements. Decisions taken during implementation, and progress, are recorded in [CLAUDE.md](CLAUDE.md).

# Working rules

- IMPORTANT: do not look outside the working directory, and do not use other code on this computer as a reference.
- Do things properly: this is production-grade software, not a hack project.
- Commit and push to the `dev` branch. IMPORTANT: review the code before committing, and make sure every change follows the code style, meets production-grade quality standards, and is covered by passing unit tests where relevant. The branching workflow will be detailed after v1.
- The project is in constant evolution: keep room for evolution in the code architecture.
- When this file does not answer a question, ask instead of guessing, then record the answer in the "Decisions" section of CLAUDE.md. Known gaps are listed under [Open questions](#open-questions).

# Tech stack

- Rust, latest stable release.
- iced 0.14, GPU renderer only (no CPU rendering fallback in v1).
- SQLite for storage.
- `thiserror` for error types. `anyhow` is not used.
- `tracing` for logging.
- Platforms: Windows is required, Linux is nice to have (only Windows is released for now). Windows releases come with an installer. No automatic updates: the application only tells the user that a new version exists (see [Distribution](#distribution)).
- Offline: the application never accesses the network, except for the update check: at start-up, which can be turned off, or when asked from the Help menu (see [Update check](#update-check)).

# Scope

## v1 milestones, in order

1. **Foundations**: Cargo workspace, data model, SQLite storage with migrations and autosave, application shell (menu bar, navigation bar, start-up flow, settings, notifications), English and French localisation.
2. **Family tree view**: layout, summary and full cards, panning and zooming, Sosa-Stradonitz numbering, search.
3. **Editing**: add, edit and delete persons, events, places, sources and pictures; undo/redo; keyboard shortcuts; data warnings; suspected duplicates.
4. **Timeline**.
5. **Fan chart**.
6. **Statistics and relationship calculator**.
7. **GEDCOM 7 export**.

After v1: **Heredis import** of `.heredis` databases of schema 713 (Heredis PC 20.2); see [Import](#import). Its format, as far as it is known, is described in `docs/heredis-format.md`.

## Out of scope for v1

- Graph view (V2): a free-floating network showing the relations of all persons, in another visual view. The network is not built with an animation. Deferred because of its algorithmic complexity.
- Minimap of the tree (V2).
- Export as PDF or image, and reports (V2).
- A browsable list of the undo history (maybe V2).
- Online map (maybe V2; the offline requirement will be reviewed then).
- When deleting a person, re-attaching the persons linked to them to someone else instead of deleting their ancestors (V2).
- GEDCOM 7 import.
- Heredis import of `.hmwsav` archives (the `.heredis` file, its backup and the media), once a sample has been examined, and of other Heredis versions.

# Glossary

- **Tree**: one family tree, like a project. The library holds several trees.
- **Root person**: the person a tree is built from (Sosa number 1). Created together with the tree; another person of the family tree can take their place later (see [Changing the root person](#changing-the-root-person)).
- **Family**: a couple of parents, each possibly unknown, and their children, who are full siblings.
- **Person of the family tree**: a person connected to the root person through parent and child links, whatever the number of steps up and down (ancestors, their other children, descendants, the other parents of children...).
- **Outside person**: a person known to be related to the family, but not yet how: no parent or child link connects them to the root person. Giving them a parent or a child who is in the family tree makes them join it.
- **Siblings**: the other children of a person's family (full siblings), and the children of their parents' other families (half-siblings).
- **Selected person**: the person the tree view and fan chart are currently displayed from. It changes as the user navigates.
- **Repeated node**: an ancestor drawn more than once in the tree view, because they are reachable through several lines (pedigree collapse).
- **Suspected duplicate**: two person records that may describe the same real person.

# Data model

## Person

- Last name: exactly one (the birth name, also called maiden name).
- First names: one or more, ordered.
- Married name: optional, at most one.
- Nicknames: zero or more.
- Sex: male, female or unknown. Displayed as H / F / Inconnu in French and M / F / Unknown in English.
- Professions: free texts, typed in one field separated by commas.
- Nobility: whether the person is noble, and then their title of nobility (free text, possibly unknown).
- Profile picture: optional. See [Pictures](#pictures).
- Notes: plain text.
- Birth, baptism, death and other facts are stored as [events](#events).

## Relationships

- A tree holds the root person, the persons of the family tree and the outside persons.
- Families: each person is a child of at most one family. A family has at most two parents, of any sex, each possibly unknown; two parents of the same sex are allowed. Its children are full siblings: a parent added to a family is a parent of all its children. Half-siblings are children of two families sharing one parent. A couple has a single family.
- Each parent occupies one of the two slots of the family, which drive the tree layout and Sosa numbering. For a child with Sosa number n:
  - the first slot is drawn on the father's side and gets Sosa number 2n;
  - the second slot is drawn on the mother's side and gets Sosa number 2n + 1.
- Slot assignment: a male parent takes the first slot and a female parent the second, when that slot is free. Otherwise (same sex as the other parent, or unknown sex), the parent takes the slot still available, the first one if both are free.
- If a parent's sex changes later and the slot matching the new sex is free, the parent moves to it.
- In a couple of parents made of a man and a woman, the man is always in the first slot (drawn on the left). Any edit that would leave the woman in the first slot (a sex change, a new parent, a merge) swaps the two parents in the same action.
- Couples: the two parents of a family are linked as a couple.
- Partners: a person's partners are the other parents of their children and the partners of their marriages. A person can have several marriages, with the same partner (a civil and a religious ceremony) or with different partners. A spouse with no child in common is linked to the person by the marriage only: unless other links connect them to the root person, they are an outside person.
- Divorces are recorded only as custom events: shared with the other spouse by linking them to the event (see Events), or with the other spouse described in the event's text or listed among its other persons.
- A person can never be their own ancestor. Any edit that would create such a cycle (for example copying a person's own descendant as their parent, or merging a person with one of their ancestors) is refused, not just warned about, because the tree could not be drawn.

## Events

- Built-in types: birth, baptism, marriage, death.
- Users can create custom event types (a name chosen by the user) for any other event. Custom types are reusable within the tree.
- Fields: type, date, place, description (free text), source (free text).
- A person has at most one birth and one death event.
- An event is about one person (birth, death), one or two for a marriage (the partners), or one or more for a baptism or a custom event (the person it was created from and the persons linked to it): it is part of their life. Such an event is stored once: editing it from the card of any of its persons updates it for all of them, and deleting it deletes it for all of them.
- A marriage can say whether it was civil or religious, when this is known.
- Any event can also list other persons, of any kind (persons of the family tree or outside persons): those who were present, such as witnesses, godparents or a declarant. Their role is not recorded. The event is not part of their life: it is not shown on their own card.
- The other persons of a baptism or a custom event can be linked to it, any number of them: the event is then shared with them and part of their life too (for example a divorce shared by the two spouses, a baptism shared by twins, a census by a household). A linked person can be unlinked, becoming one of its other persons again, or removed from the event. Changing the type of an event keeps the persons the new type allows (the first ones), the others becoming its other persons.

## Dates

- Exact dates: day, month and year.
- Vague dates: month and year only, year only, qualified ("about", "before", "after"), ranges ("between X and Y"), and unknown.
- Gregorian calendar only in v1.
- Unknown dates are displayed as "Unknown" ("Inconnu" in French).
- Dates are displayed in the format of the selected language.
- Vague dates must still be sortable in event lists.
- A date typed in full that does not exist (for example 36/18/1998) is pointed out while it is typed. A date that cannot be saved stays in its field with its error until it is corrected, even when other fields are edited; if the card closes first, the user is told it was not saved.

## Places

- Places are reusable records shared across the events of a tree: when entering a place, the user picks an existing one or creates a new one.
- An event can also use a free-text place instead, for one-off places that are not worth a record (for example "at sea").

## Sources

- A source belongs to an event and is a single free-text field. The user decides how precise it is.

## Pictures

- Pictures are used only as profile pictures, at most one per person.
- When chosen, the image file is copied into the tree's storage; the original file is never referenced again.
- At least PNG and JPEG are supported.
- A person without a picture is shown with a default picture that depends on their sex.

## Data quality

- Impossible or suspicious data is flagged with a warning but never blocked (except cycles, see [Relationships](#relationships)). Initial checks:
  - death before birth;
  - an event dated before birth, or more than a month after death (events close to the death, such as a burial, are expected);
  - a parent born after their child;
  - a parent younger than 10 or older than 80 at the birth of their child (both ages can be changed in the settings);
  - a parent who died more than a year before the birth of their child.
- The checks between a parent and a child flag both of them. Vague dates are flagged only when the data cannot be right.
- Each of these checks can be turned off in the settings; all are on by default. Import warnings cannot be turned off: each is dismissed on its own.
- Warnings show as an icon on the summary card, with details in the full card.
- Suspected duplicates are highlighted, and the user decides what to do with them (for example merge them, or mark them as distinct persons).
- Two persons are suspected duplicates when they have the same first names, the same last name, the same birth date and the same death date.

# Storage

- One library per user, in the operating system's per-user data directory.
- Each tree is one SQLite database file, plus a folder holding that tree's pictures.
- The database schema is versioned. Migrations run automatically when a tree is opened and must never lose data.
- Autosave: every change is written immediately, inside a transaction. A crash must never corrupt a tree. Ctrl+S forces any pending write to be flushed.
- Names are indexed so that search stays fast on large trees (see [Search](#search)).
- The library remembers the last opened tree.
- No specific privacy handling (no encryption, no GDPR-specific features): the data stays on the user's computer, and securing it is the user's responsibility.

# Application shell

## Start-up

- First start: a screen with a "Create a new tree" button. Creating a tree asks for its name and creates its root person.
- Later starts: the last edited tree opens directly.

## Menu bar

A compact menu bar at the top of the window, like the one in VS Code. Each menu's entries are grouped by kind, the groups separated by a line; an entry that cannot be used now is shown greyed out. While a menu is open, pointing at another menu's button opens that one instead. The entries do not show keyboard shortcuts yet (the menus are ready for them).

The **File** menu:

- New tree; Open… (lists the trees of the library); Open recent, whose arrow opens a submenu (on hover or click) with the trees opened last, at most 10, most recent first. The open tree, and trees deleted or unreadable since, are left out; the entry is greyed out when no other tree is listed. The list is kept in the library.
- Save, which writes any pending change at once, like Ctrl+S (autosave makes it rarely needed; it will matter if autosave can be turned off one day); Save as…, which saves a copy of the open tree, with its pictures, in the library under a new name (the tree's name followed by "(copy)" by default), then opens the copy; the tree as it was stays unchanged.
- Export… and Import…, which open the [export](#export) and [import](#import) dialogs. Export needs an open tree.
- Settings…, which opens the [settings](#settings) dialog.
- Quit, which closes Geneiced like closing its window.

The **Edit** menu:

- Undo and Redo, like Ctrl+Z and Ctrl+Y.
- Cut, Copy and Paste, on text for now (persons later): they act on the field being typed, which keeps its focus and selection while the menu is used, and Copy also on a selected data text. They are greyed out when there is nothing to act on.
- Find, which puts the cursor in the search of the family tree page (shown first if another page was), or in the search of the outside persons in their section. A complete search tool will replace it.
- Change the root person… (see [Changing the root person](#changing-the-root-person)).

The **Tools** menu:

- Republican calendar converter and Julian calendar converter (see [Calendar converters](#calendar-converters)).

The **Help** menu:

- Check for updates (see [Update check](#update-check)).
- About Geneiced (see [About](#about)).

Choosing an entry that leaves the field being typed (a dialog, another tree, Find, a converter) saves the field first.

## Calendar converters

- The Tools menu opens a converter in a band at the top of the page, the controls floating over the page staying under it. It stays open on every page until its "×" or Escape (once the page has nothing else open to close).
- A converter has two sides: the republican or Julian date, and the Gregorian date. Both can be edited, and each follows the other at once: there is no button to press. A date that is incomplete, impossible or without equivalent clears the other side and says why.
- In the republican converter, the republican date is chosen in a day list, a month list (Vendémiaire to Fructidor, then the complementary days) and a year list (I to XIV). A Gregorian date outside these years leaves the lists blank and says which dates can be converted.
- Julian and Gregorian dates are typed `DD/MM/YYYY` and written so when converted (for example 07/11/1917), so that they can be copied as they are.

## Changing the root person

- "Change the root person…" in the Edit menu opens a dialog. It is available when a tree is open, but not while a dialog of the family tree page (a person form, a deletion) is open.
- The dialog shows the current root person, says what the root person is used for, and offers a search of the new root person among the persons of the family tree: outside persons and the current root person are not offered. The selected person is proposed when they can be chosen.
- Before anything changes, the dialog says how many persons will leave the family tree and become outside persons, and that the change cannot be undone: it clears the undo history.
- The persons of the family tree are those linked to the root person (see [Glossary](#glossary)), so a new root person chosen among them is linked to the same persons and nobody leaves today. Who leaves is still computed and reported, so that the feature keeps working if the rule of who belongs to the family tree changes.
- After the change, the new root person becomes the selected person and the family tree page shows them. Everything counted from the root person follows them: Sosa numbers, the generations of the statistics and the order of the cards to complete, deletions (what is cut off from the root person), the root person who cannot be deleted and keeps their record in a merge, and the first record of the GEDCOM export.
- A summary then says who the root person is and how many persons left the family tree. When some did, "Show the list" lists them by name; a name opens their card in the outside persons section.

## Navigation bar

A navigation bar on the left side, opened with a hamburger icon (as in most web apps), with these entries:

- Family tree.
- Outside persons.
- Timeline.
- Statistics.
- Relationship calculator.

They need an open tree. Settings, exports and imports are dialogs opened from the File menu.

## Settings

A dialog opened from the File menu, available whether or not a tree is open. Every change is applied and saved at once.

- Language: English or French.
- Theme: light or dark. Defaults to the operating system's theme when it can be detected, otherwise light.
- Cards: show the married name field in the full card and the person form (ticked by default; a married name already recorded is kept when hidden), and show every first name on the summary cards (unticked by default: the first one only). While every first name is shown, a choice says how those too long for one line fit: a taller card (the default) or a smaller text.
- Undo history size (default 20).
- Warnings: a tick per kind of data warning (see [Data quality](#data-quality)), all ticked by default, with buttons ticking or unticking them all, then the ages of parents: the youngest (default 10) and oldest (default 80) ages a parent is expected to have at the birth of their child.
- Updates: check for a new version when Geneiced starts (on by default; see [Update check](#update-check)).

## Notifications

- Short, non-blocking notifications that disappear on their own, used for example after an undo or redo.
- The notification of a new version is the exception: it stays until it is closed (see [Update check](#update-check)).
- They are stacked at the bottom centre of the page area (right of the navigation bar when it is shown), the notification of a new version above the others, the newest at the bottom.

## Dialogs

- Dialogs float over the dimmed window. They close with a × at their top right, with Escape, or with a click outside them; they have no Close or Cancel button, only their action button when they have one (Export, Import, Save, Delete...).
- The form of a new person (add parent, add child, outside person, spouse) closes with its × or Escape only, never with a click outside, so that a stray click does not lose what was typed.

# Family tree page

The most important page of the application. It offers several views of the tree: the tree view (default) and the fan chart, chosen with two icon buttons, named by their tooltips. The graph view comes in V2.

## Controls

The page has no toolbar: the tree view and the fan chart take all its space, and their controls float over them.

- The search bar floats at the top centre, (see [Search](#search)), its results under it.
- At the bottom left, one box holds the settings of the chart: the "Close relatives" tick, the number of generations and the person selection buttons (the "Root person" and "Previous person"). When the tree is too large to show completely, a note above the settings says how many generations are shown.
- At the bottom right, icon buttons named by their tooltips: the tree view and the fan chart (the active one filled), then Fit to screen.
- Fitting the tree or the fan to the screen keeps it under the search bar. A full card opens over the controls at the bottom, but stays under the search bar.

## Tree view

- Shows the selected person, all their ancestors, and a single generation of descendants: their children.
- The selected person's partner (the other parent of the child shown below them) is shown next to them. The partner's own ancestors are not shown until the partner becomes the selected person.
- A "Close relatives" tick (see [Controls](#controls)), saved per tree, shows the selected person's close relatives:
  - their full and half siblings beside them, in birth order, with the partners on the outside;
  - their uncles and aunts (the full and half siblings of their parents) beside the parents: those of the parent in the first slot on that parent's left, those of the parent in the second slot on that parent's right, in birth order.
  Only the selected person's close relatives are shown, never those of other ancestors; the partners and children of a sibling, an uncle or an aunt appear when that person is selected. The selected person's children are always shown, ticked or not.
- Outside persons are never drawn on the family tree.
- By default there is no limit on the number of ancestor generations. An option sets a maximum number of generations, mainly for performance on large trees.
- When a tree opens, the selected person is the root person.
- Repeated nodes: an ancestor reachable through several lines is drawn at each place. A button on their card jumps between all occurrences of that person in the tree. Repeated nodes appear when Add parent copies an existing person (see [Editing](#editing)), or when the user merges two suspected duplicates.
- Sosa-Stradonitz numbers are computed from the root person (root = 1; for person n, the parent in the first slot is 2n and the parent in the second slot is 2n + 1) and shown on every card. A repeated ancestor has one Sosa number per occurrence.

## Summary card

Each person in the tree is shown as a summary card with:

- name: the last name, then the first of the first names, or all of them separated by spaces when the settings ask for it; the settings can also put the first names first, the last name on the line under them. All the first names are never cut: as chosen in the settings, they wrap onto as many lines as needed and the card grows taller, or they get a smaller font until they fit on one line;
- the title of nobility, when known, on a small muted line under the first names;
- picture (the person's own, or the default picture for their sex);
- birth date and death date ("Unknown" when missing);
- sex, shown by a coloured border: blue for male, pink for female, neutral for unknown;
- Sosa number;
- a warning icon when the person has data warnings;
- a small check when the card is complete (see [Statistics page](#statistics-page)).

## Full card

- Hovering a summary card opens the person's full card after a short delay; clicking it opens the full card at once. The full card stays open while the pointer is over it, so its links can be clicked. Escape closes it.
- The full card is also where a person is edited: its fields can be modified directly, with no separate edit mode. Once the user starts editing, the card stays open until Escape or a click outside it, even if the pointer leaves it.
- A change is saved when the field loses focus or Enter is pressed. Each saved change is one undoable action. Until then, Ctrl+Z and Ctrl+Y undo and redo the typing in the field (see [Undo and redo](#undo-and-redo)).
- Contents:
  - the name, the title of nobility and the sex in the header, with the profile picture (the person's own or the default);
  - data warnings, if any;
  - all names, in this order: last name, married name (unless the settings hide it) and sex, first names, nicknames; then the profession, and a "Noble" tick that shows the title field;
  - the birth, the other events and the death in chronological order: the birth first, then the events by date (undated ones last), then the death, then events dated after the death (such as a burial). Each event has its type, date, place, other persons, description and source; the description and source may hold several lines, their fields growing with their text; the list adding an event comes after them;
  - the other persons of an event are a list of names, each a link to the person (as for the relationships below) with a button removing them from the event. A small "+ Add a person" link under the list opens a search of every person in its place; choosing a person (Enter or a click) adds them and the search closes again, as it does when it is left or on Escape. Without other persons, the event only shows the link;
  - the other persons of a baptism or a custom event also have a link button, next to the button removing them, which shares the event with them. The persons it is shared with, besides the person of the card, are listed above the other persons, under "Shared with": each a link to the person, with an unlink button (back among the other persons) and a button removing them from the event;
  - a marriage also has its partner and its ceremony (not specified, civil or religious). A new marriage is shared at once with the person's latest partner (the one with the most recent dated common child or marriage, else the one recorded last), so that it appears on both cards. The partner is a link to them, with a button removing them; without a partner, a "+ Choose the partner" link opens a search of every person, the known partners first, ending with a "New person…" entry that opens the person form (the new spouse and the marriage are one undoable action);
  - notes;
  - relationships: parents, siblings, children and partners. Clicking one makes that person the selected person and centres the tree on them (for an outside person, shows their card in the outside persons section).

## Navigation

- Click and hold to move the tree in every direction. The arrow keys also move it.
- The mouse wheel zooms. The zoom range will be tuned during development.
- Panning and zooming are smooth (animated).
- Double-clicking a person makes them the selected person and centres the tree on them, with an animated move.
- A fit-to-screen button is nice to have.

## Editing

- Right-clicking a person opens a context menu with:
  - Add parent (also Ctrl+N on the selected person);
  - Add child: the same form; the other parent is one of the person's partners (spouses without children included) or unknown. A child with an unknown other parent joins the person's family with an unknown partner. Adding a sibling is adding a child to a parent;
  - Delete.
- Right-clicking the background of the tree view (not a person) opens a context menu with "Add an outside person", which opens the [outside persons section](#outside-persons-section) with the new person form.
- Adding a parent opens a form inside a card that floats over the family tree.
  - The form does not ask for a slot: it follows from the sex entered (see [Relationships](#relationships)).
  - When the person already has one parent, the sex field is pre-filled with the opposite sex. The user can change it.
  - The new parent is also the parent of the person's full siblings; the form says so.
  - The menu entry is disabled when both parents already exist.
- Instead of entering a new person, the form can copy an existing person of the tree, chosen with the search. The form is filled with a full copy of that person, whose fields cannot be edited. The form is then saved automatically, and the copy is merged with the original: the existing person becomes the parent and appears in the tree as a [repeated node](#tree-view).
- Adding a parent, including the automatic merge, is one undoable action.
- Existing persons are edited directly in their full card (see [Full card](#full-card)).
- Deleting a person of the family tree deletes them and everyone the deletion cuts off from the root person: their ancestors not linked to the root person through another line (see [Repeated nodes](#tree-view)), and the siblings, partners or descendants hanging only from them. Nobody silently becomes an outside person. Deleting an outside person deletes only them.
  - The deleted persons leave their events, as partners or other persons; an event left without the person it is about is deleted.
  - A confirmation first shows how many persons will be deleted.
  - The root person cannot be deleted.
  - The whole deletion is one undoable action.
- Every edit can be undone (see [Undo and redo](#undo-and-redo)).

## Search

- A search bar floating at the top of the family tree page focuses the tree on a person. It lists the persons of the family tree only.
- Matches first names, last name (maiden name) and married name.
- Partial matches. Case and accents are ignored (`e` matches `é`). No spelling variants.
- Each result shows the person's name and birth date, to tell apart persons with the same name.
- Choosing a result makes that person the selected person and centres the tree on them.
- Target: results in under 250 ms. This is a soft target that may be revised during development.

## Fan chart

- Shows the ancestors of the selected person only, as a fan (never their siblings).
- The number of generations is configurable.
- Cells show the texts of the summary cards that fit them (last name, first name, title of nobility, years).
- Same hover and click behaviour as the tree view.

# Outside persons section

- An entry of the navigation bar. A gallery of the outside persons as cards drawn like the summary cards of the tree (picture, name, dates).
- Its controls float over the gallery: the search field, a "New person" button, opening the same form as Add parent. A full card stays under the search field.
- Pointing at an outside person or clicking them opens their full card over the gallery, beside their card, with the same behaviour as on the family tree: the same editable card, with the usual notes to describe how they may be related.
- Right-clicking an outside person offers Add parent, Add child and Delete. Choosing a person of the family tree as their parent or child makes them join the family tree (a notification says so), and they leave this section.
- A link to an outside person from another page (timeline, relationship calculator...) opens their card in this section.

# Timeline page

- Shows the events of the whole tree on a time axis.
- Only events with an exact date (day, month and year) are placed. Events with a vague or unknown date are not shown.
- Events are filtered by type: the user chooses which event types (built-in and custom) are shown.
- The timeline moves like the tree: click and hold to pan. A fit-to-screen option shows the whole range.
- A person filter shows only the events of the chosen persons (chosen like the other persons of an event, "+ Add a person" opening a search of every person); an "All related events" tick adds the events where they are listed as other persons. It is not saved.
- An "Include outside persons" filter, saved per tree, shows or hides the events of outside persons (those whose persons, other persons aside, are all outside persons).
- Hovering an event shows a card, after a short delay; clicking it shows the card at once. The card links to the family tree page, centred on the person concerned, and lists the other persons of the event, also as links (for an outside person, to their card in the outside persons section).

# Statistics page

- Shows statistics about the persons of the family tree, and the number of outside persons. The list of figures is in CLAUDE.md.
- Counts the complete and incomplete cards (missing names, sex, birth or death date, or the date of a marriage) and lists the incomplete ones on request, closest to the root person first, each saying what is missing; clicking one shows the person in the family tree.

# Relationship calculator page

- The user picks two persons (using the same search as the family tree page, outside persons included).
- The page shows how they are related (for example "second cousin"), in the selected language, and the chain of persons that links them; for an outside person, that no relationship is known. A marriage without a child links the spouses and their in-laws too: a father's second wife who had no child with him is a stepmother.

# Export

- A dialog opened from the File menu when a tree is open: it says what the export holds, offers the formats and asks for the destination. An export in progress goes on when the dialog is closed.
- Exports the whole tree to GEDCOM 7, outside persons included. There is no filtering, including of living persons.
- Exporting as GEDZIP (GEDCOM 7 and the pictures in a single zip file) is nice to have if easy, but not mandatory.
- Each family is exported as a GEDCOM family: the parent in the first slot as `HUSB` and the parent in the second slot as `WIFE`, whatever their sex.
- The other persons of an event are exported as associations of the event (`ASSO` with `ROLE OTHER`).
- A baptism or a custom event shared by several persons is written in the record of each of them, the others of them listed as associations of the event (`ASSO` with `ROLE OTHER`), before its other persons.
- A civil or religious marriage is a `MARR` with `TYPE Civil` or `TYPE Religious`.

# Import

- A dialog opened from the File menu, whether or not a tree is open. An import in progress goes on when it is closed.
- Creates a new tree from a Heredis file (`.heredis`, Heredis PC 20.2, database version 713); other files and versions are refused with the reason. An import never merges into an open tree: the new tree opens as "Open tree" would open it.
- The dialog says that only Heredis 20.2 files can be imported for now, that the Heredis file is not modified and a copy of it is kept with the new tree beside an import report, and that every changed value gets an import warning.
- "Choose a file…" opens the system's open dialog; the chosen file is checked, then the name of the new tree is proposed (the file's name without its extension) and can be changed before Import.
- The root person is Heredis' root person (de cujus). Heredis types other than births, baptisms, deaths and marriages become custom types with their French names; the fields Geneiced has no place for, and the roles of the persons linked to an event, become labelled lines of the event's description, in the language of the application.
- Dates are converted to the Gregorian calendar (Julian dates with a day, French republican dates) or to the closest kind of date (calculated, estimated and interpreted dates, periods). A date that cannot be read is left unknown.
- Every value the import could not read or had to change gets an **import warning**, kept with the tree with the original value: it shows like the data warnings (the orange badge on the card, a line in the warning box of the full card) and goes away when the value is changed, when its record is deleted, or with its Dismiss button (undoable). The statistics page lists all of them, closest to the root person first, each name opening the person and each warning ending with a "×" that dismisses it (undoable).
- Nothing is lost: a copy of the Heredis file and a plain-text report are kept in the tree's folder. The report, written in the language of the application, lists the values changed or not understood and everything not imported, by person, then the details of places and the rest. It is a snapshot: it does not follow later edits.
- After the import, a summary dialog gives the number of persons of the family tree and of outside persons, events, places, pictures, import warnings and things not imported, with "Open the report", which opens the report with the system's default application.

# Undo and redo

- Every change goes through a single command layer, so that every edit can be undone (except the actions on the whole tree below).
- One edit is one action (for example, saving the add-parent form, changing a field in a full card, or deleting a person with their ancestors).
- Before a field of a full card or of the person form is saved, Ctrl+Z and Ctrl+Y undo and redo the typing in it, step by step, in memory only (nothing is saved, no notification). A step is the typing done without a pause of one second, so a line typed quickly is undone at once; deleting after typing (or typing after deleting), editing elsewhere in the text, a new line, a paste, a cut or a change of a date's qualifier also start a step. The cursor goes back to where the step was made.
- The typing in progress is the newest part of the history: once the field shows its saved text again, Ctrl+Z undoes the changes of the tree (still not while the person form is open). While the field holds typing with nothing left to redo, Ctrl+Y does nothing.
- Each undo or redo shows a notification summarising what changed, for example "Undo: description update".
- The history size defaults to 20 actions and can be changed in Settings.
- The history is kept in memory only. It is cleared when the application closes or when another tree is opened.
- Imports are not undoable: an import creates a new tree, and leaves the open one as it was.
- Changing the root person is not undoable either, and it clears the history: its actions were made around the former root person.

# Keyboard shortcuts

| Shortcut | Action |
| --- | --- |
| Ctrl+Z | Undo (in a field being typed, its typing first) |
| Ctrl+Y | Redo (in a field being typed, its typing first) |
| Ctrl+N | Add a parent to the selected person |
| Arrow keys | Move the tree |
| Ctrl+S | Force a save |
| Escape | Close the open menu, dialog or card (for example a person's full card), then the calendar converter |
| Tab | Move the focus to the next field of a form or card (for example from "first name" to "last name") |
| Shift+Tab | Move the focus to the previous field |
| Ctrl+C | Copy the selected text |

The entries of the menu bar have no shortcuts yet (Ctrl+Q to quit, Ctrl+F to find...): they will come with the work on shortcuts.

Texts showing data (names, titles, dates, places, descriptions, sources, relationship sentences, ranked names...) can be selected with the pointer: drag to select, double-click for a word, triple-click for the whole text.

# Localisation

- The interface is available in English and French. All user-facing text is translatable; none is hard-coded.
- Dates are formatted according to the selected language.

# Performance

- Family trees can quickly become huge. Store person data efficiently, while keeping it searchable.
- 60 fps while using the application, including panning and zooming.
- Adding a person to the tree feels instant, with no visible loading.
- A delay is acceptable when rendering a huge tree.
- Search: see [Search](#search).

# Design

- Sober but trendy.
- Light and dark themes, chosen in [Settings](#settings).
- The only animations are smooth panning and zooming.
- Male and female summary cards have a blue or pink border (see [Summary card](#summary-card)). These two colours are not part of the palette below.
- Text and background colour pairs meet WCAG AA contrast (4.5:1).

## Palette

Reference image: [docs/palette.png](docs/palette.png). Each colour has eight shades, numbered from 1 (darkest) to 8 (lightest).

| Shade | Primary | Neutral | UICP |
| --- | --- | --- | --- |
| Base | `#00D46F` | `#484848` | `#F9C688` |
| 1 | `#000900` | `#030303` | `#0E0000` |
| 2 | `#002600` | `#171717` | `#2E0A00` |
| 3 | `#004300` | `#2F2F2F` | `#4D2100` |
| 4 | `#006A00` | `#505050` | `#754200` |
| 5 | `#009508` | `#777777` | `#A06929` |
| 6 | `#00BD46` | `#9D9D9D` | `#C89055` |
| 7 | `#58E273` | `#C1C1C1` | `#EBB57E` |
| 8 | `#84FD97` | `#DEDEDE` | `#FFD3A0` |

Use of each colour:

- **Neutral** (grey): backgrounds, cards, panels, borders and text. The dark theme uses dark shades for surfaces and light shades for text; the light theme does the opposite.
- **Primary** (green): interactive and highlighted elements, such as buttons, links, the keyboard focus, the selected person and search matches.
- **UICP** (orange): things that need attention, such as data warnings, suspected duplicates and repeated-node markers.

# Distribution

## Versions and releases

- The version is the workspace's, in `Cargo.toml`, following semantic versioning. Versions 0.x are betas; 0.1.0 is the first one.
- A release is made by merging into `master` a pull request that raises the version. The CI of a pull request into `master` refuses a version that is not above the one of `master`, has no section in `CHANGELOG.md` or is already released.
- Once merged, a GitHub Actions workflow runs the tests, builds the program and its installer, and publishes a GitHub release with the installer and the release notes. Publishing the release creates the tag `vX.Y.Z` on the commit built, so the tag only exists for a published release: a failed release is retried by running the workflow again. A push to `master` whose version is already released publishes nothing.
- The release notes are the version's section of `CHANGELOG.md`.
- Releases are normal GitHub releases, not pre-releases, so that the update check sees them.
- When the packaging files change on `dev`, or when it is started by hand, the workflow builds and tests the installer without publishing anything, so that packaging is checked before a release. These checks leave the tests to the CI of the pull requests.
- The program and the installer are not code-signed for now: Windows SmartScreen warns on the first run of each new version ("More info", then "Run anyway"), and the release notes and the README say so.
- No checksums file: GitHub shows the SHA-256 of every release file.

## Installer

- Made with Inno Setup (free for non-commercial use), in English and French, following the language of Windows.
- The user chooses to install for themselves only (no administrator rights, in `%LOCALAPPDATA%\Programs\Geneiced`) or for all the users of the computer (administrator rights, in `Program Files`).
- A Start menu shortcut, and a desktop shortcut as an unticked option; Geneiced can be started at the end.
- A new version installs over the previous one, closing Geneiced first if it is running.
- Uninstalling removes the program only: the library (trees, settings, logs) stays.
- The licence and the third-party licences are installed beside the program.
- Windows 10 or later, 64-bit.

## Update check

- When Geneiced starts and the setting is on (the default), it asks GitHub for its latest release: one anonymous HTTPS request to the GitHub API, which sends nothing but the request itself (its user agent names Geneiced and its version). Nothing is downloaded or installed.
- When the latest release is newer than the running version and was not skipped, a notification that stays until it is closed says so, with "Download", which opens the release page in the browser, and "Skip this version", after which that version is not announced again (a later one is).
- When the check fails (no network, GitHub unreachable, no release yet), nothing is shown; the failure is logged.
- "Check for updates" in the Help menu asks at once, whether or not the setting is on, and announces a newer version even if it was skipped. A notification says when Geneiced is up to date, or when the check failed.

## About

- "About Geneiced" in the Help menu shows the name, version and description of the program, its licence (MIT) and copyright, a link to the project page, the third-party licences (the file installed beside the program) and the credits of the icons.

## Third-party licences

- The third-party licences file lists every crate of the shipped program with its licence text. It is generated when a release is built and installed with the program.
- CI checks the licences of every dependency against an allow list, and the dependencies against the RustSec advisories. It also writes the third-party licences file, so that a dependency whose licence cannot be read is found before a release.

## Start-up failures

- Release builds have no console window. When Geneiced cannot start (for example without a graphics card supporting DirectX 12 or Vulkan) or stops on an unexpected error, a message box says so and where the log is.
- The Windows program links the C runtime statically, so it needs no Visual C++ redistributable.

# Engineering

## Workspace

- A single Cargo workspace.
- Logic that does not need a window lives in library crates, so it can be unit-tested; the iced application is a thin layer on top. Planned members:
  - `geneiced-core`: data model, validation, commands and undo history, Sosa numbering, relationship calculation, statistics;
  - `geneiced-storage`: SQLite library, migrations, autosave;
  - `geneiced-layout`: tree, fan chart and timeline layout;
  - `geneiced-gedcom`: GEDCOM 7 export (milestone 7);
  - `geneiced-heredis`: Heredis import;
  - `geneiced-update`: the update check (latest GitHub release, version comparison);
  - `geneiced`: the iced application.

## Code style

- `rustfmt` with default settings.
- `clippy` must pass with no warnings.
- No `unwrap()` or `expect()` on recoverable errors outside tests.
- Doc comments on public items are not required.
- Errors use `thiserror`. `anyhow` is not used.
- Logging uses `tracing`.

## Testing

- Test as much as possible. Every crate that has no UI has unit tests.
- Storage has integration tests (migrations, autosave, crash safety).
- UI tests only if a crate allows simple UI testing (check iced 0.14's own testing support first). Otherwise, UI testing is set aside.
- There is no coverage target.
- Test data is always fictional, never real family data, because the repository is on GitHub.
- A generator of large fictional trees supports performance tests.

## Dependencies

- Every dependency must have a licence compatible with MIT. If a needed dependency is not compatible, raise the question before adding it: the project's licence may be adapted.

## Continuous integration

- GitHub Actions run the build, `rustfmt`, `clippy`, the tests and the dependency checks (licences, advisories, sources) on pull requests, once per pull request: a newer push cancels the run of the previous one. A pull request that changes only Markdown files skips them.
- The release workflow is described in [Versions and releases](#versions-and-releases).

# Open questions

1. **Statistics** (to be answered later): which figures should be shown?
2. **Performance** (to be answered later): what reference tree size should benchmarks use (for example 100,000 persons)?
