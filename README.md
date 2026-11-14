# Geneiced

A genealogy application built with [iced](https://iced.rs) and Rust, focused on
simplicity, offline use and ease of use. Geneiced never accesses the network:
your trees stay on your computer.

The requirements are described in [ARCHITECTURE.md](ARCHITECTURE.md).

## Status

Milestone 1 (foundations) is done: data model, SQLite storage with migrations
and autosave, application shell (menu bar, navigation bar, start-up flow,
settings, notifications) and English and French localisation. The family tree
view, editing, timeline, fan chart, statistics and GEDCOM export come next.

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
| `geneiced-core` | Data model, dates, validation, reversible operations, undo history, settings |
| `geneiced-storage` | SQLite library, versioned schemas and migrations, autosave worker |
| `geneiced-i18n` | English and French texts (Fluent), dates and names formatting |
| `geneiced` | The iced application |

Test data is always fictional. `geneiced-core` provides a generator of large
fictional trees behind its `test-support` feature.

## Licence

[MIT](LICENSE).
