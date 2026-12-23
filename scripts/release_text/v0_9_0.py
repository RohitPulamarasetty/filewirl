# What becomes true when 0.9.0 is published. Applied by scripts/apply-release-text.py.
# Each edit is (file, text now, text afterwards); every occurrence is replaced.
# New text may use {date} and {isodate} (the publication date).

PAGES = "website/pages.json"
GUIDE = "website/guides.json"
TOOLS = "website/tool-pages/pdf-documents.txt"
README = "README.md"
MATRIX = "docs/capability-matrix.md"
ROADMAP = "docs/roadmap.md"

SCANS_NOW = "Scanned pages stay pictures: Filewirl does not read text from them (OCR)."
SCANS = "Read text in scans uses your system's recogniser, so its languages and accuracy depend on your computer; on Linux it needs Tesseract installed."

EDITS = [
    # Documents in the repository.
    ("CHANGELOG.md", "The published release is 0.8.0. Builds of this source are 0.9.0 release candidates until it is published.\n",
     "The published release is 0.9.0.\n\n## [0.9.0] - {isodate}\n"),
    ("CHANGELOG.md", "compare/v0.8.0...HEAD", "compare/v0.9.0...HEAD"),
    ("docs/release-notes-0.9.0.md", "> **Status:** not published.\n\n", ""),
    ("docs/capability-matrix.md", "Coming in 0.9.0:\n", "New in 0.9.0:\n"),
    (README, 'alt="Release 0.8.0"', 'alt="Release 0.9.0"'),
    (README, "desktop app with 87 tools", "desktop app with 89 tools"),
    (README, "Filewirl 0.8.0 is available for all three systems:", "Filewirl 0.9.0 is available for all three systems:"),
    (README, "page numbers, headers, watermarks, images and text in or out |", "page numbers, headers, watermarks, several pages per sheet, booklets, text from scans, images and text in or out |"),
    (README, "### Does it have OCR or AI background removal?\n\nNo. Neither is built yet.",
     "### Does it have OCR or AI background removal?\n\nRead text in scans turns scanned PDFs and pictures into searchable PDFs or text. It uses the recogniser of your system: Vision on macOS, Windows' own on Windows and an installed Tesseract on Linux. There is no background removal."),
    (README, "See the [0.8.0 release notes](docs/release-notes-0.8.0.md)", "See the [0.9.0 release notes](docs/release-notes-0.9.0.md)"),
    (MATRIX, "The published release is 0.8.0. New in 0.8.0:\n",
     "The published release is 0.9.0. New in 0.9.0: Read text in scans and Pages per sheet. See the [0.9.0 notes](release-notes-0.9.0.md). New in 0.8.0:\n"),
    (ROADMAP, "published release, 0.8.0: see its [notes](release-notes-0.8.0.md).", "published release, 0.9.0: see its [notes](release-notes-0.9.0.md)."),
    (ROADMAP, "- Text recognition (OCR) for scans and pictures.\n", ""),
    # The website.
    (PAGES, SCANS_NOW, SCANS),
    (PAGES, '"OCR, repair, PDF/A, signing and translation are offered."', '"PDF/A, certificate signing and translation are offered."'),
    (PAGES, '"OCR",\n                "No",\n                "Yes"', '"OCR",\n                "Yes, with your system\'s recogniser",\n                "Yes"'),
    (PAGES, "LibreOffice to edit a document in its original layout, or PDF24 Creator for OCR on Windows.", "or LibreOffice to edit a document in its original layout."),
    (PAGES, "It does not include OCR, certificate signatures or AI background removal.", "It does not include certificate signatures or AI background removal."),
    (PAGES, "It can organise, compress and convert scans, but it does not turn them into text (OCR).",
     "Yes. Read text in scans makes a searchable PDF, or saves the words as text or a Word document. It uses the recogniser of your system; on Linux, install Tesseract first."),
    (PAGES, '        {\n          "heading": "Version 0.8.0, 23 December 2026",', '''        {
          "heading": "Version 0.9.0, {date}",
          "list": [
            "Read text in scans: searchable PDFs, text or Word documents from scans and pictures, offline.",
            "Pages per sheet: 2 to 16 PDF pages on each sheet, or a booklet to fold.",
            "Photos with their own colour profile convert to AVIF, HEIC, GIF, BMP, JXL and ICO.",
            "Previews never hold up a save, and impossible settings are explained before anything runs."
          ],
          "links": [
            [
              "Release 0.9.0 on GitHub",
              "https://github.com/RohitPulamarasetty/filewirl/releases/tag/v0.9.0"
            ]
          ]
        },
        {
          "heading": "Version 0.8.0, 23 December 2026",'''),
    (TOOLS, "give no text, because there is no OCR", "give no text; use Read text in scans for those"),
    (GUIDE, "No. A picture of a page stays a picture; Filewirl does not do text recognition.", "Not by itself: a picture of a page stays a picture. Run Read text in scans on the PDF to make it searchable."),
    (GUIDE, "OCR. A scanned page is a picture, so there is no text to extract", "Scans, which are pictures. Use Read text in scans for those"),
    (GUIDE, "No. There is no OCR in Filewirl yet, so text inside a picture of a page cannot be extracted.", "Not this tool, which saves text that is already in the file. Read text in scans does."),
    (GUIDE, "You mark each area yourself, and there is no text recognition.", "You mark each area yourself."),
    (GUIDE, "They cannot be turned into text, because there is no text recognition.", "They cannot be turned into text here."),
    ("website/llms.txt", "legacy .doc and .ppt files, OCR, camera RAW,", "legacy .doc and .ppt files, camera RAW,"),
    # The keyword map follows the pages.
    ("docs/upgrade/keyword-map.md", "228 queries mapped to 55 existing pages.", "234 queries mapped to 57 existing pages."),
    ("docs/upgrade/keyword-map.md", "missing feature (OCR, RAR,", "missing feature (RAR,"),
]


def guide(slug, group, link, title, description, heading, lede, facts, steps, details, questions, related):
    return dict(slug=slug, group=group, link=link, title=title, description=description, heading=heading, lede=lede,
                facts=facts, steps=steps, details=details, questions=questions, related=related)


ALL_SYSTEMS = ["Runs on", "macOS, Windows and Linux"]

GUIDES = [
    guide(
        "scan-to-searchable-pdf", "PDF", "Scan to searchable PDF", "Make a Scanned PDF Searchable Offline — Free OCR",
        "Turn scanned PDFs, photos and screenshots into a searchable PDF, text or a Word document on your own computer. Nothing is uploaded.",
        "Make a scanned PDF searchable",
        "Find a word in an old contract, or copy a paragraph from a photo of a page, without sending it to a website.",
        [["Reads", "PDF, PNG, JPEG, WebP, HEIC, AVIF, TIFF, BMP and GIF"], ["Saves", "Searchable PDF, TXT, Markdown, Word or JSON"], ["Recogniser", "Your system's: Vision on macOS, Windows' own, or an installed Tesseract on Linux"]],
        ["Add the scan or picture and choose Read text in scans.", "Keep PDF to get a searchable copy, or pick a text format. Choose the language if Automatic gets it wrong.", "Save, then search the copy for a word you can see on the page."],
        [["What a searchable PDF is", "The page looks the same. The words are added invisibly over the picture, so you can search, select and copy them. Pages that already have text are kept as they are."],
         ["What affects accuracy", "Sharp, straight scans with dark print read best. Handwriting, stamps and faint copies often go wrong, so check names and numbers."]],
        [["Which languages can it read?", "The ones your system offers. The list in the app shows them, and on Windows and Linux you can add more to the system."],
         ["Is the scan uploaded?", "No. Reading happens on your computer and works without an internet connection."]],
        ["pdf-to-text", "compress-pdf", "images-to-pdf"],
    ),
    guide(
        "pdf-pages-per-sheet", "PDF", "PDF pages per sheet", "Multiple PDF Pages per Sheet and Booklets — Free",
        "Put 2, 4, 6, 8, 9 or 16 PDF pages on one sheet, or make a booklet to print and fold, on your own computer. Free and open source.",
        "Put several PDF pages on one sheet",
        "Print slides as a handout, save paper on a long report or fold a small booklet.",
        [["Layouts", "2, 4, 6, 8, 9 or 16 pages per sheet, or a booklet"], ["Paper", "A4, A3 or Letter"], ALL_SYSTEMS],
        ["Add the PDF and choose Pages per sheet.", "Pick how many pages go on a sheet, or Booklet, and set the paper and spacing.", "Save the new PDF and print it at actual size."],
        [["Printing a booklet", "Print on both sides and flip on the short edge, then fold the stack in the middle. Blank places are added when the page count is not a multiple of four."],
         ["What is carried over", "Text stays text and pictures keep their quality. Links, bookmarks and form fields are not carried over, but what is filled in stays visible."]],
        [["Can I use only some pages?", "Yes. Type page numbers or ranges such as 1-8, or leave the field empty for all pages."],
         ["Does it change my PDF?", "No. The sheets are saved as a new file."]],
        ["merge-pdf", "add-pdf-page-numbers", "split-pdf"],
    ),
]

# Existing guides that point to the new ones.
RELATED = {
    "scan-to-searchable-pdf": ["pdf-to-text", "images-to-pdf", "convert-documents"],
    "pdf-pages-per-sheet": ["merge-pdf", "organize-pdf", "convert-presentations"],
}

KEYWORDS = [
    (query, "Transactional", slug, role, need, "P2")
    for slug, need, queries in [
        ("scan-to-searchable-pdf", "System recogniser; accuracy limits", ["make scanned pdf searchable offline", "ocr pdf free without uploading", "copy text from scanned document"]),
        ("pdf-pages-per-sheet", "Layouts and booklet printing", ["multiple pdf pages on one sheet", "make booklet from pdf free", "print 4 pdf pages per page"]),
    ]
    for role, query in zip(["primary", "supporting", "supporting"], queries)
]
