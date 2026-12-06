"""Version and release notes for the GitHub workflows (Python 3.11 or later).

    python .github/scripts/release.py version
        The version of the workspace (X.Y.Z), from Cargo.toml.
    python .github/scripts/release.py tag-exists VERSION
        "true" when the tag vVERSION is on GitHub, else "false".
    python .github/scripts/release.py check-new-version BASE
        For a pull request into master, whose merge base is BASE: the
        version must be above BASE's, have its section in CHANGELOG.md and
        not be released yet.
    python .github/scripts/release.py notes VERSION OUTPUT
        Writes the release notes of VERSION into OUTPUT: its section of
        CHANGELOG.md, then .github/release-notes.md.

Run from the root of the repository. A failure is printed as a GitHub
annotation and ends with the exit status 1.
"""

from __future__ import annotations

import re
import subprocess
import sys
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
VERSION = re.compile(r"(\d+)\.(\d+)\.(\d+)")


class ReleaseError(Exception):
    """A check failed; the message says what to change."""


def workspace_version(manifest: str) -> str:
    """The version of `[workspace.package]` in the text of a Cargo.toml."""
    try:
        version = tomllib.loads(manifest)["workspace"]["package"]["version"]
    except (tomllib.TOMLDecodeError, KeyError, TypeError) as error:
        raise ReleaseError(f"Cargo.toml has no workspace version ({error}).") from error
    if not isinstance(version, str):
        raise ReleaseError(f"The workspace version {version!r} is not a text.")
    parse(version)
    return version


def parse(version: str) -> tuple[int, int, int]:
    """The numbers of a version of the form X.Y.Z."""
    match = VERSION.fullmatch(version)
    if match is None:
        raise ReleaseError(f"The version {version} is not of the form X.Y.Z.")
    major, minor, patch = (int(number) for number in match.groups())
    return major, minor, patch


def changelog_section(changelog: str, version: str) -> str | None:
    """The text of the `## VERSION` section of the changelog, if not empty."""
    heading = re.compile(rf"^## {re.escape(version)}[ \t]*\r?$", re.MULTILINE)
    match = heading.search(changelog)
    if match is None:
        return None
    next_heading = re.compile(r"^## ", re.MULTILINE).search(changelog, match.end())
    end = next_heading.start() if next_heading else len(changelog)
    return changelog[match.end() : end].strip() or None


def release_notes(changelog: str, installing: str, version: str) -> str:
    """The section of `version`, then the installation notes."""
    section = changelog_section(changelog, version)
    if section is None:
        raise ReleaseError(f"CHANGELOG.md has no section ## {version}.")
    return f"{section}\n\n{installing.replace('{version}', version).strip()}\n"


def check_new_version(old: str, new: str, changelog: str) -> None:
    """A pull request into master must bring a new version, described."""
    if parse(new) <= parse(old):
        raise ReleaseError(
            f"The version is {new}, the version of master is {old}: raise it in "
            "Cargo.toml (then build, so that Cargo.lock follows), since merging "
            "into master publishes a release."
        )
    if changelog_section(changelog, new) is None:
        raise ReleaseError(f"CHANGELOG.md has no section ## {new}.")


def tag_exists(version: str) -> bool:
    result = subprocess.run(
        ["git", "ls-remote", "--exit-code", "--tags", "origin", f"refs/tags/v{version}"],
        capture_output=True,
        text=True,
        check=False,
    )
    # --exit-code: 2 when nothing matches.
    if result.returncode in (0, 2):
        return result.returncode == 0
    raise ReleaseError(f"The tags cannot be listed: {result.stderr.strip()}")


def git_show(revision: str, path: str) -> str:
    result = subprocess.run(
        ["git", "show", f"{revision}:{path}"],
        capture_output=True,
        encoding="utf-8",
        check=False,
    )
    if result.returncode != 0:
        raise ReleaseError(f"{path} of {revision} cannot be read: {result.stderr.strip()}")
    return result.stdout


def read(path: str) -> str:
    return (ROOT / path).read_text(encoding="utf-8")


def main(arguments: list[str]) -> None:
    match arguments:
        case ["version"]:
            print(workspace_version(read("Cargo.toml")))
        case ["tag-exists", version]:
            print("true" if tag_exists(version) else "false")
        case ["check-new-version", base]:
            old = workspace_version(git_show(base, "Cargo.toml"))
            new = workspace_version(read("Cargo.toml"))
            check_new_version(old, new, read("CHANGELOG.md"))
            if tag_exists(new):
                raise ReleaseError(f"The version {new} is already released (tag v{new}).")
            print(f"New version {new}; master has {old}.")
        case ["notes", version, output]:
            notes = release_notes(read("CHANGELOG.md"), read(".github/release-notes.md"), version)
            Path(output).write_text(notes, encoding="utf-8", newline="\n")
        case _:
            raise ReleaseError(f"Unknown command {' '.join(arguments)!r}; see the help of the script.")


if __name__ == "__main__":
    try:
        main(sys.argv[1:])
    except ReleaseError as error:
        print(f"::error::{error}")
        sys.exit(1)
