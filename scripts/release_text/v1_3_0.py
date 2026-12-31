# What becomes true when 1.3.0 is published. Applied by scripts/apply-release-text.py.
# Each edit is (file, text now, text afterwards); every occurrence is replaced.

GUIDE = "website/guides.json"
IMAGES = "website/tool-pages/images.txt"
PAGES = "website/pages.json"
PDFS = "website/tool-pages/pdf-documents.txt"

REPO = "https://github.com/RohitPulamarasetty/filewirl"

EDITS = [
    ("CHANGELOG.md", "The published release is 1.2.0. Builds of this source are 1.3.0 release candidates until it is published.\n",
     "The published release is 1.3.0.\n\n## [1.3.0] - {isodate}\n"),
    ("CHANGELOG.md", "compare/v1.2.0...HEAD\n", f"compare/v1.3.0...HEAD\n[1.3.0]: {REPO}/compare/v1.2.0...v1.3.0\n"),
    ("docs/release-notes-1.3.0.md", "> **Status:** not published.\n\n", ""),
    (GUIDE, "Pictures can be up to 150 million pixels and 30,000 pixels on a side.",
     "Pictures can be up to 268 million pixels on a computer with 4 GB of memory, 536 million with 8 GB and more above that, and 65,535 pixels on a side."),
    (GUIDE, "Up to 150 million pixels and 30,000 pixels on a side.",
     "Up to 268 million pixels, or more with over 4 GB of memory, and 65,535 pixels on a side."),
    (GUIDE, "12,000 pixels, or larger than 100 million pixels in all", "30,000 pixels, or larger than 200 million pixels in all"),
    (IMAGES, "150 megapixel limit", "picture size limit"),
    (IMAGES, "“This image stores more than 8 bits per colour” = the chosen format would have to be saved with fewer colours than the file has. Save as JPG, WebP, AVIF or HEIC, which always hold 8 bits. | ", ""),
    (IMAGES, "“A selected metadata field is too large or has an unsupported value” = one of the groups you wanted to keep can't be copied safely. Turn that group off. | ", ""),
    (PDFS, "up to 1,000 pages are exported at once", "up to 50,000 pages are exported at once"),
    (PDFS, "“Choose a readable PNG or JPEG picture up to 8192 pixels a side” = convert or resize the logo first. | ", ""),
    (IMAGES, " | “ICO images must fit within 256 pixels” = choose icon sizes, or use Create icons.", ""),
    (IMAGES, " | “ICO images must fit within 256 pixels” = choose sizes up to 256.", ""),
    (GUIDE, "Each input can be up to 1 GB.", "Each PDF can be up to 1 GB on a computer with 4 GB of memory, and more above that."),
    (GUIDE, "Each PDF can be up to 1 GB, and password-protected", "Each PDF can be up to 1 GB, or more on a computer with over 4 GB of memory, and password-protected"),
    ("website/tool-pages/data-media-files.txt", "one job saves up to 3,000 pictures", "one job saves up to 99,999 pictures"),
    ("website/tool-pages/data-media-files.txt", "“This archive looks like a compression bomb” = a tiny file would unpack to an enormous one, so Filewirl stopped.",
     "“This archive expands to more than 64 GB and to over 1,000 times its own size” = a tiny file would unpack to an enormous one, so Filewirl stopped."),
    (PAGES, '''        {
          "heading": "Version 1.2.0, 30 December 2026",''', '''        {
          "heading": "Version 1.3.0, {date}",
          "list": [
            "The largest picture depends on the computer's memory: 268 million pixels with 4 GB, and more above that.",
            "Print, HDR and 16-bit pictures, and unusual colour profiles, open in every image tool.",
            "All parts of a joined .gz file are unpacked. Earlier versions kept only the first.",
            "Text in Indian scripts and Arabic keeps its shape in PDFs, watermarks and SVGs.",
            "ZIP archives from Windows with files over 2 GB open, and archives over 64 GB can be made.",
            "A selection can hold 10,000 files.",
            "On the Mac, the card with a result is no longer cut off."
          ],
          "links": [
            [
              "Release 1.3.0 on GitHub",
              "https://github.com/RohitPulamarasetty/filewirl/releases/tag/v1.3.0"
            ]
          ]
        },
        {
          "heading": "Version 1.2.0, 30 December 2026",'''),
]
