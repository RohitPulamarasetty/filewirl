# What becomes true when 1.0.0 is published. Applied by scripts/apply-release-text.py.
# Each edit is (file, text now, text afterwards); every occurrence is replaced.
# New text may use {date} and {isodate} (the publication date).
# The new screenshots wait in v1_0_0/.

PAGES = "website/pages.json"
REPO = "https://github.com/RohitPulamarasetty/filewirl"

EDITS = [
    ("CHANGELOG.md", "The published release is 0.9.0. Builds of this source are 1.0.0 release candidates until it is published.\n",
     "The published release is 1.0.0.\n\n## [1.0.0] - {isodate}\n"),
    ("CHANGELOG.md", "compare/v0.9.0...HEAD\n", f"compare/v1.0.0...HEAD\n[1.0.0]: {REPO}/compare/v0.9.0...v1.0.0\n"),
    ("docs/release-notes-1.0.0.md", "> **Status:** not published.\n\n", ""),
    (PAGES, '        {\n          "heading": "Version 0.9.0, 24 December 2026",', '''        {
          "heading": "Version 1.0.0, {date}",
          "list": [
            "A new design for Studio, Wirl and this website, with larger text and less in the way.",
            "Home is shorter, and All tools is one list by kind of file.",
            "Opening Settings or History no longer resets the tool you were using.",
            "A page range outside the document names the pages the PDF has."
          ],
          "links": [
            [
              "Release 1.0.0 on GitHub",
              "https://github.com/RohitPulamarasetty/filewirl/releases/tag/v1.0.0"
            ]
          ]
        },
        {
          "heading": "Version 0.9.0, 24 December 2026",'''),
]
