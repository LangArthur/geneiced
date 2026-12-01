# Geneiced

A genealogy application built with [iced](https://iced.rs) and Rust, focused on
simplicity, offline use and ease of use. Geneiced never accesses the network:
your trees stay on your computer.

The requirements are described in [ARCHITECTURE.md](ARCHITECTURE.md).

## Status

All v1 milestones are done: 1 (foundations), 2 (family tree view), 3
(editing), 4 (timeline), 5 (fan chart), 6 (statistics and relationship
calculator) and 7 (GEDCOM 7 export):
data model, SQLite storage with migrations and autosave, application shell,
English and French localisation, the family tree view with its cards, Sosa
numbers, smooth panning and zooming, and search, and editing: full cards
edited in place, adding parents (right-click or Ctrl+N), deleting a person
with their ancestors, events, places, sources, profile pictures, undo and
redo, data warnings and suspected duplicates, and the timeline of the events
with an exact date, filtered by type, and the fan chart: the selected person
at the centre of a circle, their ancestors in rings around them, the
statistics of the tree (completeness by generation, pedigree collapse, ages,
most frequent names and places) and the relationship calculator, which names
how two persons are related and draws the chain of persons between them,
and the export of the whole tree to GEDCOM 7 (`.ged`), or to GEDZIP (`.gdz`)
with the profile pictures.

## Building and running

Requires the latest stable Rust toolchain and a GPU supported by
[wgpu](https://wgpu.rs) (Vulkan, DirectX 12 or Metal). Windows is the main
platform; Linux is expected to work.

```bash
cargo run --release
```

The library (your trees, settings and logs) lives in the operating system's
per-user data directory: `%APPDATA%\Geneiced` on Windows,
`$XDG_DATA_HOME/geneiced` (or `~/.local/share/geneiced`) on Linux. Set the
`GENEICED_LIBRARY` environment variable to use another folder, for example to
keep a separate library for testing.

## Development

```bash
cargo fmt --all
cargo clippy --workspace --all-targets --all-features
cargo test --workspace
```

The workspace is split so that everything that does not need a window can be
unit-tested:

| Crate | Content |
| --- | --- |
| `geneiced-core` | Data model, dates and date input, validation, reversible operations, edits (changes, parents, deletions, merges), undo history, data warnings, suspected duplicates, settings, Sosa numbers, name search, statistics, relationship calculation |
| `geneiced-storage` | SQLite library, versioned schemas and migrations, autosave worker, profile pictures and thumbnails |
| `geneiced-i18n` | English and French texts (Fluent), dates, names, numbers and relationship names formatting |
| `geneiced-layout` | Layout of the tree view, fan chart, timeline and relationship chains, cameras and smooth transitions |
| `geneiced` | The iced application |

Test data is always fictional. `geneiced-core` provides a generator of large
fictional trees behind its `test-support` feature. To try the application on
a large tree, write one into a separate library and start on it:

```bash
cargo run -p geneiced-storage --example generate_tree -- target/demo-library 12 85 10
```

```bash
GENEICED_LIBRARY=target/demo-library cargo run --release
```

## Licence

[MIT](LICENSE), except the icons (below).

## Icons

The icons in `crates/geneiced/assets` come from Flaticon, free to use with
these credits:

- Application icon: [Dna icons created by Smashicons - Flaticon](https://www.flaticon.com/free-icons/dna)
- Fan chart button: [Chart analysis icons created by Ida Desi Mariana - Flaticon](https://www.flaticon.com/free-icons/chart-analysis)
- Tree view button: [Family tree icons created by Magnific - Flaticon](https://www.flaticon.com/free-icons/family-tree)

The PNG files are the originals. `tree-view.svg` and `fan-chart.svg` are
their outlines traced into paths, so that the buttons draw them in the
colour of the theme; `geneiced.ico` holds the application icon from 16 to
256 pixels for the Windows executable.
