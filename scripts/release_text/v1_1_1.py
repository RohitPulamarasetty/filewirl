# What becomes true when 1.1.1 is published. Applied by scripts/apply-release-text.py.
# Each edit is (file, text now, text afterwards); every occurrence is replaced.
# New text may use {date} and {isodate} (the publication date).

PAGES = "website/pages.json"
REPO = "https://github.com/RohitPulamarasetty/filewirl"

EDITS = [
    ("CHANGELOG.md", "The published release is 1.1.0. Builds of this source are 1.1.1 release candidates until it is published.\n",
     "The published release is 1.1.1.\n\n## [1.1.1] - {isodate}\n"),
    ("CHANGELOG.md", "compare/v1.1.0...HEAD\n", f"compare/v1.1.1...HEAD\n[1.1.1]: {REPO}/compare/v1.1.0...v1.1.1\n"),
    ("docs/release-notes-1.1.1.md", "> **Status:** not published.\n\n", ""),
    (PAGES, '''        {
          "heading": "Version 1.1.0, 29 December 2026",''', '''        {
          "heading": "Version 1.1.1, {date}",
          "list": [
            "Wirl appears on Linux desktops that use Wayland.",
            "A silent uninstall on Windows 11 finishes while Filewirl is open.",
            "Compress in Wirl on the Mac accepts ordinary phone photos.",
            "Studio's Home page rests when nothing is happening."
          ],
          "links": [
            [
              "Release 1.1.1 on GitHub",
              "https://github.com/RohitPulamarasetty/filewirl/releases/tag/v1.1.1"
            ]
          ]
        },
        {
          "heading": "Version 1.1.0, 29 December 2026",'''),
]
