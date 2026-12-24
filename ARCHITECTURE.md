# Geneiced

Geneiced is a genealogy application focused on simplicity and ease of use. The software remains offline as much as possible. 

This file present the architecture of the software. Everything written in this document should be specific to general architecture, avoiding implementation fact and decisions, unless mandatory for understanding.
The only exception is the scop and engineering section.

# Tech stack

- Rust, latest stable release.
- iced 0.14 with the `wgpu` renderer only and the `smol` executor.
- SQLite for storage.
- `thiserror` for error types.
- `tracing` for logging.
- Platforms: Windows (released, with an installer); Linux builds but is not released.
- Offline: the only network access is the [update check](#update-check).

# Scope

Every v1 page exists, and the GEDCOM and Heredis imports are done. Not done yet:

- Graph view (V2): a free-floating network of the relations of all persons.
- Minimap of the tree, PDF or image export and reports (V2).
- A browsable list of the undo history, an online map (maybe V2).
- When deleting a person, re-attaching the persons linked to them to someone else (V2).
- Heredis `.hmwsav` archives (waiting for a sample) and Heredis versions other than 20.2.
- Keyboard shortcuts for the menu entries.
- Notes: an editor where the Markdown is rendered while it is typed, the syntax hidden outside the line being edited (like Obsidian), replacing the styled source.

# Glossary

- **Tree**: one family tree, like a project. The library holds several trees.
- **Root person**: the person a tree is built from (Sosa number 1), created with the tree.
- **Family**: a couple of parents, each possibly unknown, and their children, who are full siblings.
- **Person of the family tree**: a person connected to the root person through parent and child links, whatever the number of steps up and down.
- **Outside person**: a person known to be related to the family, but not yet how: no parent or child link connects them to the root person.
- **Siblings**: the other children of a person's family (full siblings), and the children of their parents' other families (half-siblings).
- **Selected person**: the person the tree view and fan chart are displayed from.
- **Repeated node**: an ancestor drawn more than once, because they are reachable through several lines (pedigree collapse).
- **Suspected duplicate**: two person records that may describe the same real person.
- **Note**: a Markdown text the user keeps about the tree while researching, sorted with tags.

# Data model

## Person

- Last name (birth name), first names (ordered), married name, nicknames: all may be empty.
- Sex: male, female or unknown.
- Professions.
- Nobility: whether the person is noble, and then their title of nobility.
- Alive: ticked by the user. 
- Profile picture, notes. Birth, baptism, death and other facts are [events](#events).

## Relationships

- Families: each person is a child of at most one family, which has two parent slots (each parent possibly unknown, any sex). A parent added to a family is a parent of all its children. A couple of the same two known parents has a single family; families with one known parent are never merged. A family is removed once it has neither a child with a known parent nor several children (`is_useful`).
- Slots drive the layout and Sosa numbers: for a child n, the first slot is 2n (drawn on the left), the second 2n + 1. A male parent takes the first slot and a female the second when free, otherwise the free one. A parent whose sex changes moves to the matching slot when it is free.
- Man on the left: in a couple of a man and a woman, the man is always in the first slot; an edit that would break it (sex change, new parent, merge) swaps them in the same action (`couple_order_fixes`).
- Membership: who is in the family tree is computed from the links to the root person (`membership.rs`), never stored. Giving an outside person a parent or a child in the family tree makes them join it. Marriages do not count.
- Partners: the other parents of a person's children and the partners of their marriages. A spouse without a common child stays an outside person unless other links connect them.
- Divorces are custom events.
- Removing or replacing a parent changes only that person: they leave their family for the family of their remaining or new parents (the couple's family when it exists, else a new one); their full siblings keep their parents.
- Cycles (a person their own ancestor) are refused, never only warned about.
- Invariants checked by `FamilyTree`: references exist, no cycles, two distinct parents at most per family, events hold the persons their type allows, other persons listed once and not among the event's persons, the root person and anyone still referenced by an event or an import warning cannot be removed, a family can only be removed without children. Identifiers are allocated by the tree and never reused in a session, so undo restores records under the same identifiers.

## Events

- Built-in types: birth, baptism, marriage, death; users create reusable custom types.
- Fields: type, date, place, description, source (several lines each for the last two).
- A person has at most one birth and one death. A birth or death left without date, place, description, source and other persons is removed.
- An event is about its persons (part of their life): one for a birth or death, one or two for a marriage, any number for a baptism or a custom event (the person it was created from first). It is stored once: edited from any of their cards, deleted for all of them.
- Other persons: any event lists other persons of any kind (witnesses, godparents...), without their role. The event is not shown on their own card.
- Linking: an other person of a baptism or a custom event can be linked, making the event part of their life too; a linked person can be unlinked (back among the other persons) or removed. Changing the type keeps the persons the new type allows, the rest becoming other persons.
- Marriages: a ceremony (not specified, civil, religious); a civil and a religious ceremony are two marriages. A new marriage is shared at once with the person's latest partner (`partners_by_recency`: the most recent dated common child or marriage, else the partner recorded last); "Nobody" stays possible.

## Dates

- Gregorian. Exact dates, month and year, year only, qualified (about, before, after), between X and Y, unknown.
- Displayed in the language's format ("14 November 1850", "1er novembre 1850"); typed numerically as `DD/MM/YYYY`, `MM/YYYY` or `YYYY` with a qualifier, separators `/`, `.` or `-`.
- Vague dates are sortable, and compared through the periods they cover.
- A date that does not exist is refused, and is never silently lost: the user is told when it could not be saved.

## Places, sources, pictures

- Places are reusable records (picked or created when typing); an event can use a free-text place instead.
- A source is one free-text field of an event.
- Pictures are profile pictures only: PNG or JPEG, at most 64 MiB and 20,000 px a side. The file is copied into the tree's folder with a 160 px square thumbnail, the only one drawn. A person without a picture gets a default one by sex. Unused pictures are removed when the tree is opened (not before, so that undo can restore them).

## Data quality

- Data warnings, never blocking (except cycles):
  - death before birth;
  - a person ticked as alive but certainly older than 120;
  - an event before birth, or certainly more than one calendar month after the death;
  - a parent born after their child;
  - a parent younger or older than the settings' ages at a birth (default 14 and 75);
  - a parent who died more than a year before a birth;
  - an event entered more than once: same type, same known date, same persons. Each copy is flagged.
- The parent-and-child checks flag both. Each kind can be turned off in the settings (stored as the codes turned off, so new kinds are on).
- Import warnings: every value the [import](#import) could not read or had to change, stored in the tree with the original text, about an event's date or a person's picture. They cannot be turned off; each goes away when its value changes, its record is deleted, or it is dismissed (undoable).
- Warnings show as an orange badge on the card and a box in the full card.
- Suspected duplicates: same first names, last name, birth date and death date, names compared ignoring case and accents, an unknown date matching an unknown date; persons without a known name are never suspected. The user merges them or marks them "not the same person" (an operation, removed only by undo).
- Incomplete cards: a person of the family tree missing first names or last name, sex, birth date, death date (unless ticked as alive) or a marriage's date. Vague dates count as known, unless strict completion is on: then only exact dates (day, month and year, no qualifier) count. A complete card gets a small green check; the statistics follow the same rule, and say "exact" in their labels when strict.

## Notes

- Notes belong to the tree: a Markdown text, the time it was created (seconds since 1970-01-01 UTC, shown as its UTC day) and its tags, each once, in the order given.
- Tags are created by the user. A tag stays when no note has it any more, until it is deleted; deleting it takes it off its notes, in the same action.
- Not exported to GEDCOM, and not imported.

# Storage

- One library per user: `%APPDATA%\Geneiced` on Windows, `$XDG_DATA_HOME/geneiced` or `~/.local/share/geneiced` elsewhere; `GENEICED_LIBRARY` overrides it. `library.sqlite` holds the settings and the recent trees. Logs in `<library>/logs`, 7 days kept.
- One SQLite file per tree (`trees/<uuid>/tree.sqlite`) with its `pictures/` folder. WAL, `synchronous=FULL`, foreign keys.
- Schema version in `PRAGMA user_version`. Migrations run when a tree opens, never lose data, and a backup (`VACUUM INTO`) is written first.
- New trees, copies and imports are built in a `.partial` folder and renamed once complete.
- Autosave: a writer thread per open tree writes each command in its own transaction, in order. A failed batch stays queued and blocks later ones, so the file is always a consistent prefix of the changes. Ctrl+S flushes and checkpoints.
- No encryption or privacy features: the data stays on the user's computer.

# Application shell

## Start-up

- First start: a "Create a new tree" button; the form asks for the tree name and the root person's first names, last name and sex.
- Later starts: the last opened tree opens.

## Menu bar

Entries are grouped, separated by lines, greyed out when unusable; pointing at another menu while one is open opens it. Choosing an entry that leaves the field being typed saves the field first.

- **File**: New tree, Open…, Open recent (at most 10, kept in the library, without the open tree and trees gone since) | Save (like Ctrl+S), Save as… (a copy with its pictures, then opened) | Export…, Import…, Settings… | Quit.
- **Edit**: Undo, Redo | Cut, Copy, Paste (on the field being typed, Copy also on selected data text) | Find (the search of the family tree, or of the outside persons in their section) | Change the root person….
- **Tools**: republican and Julian calendar converters.
- **Help**: Check for updates, About Geneiced.
- After the menus, Undo and Redo buttons: greyed out when not possible.

## Calendar converters

- A band at the top of the page, on every page, until its × or Escape; choosing the shown converter again closes it.
- Two editable sides (republican or Julian, and Gregorian), each converting into the other at once; an incomplete, impossible or untranslatable date clears the other side and says why.
- Republican dates are chosen in day, month (Vendémiaire to Fructidor and the complementary days) and year (I to XIV) lists; Julian and Gregorian dates are typed and written `DD/MM/YYYY`.

## Changing the root person

- Only to a person of the family tree. The dialog says how many persons would leave the family tree (none with today's membership rule, but still computed) and that the change cannot be undone: it clears the undo history.
- The new root person becomes the selected person; everything counted from the root person follows them (Sosa numbers, statistics, deletion, merges, the first GEDCOM record). A summary lists who left.

## Navigation bar

- On the left, one entry per page with its icon: Family tree, Outside persons, Timeline, Notes, Statistics, Relationship calculator. They need an open tree.
- The menu bar's hamburger expands it (icons and names) or reduces it (icons with tooltips); saved in the settings.

## Settings

A dialog of the File menu, available without a tree; changes are applied and saved at once.

- Language and theme: follow the operating system until chosen.
- Cards: show the married name field (on by default; a recorded married name is kept when hidden), hide the tick "Is alive" of a person certainly older than 120 (on by default), show every first name on the summary cards (off by default) and how long ones fit (a taller card, the default, or a smaller text), last name or first names first.
- Undo history size: 20 by default, 1 to 500.
- Warnings: a tick per data warning kind, with Tick all and Untick all, then the parents' ages: below the youngest or above the oldest.
- Complete cards: strict completion (off by default).
- Updates: the check at start-up (on by default) and the running version.

## Notifications and dialogs

- Notifications disappear on their own, at the bottom centre of the page area; the new version notification stays until closed.
- Dialogs close with their ×, Escape or a click outside, and only have their action button. The person form closes with its × or Escape only, so that a stray click does not lose the typing.
- Errors are shown as localised descriptions of their kind; details go to the log.

# Family tree page

Two views, the tree view and the fan chart, chosen with icon buttons.

## Controls

- Search bar, used to find a persons of the family tree, by first names, last name and married name; partial, ignoring case and accents; whole words first, then word starts; 20 results. Target: under 250 ms.
- close relative tick: show parents, siblings and children of the selected persons.
- generation limit: the maximum number of generation to display
- "Root person" and "Previous person" button changed the current selected person.
- View buttons allow to change the tree view.
- Fit to screen try to fit the tree as best as possible in the screen.


- **Generation limit**: All or 1 to N ancestor generations, saved per tree, shared by both views. Not undoable.
- **Previous person**: goes back through up to 100 former selections, skipping persons gone from the family tree.

## Tree view

- Shows the selected person, their ancestors, their partners and their children. When a tree opens, the root person is selected; the user can go back through up to 100 former selections.
- Generation limit: All or 1 to N ancestor generations, saved per tree, shared with the fan chart. Not undoable.
- Close relatives (saved per tree): the selected person's full and half siblings in birth order, and their uncles and aunts, those of the first slot on that parent's side, of the second on the other. Only for the selected person; their children are always shown.
- Outside persons are never drawn.
- Layout: ancestors form a binary tree of occurrences (a repeated ancestor once per line), placed with a tidy layout on generation contours, so that a subtree keeps its shape whoever is selected. A node budget (200,000) stops it at the last whole generation that fits. Rows are as tall as their tallest card.
- Sosa numbers (a big integer) are shown on every card; a repeated ancestor has one per occurrence and can jump to the next. A repeated selected person keeps the number of the line used to reach them, or the smallest when selected from elsewhere.
- A summary card shows the picture, names, title of nobility, birth and death if applicable, sex, Sosa number, warnings, suspected duplicates and whether the card is complete.

## Full card

- Shows and edits every piece of information of a person: names, sex, professions, nobility, picture, events with their other persons, notes, relatives. Each saved field is one undoable action.
- Each parent can be replaced by an existing person chosen in a search, or removed (see [Relationships](#relationships)).
- Events are listed as a life: birth, the other events by date (undated last), death, events after the death.
- A marriage's partner can be any person, or a new one created with it (one action).

## Editing

- Add parent, Add child, Add an outside person and Delete; the person form holds the full card's information and is saved as one undoable action, or picks an existing person instead.
- Add parent: the slot follows from the sex; the parent goes into the child's family, so the full siblings get them too.
- Add child: the other parent is one of the person's partners or unknown; the child's last name defaults to the father's.
- Merge: the record the merge starts from is kept, its empty fields filled from the other (nicknames and professions joined; differing notes, descriptions and sources both kept); the other's children, events and parents move to it. Refused when both have a different parent in the same slot. The root person always keeps their record.
- Delete: deletes the person and everyone it cuts off from the root person, all counted before confirming; the root person cannot be deleted. Deleted persons leave their events, and an event left without its person is deleted. One undoable action.


## Fan chart

- A full circle of the selected person's ancestors, the first slot's side on one half, using the generation limit. Missing parents are empty cells up to the limit, where a parent can be added with the slot's sex.
- Rotated texts being too slow to draw each frame, cells and labels are drawn once into caches and transformed with the camera.

# Outside persons

- A searchable list of the outside persons, with the same full card and editing as the family tree. A parent or child in the family tree makes them join it.
- Links from other pages to an outside person open this section.


# Timeline page

- Events with an exact date only, on a time axis with ticks from days to millennia; events never overlap, and are shown as dots when too dense. A shared event is shown once.
- Filters: event types (saved per tree, hidden one by one so that new custom types are shown), persons with their related events (not saved), outside persons (saved per tree, off by default).

# Statistics page

- Computed on the persons of the family tree; outside persons are only counted.
- Figures:
  - overview and data quality: persons by sex, events by type, places, custom types, generations, earliest and latest dates; shares with a birth date, with a death date, ticked as alive, with a place, with a source; data warnings and suspected duplicates;
  - ancestors by generation: known out of 2^n, completeness, distinct persons, pedigree collapse;
  - life: average lifespan, age at first child and at first marriage, by sex and by century of birth; the longest lives;
  - top 10 last names, first names, birth places, death places and professions;
  - incomplete cards by missing item, and their list closest to the root person first;
  - the import warnings, closest to the root person first, each dismissable.

# Relationship calculator page

- Any two persons.
- One blood tie per common ancestor, through the shortest pair of lines meeting nowhere else (a minimum-cost flow); full through a couple, else half. All are listed, closest first, at most 20.
- Without a blood tie: partner (husband / wife when married), in-laws and step-relatives where a word exists (a father's wife without a child with him is a stepmother), else "not related" through the closest common descendant. Persons not linked at all have "no known relationship".
- French names: grand-père, arrière-grand-père, arrière-arrière-grand-père, then "grand-père à la 5e génération"; grand-oncle; cousin germain, cousin issu de germain, then "cousin au 3e degré"; "oncle / neveu à la mode de Bretagne" for a parent's or child's first cousin, else for example "cousin issu de germain, à 1 génération d'écart". English: great-great-grandfather, 3rd great-grandfather, great-uncle, second cousin once removed.
- The chain of persons linking them is drawn from the common ancestors down to each person, or through the common descendant for in-laws.

# Notes page

- The notes, newest first, each with its creation day, its tags and a preview: its first five lines.
- Filter: a field holding the selected tags on which notes are filtered. With tags selected, only the notes having at least one of them are shown, those having the most first.
- "New note" and a press on a note open its dialog: the Markdown source in a text editor  and its tags.
- While a note's dialog is open, Ctrl+Z and Ctrl+Y go through its typing only.

# Export

- GEDCOM 7 (`.ged`) or GEDZIP (`.gdz`, with the original pictures; a plain `.ged` has none). The whole tree, outside persons included, without filtering.
- One `SOUR` record per distinct source text. Each family is a `FAM` (first slot `HUSB`, second `WIFE`, whatever their sex); married partners without a child get a family of their own. A shared event is written in each of its persons' records, the others as `ASSO`; other persons are `ASSO` with `ROLE OTHER`. Ceremony as `TYPE Civil` / `TYPE Religious`, noble title as `TITL`, a person ticked as alive as `NO DEAT` up to the day of the export, married name as a second `NAME` of `TYPE MARRIED`. The root person is the first record.
- UTF-8 with a byte-order mark, CRLF. Written as `.partial` and renamed, in the background.

# Import

- Creates a new tree (never merges) from a GEDCOM file (`.ged`), a GEDZIP archive (`.gdz`) or a Heredis file (`.heredis`); others are refused with the reason.
- The file is opened read-only. A copy of it and a plain-text report (everything not imported or changed, by person, in the application's language, a snapshot) are kept in the tree's `import/` folder.
- Every conversion or unreadable value is an import warning (see [Data quality](#data-quality)).
- What both formats share: dates are GEDCOM dates. `CAL` and `EST` → About, `FROM … TO` → Between, `FROM` → After, `TO` → Before; Julian and republican dates with a day converted to Gregorian, year-only Julian dates kept; an unreadable date becomes unknown.

## GEDCOM

- Versions 7, 5.5.1 and 5.5. Text in UTF-8 or UTF-16, or in ANSI (Windows-1252) or ANSEL when it is not valid UTF-8; an encoding that cannot be followed is reported.
- The file names no root person: the dialog proposes its first person, and another one can be searched before importing. Persons not linked to the root person are outside persons.
- The name proposed is the tree's name in the exports of Geneiced, else the file's.
- Mapping:
  - names: `GIVN` and `SURN`, else the `NAME` itself; a `NAME` of `TYPE MARRIED` or `_MARNM` is the married name, `NICK` and every other `NAME` nicknames; prefixes and suffixes in the notes; the first `TITL` the noble title; `OCCU` the professions;
  - `BIRT`, `DEAT`, `MARR` and `BAPM`, `CHR`, `CHRA` (baptism) are the built-in events, `EVEN` a custom event of its `TYPE`; a second birth or death is a custom event of that name;
  - any other fact of a person (burial, census, religion, education, residence...) is a custom event only when it has a date; otherwise it is added to the notes;
  - events of a couple other than marriages (divorce, engagement, banns...) are custom events shared by both partners, dated or not; a couple with no child and no marriage gets an undated marriage, unless the file says `NO MARR`;
  - the same event in the records of several persons who name each other (how Geneiced exports a shared event) is imported once;
  - `ASSO` of an event is another person of the event, their role in its description; `ASSO` of a person is a line of their notes;
  - sources of an event make its source text; those of a person or a name are "Source: ..." lines of the notes;
  - a person has one family: their birth family (`PEDI`), else the first; the others are in the report, as are parents who would make someone their own ancestor;
  - partners: `HUSB` in the first slot and `WIFE` in the second, a man always before a woman; two `FAM` of the same couple are one family;
  - `NO DEAT` ticks the person as alive, unless its period ends before the date of the file;
  - picture: the media marked `_PRIM`, else the first PNG or JPEG, read from the archive, or from its path, then beside the file or in its `media` folder. Pictures on the web or on another computer of the network are never fetched;
  - the rest is in the report, except the record-keeping of the software that wrote the file (`CHAN`, `UID`, `RIN`, `SUBM`...).

## Heredis

- Schema 713 (Heredis PC 20.2) only. The format is described in `docs/heredis-format.md`.
- Mapping:
  - root person: Heredis' de cujus; every person is imported, those not linked to it being outside persons;
  - names: first names split on spaces, nicknames on commas, alternate name type 4 the married name, the others nicknames; `Titre` the noble title; prefixes and suffixes in the notes;
  - types other than birth, baptism, death and marriages become custom types with their French names; union events other than marriages are custom events shared by both partners; a union with no child and no marriage gets an undated marriage;
  - persons sharing a census or a residence are linked to the event; the other roles are other persons, their role named in the description;
  - fields without an equivalent become labelled lines of the event's description; the cited sources make the source text;
  - places: "Ville, Département, Pays", their other details in the report;
  - picture: the main media, else the first, read from its path, the `Media` folder beside the file, else the thumbnail.

# Undo and redo

- Every change is a list of reversible operations carrying the state they replace, applied all or nothing; `Document` (tree and history) is the single entry point. A change that leaves a place or custom type unused removes it in the same command.
- One edit is one action (a saved field, a saved form, a deletion).
- Before a field is saved, undo and redo apply to its typing first, in memory, then to the tree's history.
- The history is kept in memory (20 actions by default) and cleared when another tree opens. Imports and root person changes are not undoable; a root person change clears it.

# Keyboard shortcuts

| Shortcut | Action |
| --- | --- |
| Ctrl+Z / Ctrl+Y | Undo / redo (the typing of a field first) |
| Ctrl+N | Add a parent to the selected person |
| Arrow keys | Move the tree or timeline, or in a list of results |
| Ctrl+S | Save |
| Escape | Close the open list, menu, dialog or card, then the converter |
| Tab / Shift+Tab | Next / previous field |
| Ctrl+C | Copy the selected text |

Data texts (names, dates, places, relationship sentences, rankings...) can be selected and copied; links, buttons and canvas texts cannot.
# Localisation

- English and French; no hard-coded user text. Fluent files embedded in `geneiced-i18n`, with typed message ids; tests check both languages define the same messages and that each formats.
- Numbers group thousands; a share is never shown as 0 % or 100 % when it is not.
- Errors are shown as localised descriptions of their kind; technical details only go to the log.

# Performance

- 60 fps while panning and zooming; adding a person feels instant; a delay is acceptable when rendering a huge tree.
- Blocking disk work runs on dedicated threads, never on the executor.

# Design

- Sober but trendy. Light and dark themes. The only animations are panning and zooming.
- Contrasts meet WCAG AA, checked by tests: 4.5:1 between every text and its background, 3:1 for the blue and pink of card borders and timeline marks. In the light theme, the badges holding a text have a stronger blue and pink.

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

- **Neutral**: backgrounds, cards, panels, borders and text.
- **Primary** (green): interactive and highlighted elements (buttons, links, focus, the selected person).
- **UICP** (orange): things that need attention (warnings, duplicates, repeated-node markers).

### Light theme

In both themes, what is raised (cards, panels, dialogs) is lighter than the page. The shades of Neutral being too dark for that in the light theme, it has colours of its own:

| Colour | Use |
| --- | --- |
| `#FFFFFF` | Raised surfaces, menu bar, dropdowns, fields of the calendar converters, text on dark fills |
| `#F6F6F6` | Page, other fields |
| `#EDEDED` | Navigation bar |
| `#E3E3E3` | Elements under the pointer, tags, empty part of bars |
| `#D4D4D4` | Borders of surfaces, separators |
| `#00702F` | Primary: nearer to its base than shade 4 |
| `#DDF3E4` | Current page, view shown (tree or fan chart) and chosen entry of a list, their text or icon in `#00702F` |
| `#F0CE6B` | Warnings, instead of UICP: badges, notifications, borders of the boxes |
| `#FFF6DB` | Warning boxes |
| `#735600` | Texts of warnings |
| `#6C8DD2`, `#CB729B` | Blue and pink of card borders, silhouettes and timeline marks |
| `#4A70C4`, `#B8517F` | Blue and pink of the badges holding a text |

Secondary buttons are outlined in the light theme and filled in the dark one.

## Icons

The user's Flaticon icons are in `crates/geneiced/assets`, traced into vector paths; their credits are in the README, the About dialog and the third-party licences file.

# Distribution

## Versions and releases

- The workspace version in `Cargo.toml`, semantic versioning; 0.x versions are betas.
- CI runs on pull requests only. A pull request into `master` must raise the version and add its `CHANGELOG.md` section; merging it publishes a GitHub release (not a pre-release) with the installer, whose notes are that section, and creates the tag `vX.Y.Z`. A failed release is retried by running the workflow again.
- A push to `dev` changing packaging files builds and tests the installer without publishing.
- Not code-signed: the release notes and the README explain the SmartScreen warning.
- Inno Setup, `cargo-deny` and `cargo-about` run only in GitHub Actions.

## Installer

- Inno Setup, English and French, for the current user or all users, Windows 10 64-bit or later. Never change its `AppId`.
- Start menu shortcut, optional desktop shortcut; installs over the previous version; uninstalling keeps the library.

## Update check

- At start-up when the setting is on: one anonymous HTTPS request to the GitHub API for the latest release.
- A newer version is announced until the user skips it; downloading opens the release page. Failures are only logged.
- A manual check ignores the setting and the skipped version, and reports when Geneiced is up to date or the check failed.

## Executable

- Windows version information, statically linked C runtime, the application icon.
- When Geneiced cannot start or stops on an error, a message box says so and where the log is.
- The About dialog shows the version, licence (MIT), copyright, project page, third-party licences and icon credits.

# Engineering

## Workspace

- `geneiced-core`: data model, operations and history, editing plans, Sosa numbers, warnings, relationship calculation, statistics, calendars, notes.
- `geneiced-storage`: library, trees, migrations, autosave, pictures, import of a whole tree.
- `geneiced-layout`: tree view, fan chart, timeline and chain layouts, camera.
- `geneiced-i18n`: localisation.
- `geneiced-import`: what the imports share, GEDCOM dates and the layout of the report.
- `geneiced-gedcom`: GEDCOM and GEDZIP export and import.
- `geneiced-heredis`: Heredis reader, mapping and report.
- `geneiced-update`: update check.
- `geneiced`: the iced application, a thin layer over the libraries.

## Code style

- `rustfmt` defaults; `clippy` without warnings.
- No `unwrap()` or `expect()` on recoverable errors outside tests.
- Doc comments on public items are not required.

## Testing

- Every library crate has unit tests; storage has integration tests (migrations, autosave, crash safety).
- UI tests use `iced_test` (a dev-dependency only, so the shipped binary stays GPU-only).
- Timing tests compare sizes rather than absolute times: CI runners are about 3.5 times slower.
- Test data is always fictional, never real family data.
- `cargo run -p geneiced-storage --example generate_tree -- <library> [generations] [parent %] [repeated]` writes a large fictional tree; run the application on it with `GENEICED_LIBRARY`.

## Dependencies

- Every shipped dependency must have a permissive licence compatible with MIT; ask before adding one that is not. `deny.toml` checks licences, advisories and sources in CI, and `cargo-about` writes the third-party licences file.

## Continuous integration

- On pull requests: build, `rustfmt`, `clippy`, tests and dependency checks; a newer push cancels the previous run; a pull request changing only Markdown skips them.

# Open questions

1. **Performance**: what reference tree size should benchmarks use (for example 100,000 persons)?
