# What becomes true when 1.1.0 is published. Applied by scripts/apply-release-text.py.
# Each edit is (file, text now, text afterwards); every occurrence is replaced.
# New text may use {date} and {isodate} (the publication date).

PAGES = "website/pages.json"
REPO = "https://github.com/RohitPulamarasetty/filewirl"

EDITS = [
    ("CHANGELOG.md", "The published release is 1.0.0. Builds of this source are 1.1.0 release candidates until it is published.\n",
     "The published release is 1.1.0.\n\n## [1.1.0] - {isodate}\n"),
    ("CHANGELOG.md", "compare/v1.0.0...HEAD\n", f"compare/v1.1.0...HEAD\n[1.1.0]: {REPO}/compare/v1.0.0...v1.1.0\n"),
    ("docs/release-notes-1.1.0.md", "> **Status:** not published.\n\n", ""),
    ("README.md", "On Windows and Linux it opens from the file manager.",
     "On Windows and Linux, hold Shift while you drag files, or use the file manager's menu."),
    (PAGES, '        {\n          "heading": "Version 1.0.0, 25 December 2026",', '''        {
          "heading": "Version 1.1.0, {date}",
          "list": [
            "PDF tools show every page of a document, with zoom and thumbnails.",
            "Search understands misspelt words.",
            "On Linux, text in scans is read without installing anything, for English.",
            "On Windows and Linux, hold Shift while you drag files to open Wirl.",
            "Compress PDF makes smaller files, and says when a PDF is already compact.",
            "Cropping, Settings and More tools in Wirl work as they should.",
            "Contact sheets show file names in every script."
          ],
          "links": [
            [
              "Release 1.1.0 on GitHub",
              "https://github.com/RohitPulamarasetty/filewirl/releases/tag/v1.1.0"
            ]
          ]
        },
        {
          "heading": "Version 1.0.0, 25 December 2026",'''),
    ("docs/testing-guide.md", "On Windows, right-click a file and choose Quick actions with Filewirl. On Linux, use the file manager menu.",
     "On Windows and Linux, hold Shift while you drag a file, and also try Quick actions with Filewirl in the file manager's menu."),
    # Reading scans on Linux stops needing an installed Tesseract.
    (PAGES, "depend on your computer; on Linux it needs Tesseract installed.",
     "depend on your computer; on Linux English is included and an installed Tesseract adds others."),
    (PAGES, "It uses the recogniser of your system; on Linux, install Tesseract first.",
     "It uses the recogniser of your system. The Linux packages include one for English; install Tesseract for other languages."),
    ("website/guides.json", "An M4A cannot be saved at 96 kHz; it is saved at 48 kHz with a notice.", "M4A and AAC hold at most 48 kHz. A recording with a higher rate is saved at 48 kHz, and the result says so."),
    ("website/guides.json", "or an installed Tesseract on Linux", "or Tesseract on Linux, included for English"),
    ("website/tool-pages/pdf-documents.txt", "and Tesseract on Linux, which you install from your distribution",
     "and Tesseract on Linux, which reads English until you install more"),
    ("website/scripts/tool-pages.mjs", "Needs Tesseract from your distribution, with the languages you read.",
     "English is included. Install Tesseract from your distribution for other languages."),
]
