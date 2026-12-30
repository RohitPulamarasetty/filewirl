# What becomes true when 1.2.0 is published. Applied by scripts/apply-release-text.py.
# Each edit is (file, text now, text afterwards); every occurrence is replaced.
# New text may use {date} and {isodate} (the publication date).

PAGES = "website/pages.json"
REPO = "https://github.com/RohitPulamarasetty/filewirl"

EDITS = [
    ("CHANGELOG.md", "The published release is 1.1.1. Builds of this source are 1.2.0 release candidates until it is published.\n",
     "The published release is 1.2.0.\n\n## [1.2.0] - {isodate}\n"),
    ("CHANGELOG.md", "compare/v1.1.1...HEAD\n", f"compare/v1.2.0...HEAD\n[1.2.0]: {REPO}/compare/v1.1.1...v1.2.0\n"),
    ("docs/release-notes-1.2.0.md", "> **Status:** not published.\n\n", ""),
    (PAGES, '''        {
          "heading": "Tools and formats",
          "paragraphs": [
            "The counts''', '''        {
          "heading": "Adding files",
          "list": [
            "Drop one file, many files or a folder on any page. Files that belong to the open page are added; everything else goes to the tools that open it.",
            "The bar at the top of each page shows what is chosen. Open it to take one file off, or use Clear and Add.",
            "A damaged file is left out and named. The others still open."
          ]
        },
        {
          "heading": "What Filewirl remembers",
          "paragraphs": [
            "A tool keeps its settings while you look at another page. When you close Filewirl, it forgets the chosen files, tool settings and passwords. It remembers your theme and other preferences, favourite and recent tools, saved signatures, and History if that is on."
          ]
        },
        {
          "heading": "Tools and formats",
          "paragraphs": [
            "The counts'''),
    (PAGES, '''        {
          "heading": "Version 1.1.1, 30 December 2026",''', '''        {
          "heading": "Version 1.2.0, {date}",
          "list": [
            "Every tool keeps its settings while you look at another page.",
            "Wirl looks the same on macOS, Windows and Linux, and its centre fits long names.",
            "Every section page shows the chosen files, and dropped files reach the right tools.",
            "A security update for Linux."
          ],
          "links": [
            [
              "Release 1.2.0 on GitHub",
              "https://github.com/RohitPulamarasetty/filewirl/releases/tag/v1.2.0"
            ]
          ]
        },
        {
          "heading": "Version 1.1.1, 30 December 2026",'''),
]
