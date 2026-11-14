# Working notes for AI agents

Source of truth for requirements: ARCHITECTURE.md. This file records decisions, conventions and progress so any session can resume the work.

## Requirements

- Before starting a new task, always check remaining token usage for this session, to avoid beeing stoped in the middle of a step. I think stopping around 95% of usage is good, but you can stop a bit earlier if it seems to optimistic.
- Do things properly, this is production-grade and not a hack project
- Create git commit and push to the current GitHub repo. IMPORTANT: do a code review before committing, and make sure all changes comply with code style, production-grade quality standards, and have been properly tested/have unit tests that have passed where necessary

## Decisions

Answers from the user (2026-11-14):

- **Create tree form**: asks for the tree name plus the root person's first names, last name and sex.
- **Unknown names**: first and last names may be empty. They show as "Unknown" / "Inconnu" on cards; a one-line name shows the known parts only, or "Unknown" when none is known. Search will skip empty names.
- **Dates**: displayed as "14 November 1850" / "14 novembre 1850" (French uses "1er" for the first day). Dates are *edited* in a numeric format (to be built in milestone 3; planned order DD/MM/YYYY in both languages, confirm with the user then).

Answers from the user (2026-11-14, milestone 2):

- **Generation limit** of the tree view: a control on the family tree page toolbar (All, or 1 to N ancestor generations), saved per tree in the tree file (`tree_setting` table, schema v2). Changing it is not an undoable action.
- **Sosa numbers of a repeated selected person**: the line used to reach them. Double-clicking a card keeps that card's number; a search result, a full-card link or the Root person button uses the smallest number.

Technical decisions:

- **Workspace**: an extra library crate `geneiced-i18n` holds localisation (Fluent files embedded with `include_str!`, typed message ids in `msg`, generated from `en.ftl`). Tests check that both languages define exactly the same messages and that every message formats. `geneiced-layout` (milestone 2) holds the tree view layout and the camera; `geneiced-gedcom` comes with milestone 7.
- **Edits**: every change is a list of reversible `Operation`s (core `operation.rs`) carrying the state they replace. `FamilyTree::apply_all` validates and applies all or nothing; `Document` (tree + `History`) is the single entry point (`execute`/`undo`/`redo`) and returns the applied operations, which the app hands to storage. Identifiers are allocated by the tree, never reused in a session, so undo/redo restores records under the same ids.
- **Invariants** enforced by `FamilyTree`: references exist, no cycles (refused), two distinct parents max, one birth and one death max, birth/baptism/death are single-person events, root person cannot be removed. "Everyone is an ancestor of the root" is not enforced per operation (intermediate states of a command break it); `from_parts` only logs orphans.
- **Storage**: one SQLite file per tree (`trees/<uuid>/tree.sqlite` + `pictures/`), `library.sqlite` for settings and last opened tree. WAL + `synchronous=FULL` + foreign keys. Schema version in `PRAGMA user_version`, file type in `PRAGMA application_id`; a backup (`VACUUM INTO tree.sqlite.vN.bak`) is written before migrating an existing file. Trees are created in `<uuid>.partial/` and renamed when complete.
- **Autosave**: a dedicated writer thread per open tree writes each command in its own transaction, in order. A failed batch stays queued and blocks later ones, so the file is always a consistent prefix of the changes; the next write or Ctrl+S retries. Dropping the `Autosaver` writes everything pending. Ctrl+S = flush + WAL checkpoint.
- **Library location**: `%APPDATA%\Geneiced` on Windows, `$XDG_DATA_HOME/geneiced` or `~/.local/share/geneiced` elsewhere, resolved without the `directories` crate (its dependency `option-ext` is MPL-2.0). `GENEICED_LIBRARY` overrides it. Logs: `<library>/logs/geneiced.<date>.log`, 7 days kept.
- **Defaults**: language follows the OS locale (French if it starts with `fr`, else English) until chosen; theme follows the OS (iced `system::theme`) until chosen; undo history size 20, allowed range 1–500.
- **First names** are typed in one field, separated by spaces.
- **Sex labels**: short forms (M/F/Unknown, H/F/Inconnu) for cards, long forms (Male/Female, Homme/Femme) in forms.
- **App**: iced 0.14 with `wgpu` only (no tiny-skia) and the `smol` executor (needed for `time::every`). Blocking disk work runs on dedicated threads (`background::run`), never on the executor. Non-`Clone` results travel in messages through `Handoff`. Settings saves are ordered by a generation counter.
- **Errors in the UI** are localised descriptions of the error kind (`errors.rs`); technical details only go to the log.
- **Tree view layout**: ancestors form a binary tree of occurrences (a repeated ancestor is laid out once per line), placed with a tidy layout on generation contours (`O(nodes × generations)`): a subtree keeps the same shape whoever is selected, so selecting a person continues from where they were drawn. First slot on the left. The selected person's partners (other parents of their children) are beside them, on the side of the slot, and all their children in the tree below. A node budget (200,000) stops the layout at the last whole generation that fits; the toolbar then says how many generations are shown.
- **Tree view rendering**: one iced `canvas`, drawing only what is in view, with three levels of detail by zoom: full cards from 0.45, cards with the last name only from 0.3, cards without text from 0.2, plain blocks below. Zoom range 0.05–2.5, opening at 1. Card texts are shortened with an ellipsis, measured once per person (`labels.rs`) for the cards in view. Camera moves are animated by our own `Transition` (cubic ease-out, geometric zoom interpolation, the point under the pointer stays in place) driven by `window::frames()`.
- **Cards**: 248×104 layout units; picture on the left (default silhouettes by sex until pictures arrive with milestone 3), last name in semibold, first names, then "b. / d." dates in English, "° / †" in French; Sosa number in a pill across the top edge, in the sex colour; repeated nodes get an orange "n/total" pill at the bottom that jumps to the next occurrence. Selected person: green ring. The full card opens after 450 ms of hover and stays while the pointer is over it (300 ms grace to move between the two); it is read-only until milestone 3.
- **Search**: in-memory `NameIndex` of folded words (lowercase, accents removed with Unicode NFD plus a few letters that do not decompose, such as œ, ß, ł), every query word must match a part of a name; whole words rank first, then word starts, then other matches; 20 results listed. Arrow keys move in the results while they are open, otherwise they move the tree.
- **Sosa numbers** are a `Sosa` big integer (`u64` inline, limbs beyond 64 generations).
- **Manual testing**: `cargo run -p geneiced-storage --example generate_tree -- <library> [generations] [parent %] [repeated]` writes a generated fictional tree, with some pedigree collapse, into a library; run the application on it with `GENEICED_LIBRARY`.
- **UI tests** use `iced_test` (dev-dependency only, so the shipped binary stays GPU-only): simulator clicks and text lookups. Radio and pick list labels are drawn by the widget and not selectable by text, nor is canvas text: send messages directly and test the page state.
- **Theme**: custom `Extended` palettes built from the ARCHITECTURE.md palette (light: neutral 8 surfaces; dark: neutral 2). A unit test checks every text/background pair reaches WCAG AA (4.5:1). Male/female card colours (blue/pink, not in the palette) are in `TreeColors`, with their own WCAG test (text on the sex colours, card texts, links).
- **Licences**: every crate of the shipped binary was checked (`cargo metadata`): all permissive (MIT, Apache-2.0, BSD, Zlib, ISC, Unicode, BSL, CC0); `self_cell` is used under its Apache-2.0 option. Re-checked for milestone 2 (iced `canvas`/`advanced` features, `unicode-normalization`). Re-check when adding dependencies.

## Progress

- [x] Milestone 1, foundations (2026-11-14): workspace, data model, storage with migrations and autosave (with crash test), application shell (menu bar, navigation bar, start-up flow, new/open tree dialogs, settings page, notifications, unsaved-changes banner, shortcuts Ctrl+Z/Ctrl+Y/Ctrl+S/Escape/Tab/Shift+Tab), English and French. Pages other than Settings are placeholders. CI on Windows (fmt, clippy, tests).
- [x] Milestone 2, family tree view (2026-11-14): `geneiced-layout` (tree layout, camera), summary cards with levels of detail, read-only full cards, panning (drag, arrow keys), animated zooming and moves, fit to screen, Sosa numbers, repeated nodes with a jump marker, search, generation limit saved per tree, partner and children of the selected person.
- [ ] Milestone 3, editing (add parent with Ctrl+N and the right-click menu, delete with ancestors, full-card editing, pictures (needs the iced `image` feature, and showing them on cards), data warnings with their card icon, duplicates, numeric date input).
- [ ] Milestones 4–7: timeline, fan chart, statistics and relationship calculator, GEDCOM 7 export.
