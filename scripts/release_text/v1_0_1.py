# What becomes true when 1.0.1 is published. Applied by scripts/apply-release-text.py.
# Each edit is (file, text now, text afterwards); every occurrence is replaced.
# New text may use {date} and {isodate} (the publication date).

PAGES = "website/pages.json"
REPO = "https://github.com/RohitPulamarasetty/filewirl"

EDITS = [
    ("CHANGELOG.md", "The published release is 1.0.0. Builds of this source are 1.0.1 release candidates until it is published.\n",
     "The published release is 1.0.1.\n\n## [1.0.1] - {isodate}\n"),
    ("CHANGELOG.md", "compare/v1.0.0...HEAD\n", f"compare/v1.0.1...HEAD\n[1.0.1]: {REPO}/compare/v1.0.0...v1.0.1\n"),
    ("docs/release-notes-1.0.1.md", "> **Status:** not published.\n\n", ""),
    ("README.md", "On Windows and Linux it opens from the file manager.",
     "On Windows and Linux, hold Shift while you drag files, or use the file manager's menu."),
    (PAGES, '        {\n          "heading": "Version 1.0.0, 25 December 2026",', '''        {
          "heading": "Version 1.0.1, {date}",
          "list": [
            "On Windows and Linux, hold Shift while you drag files to open Wirl.",
            "Compress PDF makes smaller files, and says when a PDF is already compact.",
            "Cropping, Settings and More tools in Wirl work as they should.",
            "Contact sheets show file names in every script."
          ],
          "links": [
            [
              "Release 1.0.1 on GitHub",
              "https://github.com/RohitPulamarasetty/filewirl/releases/tag/v1.0.1"
            ]
          ]
        },
        {
          "heading": "Version 1.0.0, 25 December 2026",'''),
]
