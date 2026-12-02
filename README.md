# Geneiced

A genealogy application built with [iced](https://iced.rs) and Rust, focused on
simplicity, offline use and ease of use. Your trees stay on your computer:
Geneiced's only access to the network is the check for a new version when it
starts, one anonymous request to GitHub that sends nothing else, which can be
turned off in the settings.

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

## Installing

Download the installer (`geneiced-X.Y.Z-setup.exe`) of the latest
[release](https://github.com/LangArthur/geneiced/releases/latest) and run it.
It installs Geneiced for you only (no administrator rights needed) or for all
the users of the computer, and needs Windows 10 or 11 (64-bit) with a
graphics card supporting DirectX 12 or Vulkan. A new version installs over
the previous one; uninstalling keeps your trees.

Geneiced is not signed with a code-signing certificate yet, so Windows
SmartScreen may say that it protected your PC: choose **More info**, then
**Run anyway**.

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
| `geneiced-gedcom` | GEDCOM 7 and GEDZIP export |
| `geneiced-heredis` | Heredis import: reader, dates, mapping and the report of what was left out |
| `geneiced-update` | Update check: the latest release published on GitHub |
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

## Releases

A release is made by pushing a tag `vX.Y.Z` on `master`, matching the version
of `Cargo.toml`, with a section `## X.Y.Z` in [CHANGELOG.md](CHANGELOG.md).
The [release workflow](.github/workflows/release.yml) then runs the tests,
builds the program (C runtime linked statically, see
[.cargo/config.toml](.cargo/config.toml)), its third-party licences
([cargo-about](https://github.com/EmbarkStudios/cargo-about), configured by
`about.toml` and `about.hbs`) and the installer
([Inno Setup](https://jrsoftware.org/isinfo.php), `installer/geneiced.iss`),
installs and uninstalls it, and publishes the GitHub release with the
changelog section as its notes. Without a tag, the same workflow checks the
packaging when its files change, and can be started by hand.

CI also checks the licences of the dependencies, the RustSec advisories and
the sources of the crates with
[cargo-deny](https://github.com/EmbarkStudios/cargo-deny) (`deny.toml`).

## Licence

[MIT](LICENSE), except the icons (below).

## Icons

The icons in `crates/geneiced/assets` come from Flaticon, free to use with
these credits:

- Application icon: [Dna icons created by Smashicons - Flaticon](https://www.flaticon.com/free-icons/dna)
- Fan chart button: [Chart analysis icons created by Ida Desi Mariana - Flaticon](https://www.flaticon.com/free-icons/chart-analysis)
- Tree view button: [Family tree icons created by Magnific - Flaticon](https://www.flaticon.com/free-icons/family-tree)

These credits are also in the About dialog and in the third-party licences
installed with Geneiced. The PNG files are the originals. `tree-view.svg` and `fan-chart.svg` are
their outlines traced into paths, so that the buttons draw them in the
colour of the theme; `geneiced.ico` holds the application icon from 16 to
256 pixels for the Windows executable.
