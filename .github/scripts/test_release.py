"""Tests of release.py: python -m unittest discover -s .github/scripts"""

import unittest

from release import (
    ReleaseError,
    changelog_section,
    check_new_version,
    parse,
    release_notes,
    workspace_version,
)

CHANGELOG = """# Changelog

Introduction.

## 0.2.0

Second version.

- A change.

## 0.1.0

First version.
"""


class VersionTests(unittest.TestCase):
    def test_the_workspace_version_is_read(self):
        manifest = '[workspace]\nmembers = []\n\n[workspace.package]\nversion = "1.12.3"\n'
        self.assertEqual(workspace_version(manifest), "1.12.3")

    def test_a_missing_or_malformed_version_is_refused(self):
        for manifest in (
            '[package]\nversion = "1.0.0"\n',
            '[workspace.package]\nversion = "1.0"\n',
            '[workspace.package]\nversion = "1.0.0-beta.1"\n',
            '[workspace.package]\nversion = 1\n',
            "not toml [",
        ):
            with self.subTest(manifest=manifest), self.assertRaises(ReleaseError):
                workspace_version(manifest)

    def test_versions_compare_by_number(self):
        self.assertLess(parse("0.9.0"), parse("0.10.0"))
        self.assertLess(parse("0.1.9"), parse("0.2.0"))
        self.assertEqual(parse("1.2.3"), (1, 2, 3))


class ChangelogTests(unittest.TestCase):
    def test_a_section_ends_at_the_next_heading(self):
        self.assertEqual(changelog_section(CHANGELOG, "0.2.0"), "Second version.\n\n- A change.")
        self.assertEqual(changelog_section(CHANGELOG, "0.1.0"), "First version.")

    def test_a_missing_or_empty_section_is_none(self):
        self.assertIsNone(changelog_section(CHANGELOG, "0.3.0"))
        self.assertIsNone(changelog_section(CHANGELOG, "0.2"))
        self.assertIsNone(changelog_section("## 1.0.0\n\n## 0.9.0\nOld.\n", "1.0.0"))
        # The dots of the version are not wildcards.
        self.assertIsNone(changelog_section("## 0x2y0\nText.\n", "0.2.0"))

    def test_windows_line_endings_are_read(self):
        self.assertEqual(
            changelog_section(CHANGELOG.replace("\n", "\r\n"), "0.1.0"), "First version."
        )

    def test_the_notes_end_with_the_installation(self):
        notes = release_notes(CHANGELOG, "Download geneiced-{version}-setup.exe.\n", "0.2.0")
        self.assertEqual(
            notes, "Second version.\n\n- A change.\n\nDownload geneiced-0.2.0-setup.exe.\n"
        )
        with self.assertRaises(ReleaseError):
            release_notes(CHANGELOG, "", "0.3.0")


class NewVersionTests(unittest.TestCase):
    def test_a_pull_request_into_master_raises_the_version(self):
        check_new_version("0.1.0", "0.2.0", CHANGELOG)
        for old, new in (("0.2.0", "0.2.0"), ("0.3.0", "0.2.0"), ("0.10.0", "0.9.9")):
            with self.subTest(old=old, new=new), self.assertRaises(ReleaseError):
                check_new_version(old, new, CHANGELOG)

    def test_the_new_version_needs_its_changelog(self):
        with self.assertRaises(ReleaseError):
            check_new_version("0.2.0", "0.3.0", CHANGELOG)


if __name__ == "__main__":
    unittest.main()
