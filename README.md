# Geneiced

A genealogy application built with [iced](https://iced.rs) and Rust, focused on
simplicity.

This project is an experiment working with Claude, while doing a tool that fit
my needs.
Do not expect regular updates.

## Status

Geneiced is currently on beta.

## Installing

Download the installer (`geneiced-X.Y.Z-setup.exe`) of the latest
[release](https://github.com/LangArthur/geneiced/releases/latest) and run it.
It installs Geneiced for you only (no administrator rights needed) or for all
the users of the computer, and needs Windows 10 or 11 (64-bit) with a
graphics card supporting DirectX 12 or Vulkan. A new version installs over
the previous one.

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
| `geneiced-import` | What the imports share: GEDCOM dates and the layout of the import report |
| `geneiced-gedcom` | GEDCOM 7 and GEDZIP export; import of GEDCOM 7 and 5.5 files and of GEDZIP archives |
| `geneiced-heredis` | Heredis import: reader, mapping and the report of what was left out |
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

A release is made by merging into `master` a pull request that raises the
version of `Cargo.toml` and adds its section `## X.Y.Z` to
[CHANGELOG.md](CHANGELOG.md); the CI of the pull request checks both. The
[release workflow](.github/workflows/release.yml) then runs the tests,
builds the program (C runtime linked statically, see
[.cargo/config.toml](.cargo/config.toml)), its third-party licences
([cargo-about](https://github.com/EmbarkStudios/cargo-about), configured by
`about.toml` and `about.hbs`) and the installer
([Inno Setup](https://jrsoftware.org/isinfo.php), `installer/geneiced.iss`),
installs and uninstalls it, and publishes the GitHub release with the
changelog section as its notes, which creates the tag `vX.Y.Z`. If it fails,
run it again: nothing is tagged before the release is published. The same
workflow checks the packaging, without publishing, when its files change on
`dev`, and can be started by hand. The version, changelog and notes logic is
in [.github/scripts/release.py](.github/scripts/release.py), tested by CI.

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
- Fit to screen button: [1080p full hd icons created by creative_designer - Flaticon](https://www.flaticon.com/free-icons/1080p-full-hd)
- Tree view button and Family tree page: [Family tree icons created by Magnific - Flaticon](https://www.flaticon.com/free-icons/family-tree)
- Outside persons page: [Unknown icons created by Luch Phou - Flaticon](https://www.flaticon.com/free-icons/unknown)
- Timeline page: [Timeline icons created by Magnific - Flaticon](https://www.flaticon.com/free-icons/timeline)
- Statistics page: [Statistics icons created by Magnific - Flaticon](https://www.flaticon.com/free-icons/statistics)
- Relationship calculator page: [Relationship icons created by Magnific - Flaticon](https://www.flaticon.com/free-icons/relationship)
- Notes page: [Notes icons created by Pixel perfect - Flaticon](https://www.flaticon.com/free-icons/notes)
