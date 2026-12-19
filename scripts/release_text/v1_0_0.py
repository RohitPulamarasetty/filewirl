# What becomes true when 1.0.0 is published. Applied by scripts/apply-release-text.py.
# Each edit is (file, text now, text afterwards); every occurrence is replaced.
# New text may use {date} and {isodate} (the publication date).

PAGES = "website/pages.json"
GUIDE = "website/guides.json"
README = "README.md"
INSTALL = "docs/installation.md"
MATRIX = "docs/capability-matrix.md"
ROADMAP = "docs/roadmap.md"
LLMS = "website/llms.txt"
HOME = "website/index.html"

UNSIGNED_NOW = "Filewirl {version} is a preview, and its installers are not signed with a paid Apple or Microsoft certificate."
UNSIGNED = "The installers are not signed with a paid Apple or Microsoft certificate, so the system asks for approval the first time."
NOT_NOW = "No electronic signatures, sharing links or team features."
NOT = "No certificate-based or legally verified e-signatures: a signature added in Filewirl is a picture or typed name on the page. No sharing links or team features."

EDITS = [
    # Documents in the repository.
    ("CHANGELOG.md", "The published release is 0.7.0. Nothing above the 0.7.0 heading has a published installer.", "The published release is 1.0.0."),
    ("CHANGELOG.md", "## [1.0.0] - not published", "## [1.0.0] - {isodate}"),
    ("CHANGELOG.md", "compare/v0.7.0...HEAD", "compare/v1.0.0...HEAD"),
    ("docs/release-notes-1.0.0.md", "> **Status:** not published.\n\n", ""),
    (README, "Preview release 0.7.0", "Release 1.0.0"),
    (README, "desktop app with 72 tools", "desktop app with 87 tools"),
    (README, "It converts HEIC to JPG on a Mac, merges and compresses PDFs,", "It converts HEIC to JPG, merges, signs and compresses PDFs,"),
    (README, "Filewirl 0.7.0 is a preview for all three systems:", "Filewirl 1.0.0 is available for all three systems:"),
    (README, "Preview builds are not notarized or signed", "The installers are not notarized or signed"),
    (README, "| PDFs | Merge, split, reorder, compress, protect and unlock, page numbers, watermarks, images and text in or out |",
     "| PDFs | Merge, split, reorder, compress, sign, fill forms, redact, repair, protect and unlock, page numbers, headers, watermarks, images and text in or out |"),
    (README, "change speed or volume, edit tags |", "change speed or volume, even out loudness, edit tags |"),
    (README, "extract sound or frames, make GIFs |", "extract sound or frames, add sound, convert and add subtitles, make GIFs |"),
    (README, "split and join, QR codes |", "split and join, QR codes and barcodes |"),
    (README, "On a Mac, open the photo in Filewirl, choose Convert images and pick JPEG. Filewirl 0.7.0 does not open HEIC on Windows or Linux.",
     "Open the photo in Filewirl, choose Convert images and pick JPEG. This works on macOS, and on Linux with the system's libheif. On Windows it needs a `libheif.dll` you add beside the program."),
    (README, "It does not edit the text of a PDF or sign it.", "It can also sign, fill forms in and redact PDFs; a signature is a picture or typed name, not a certificate. It does not edit a PDF's existing text."),
    (README, "Filewirl 0.7.0 cannot open H.264 or HEVC video, which most phones record, on Windows or Linux.",
     "H.264 and HEVC video, which most phones record, opens on Windows through Windows' own decoders or an installed FFmpeg (HEVC needs Microsoft's HEVC Video Extensions), and on Linux through an installed FFmpeg."),
    (README, "Preview builds are not notarized by Apple", "The installers are not notarized by Apple"),
    (README, "## Not released yet\n\nThe source is ahead of the published installers. Nothing here is in a download:\n\n- [1.0.0](docs/release-notes-1.0.0.md), with 87 tools.",
     "## What's new\n\nSee the [1.0.0 release notes](docs/release-notes-1.0.0.md) and the [changelog](CHANGELOG.md)."),
    (README, "0.7.0 builds on the full review of every tool: your data, documents, photos and audio keep what they held, and Filewirl appears under Open With. A stable 1.0 follows once Windows and Linux have had real-world testing and the packages are signed.",
     "Next: hands-on testing on Windows and Linux desktops, and signed packages."),
    (INSTALL, "published release, Filewirl 0.7.0.", "published release, Filewirl 1.0.0."),
    (INSTALL, "Preview builds are not notarized by Apple", "The installers are not notarized by Apple"),
    (MATRIX, "The published release is 0.7.0. This table describes the source, which is ahead of it:", "The published release is 1.0.0. New in 1.0.0:"),
    (MATRIX, "## Released and not released", "## Releases"),
    (MATRIX, "- **From 1.0.0, not published:** HEIC", "- HEIC"),
    (MATRIX, "; 0.7.0 opens HEIC on macOS only;", ";"),
    (ROADMAP, "published release. Some items already exist in unreleased source: see the\n[1.0.0 notes](release-notes-1.0.0.md).",
     "published release, 1.0.0: see its [notes](release-notes-1.0.0.md)."),
    (ROADMAP, "## Before 1.0", "## Still open"),
    (ROADMAP, "- Editing or signing PDF content, and permanent PDF redaction.", "- Editing a PDF's existing text, certificate-based signing and signature validation."),
    (ROADMAP, "- HEIC and HEIF on Windows and Linux.\n", "- HEIC and HEIF on Windows without adding a library.\n"),
    (ROADMAP, "- Barcodes other than QR codes.\n", ""),
    ("assets/badges/release.svg", "Preview: 0.7.0", "Release: 1.0.0"),

    # Download page data and pages.
    ("website/downloads.json", "Video tools here open WebM and MKV, not the H.264 or HEVC video most phones record.\",\n      \"unavailable\": \"The Windows",
     "Phone video opens through Windows’ own decoders or an installed FFmpeg; HEVC needs Microsoft’s HEVC Video Extensions.\",\n      \"unavailable\": \"The Windows"),
    ("website/downloads.json", "Video tools here open WebM and MKV, not the H.264 or HEVC video most phones record.\",\n      \"unavailable\": \"The Linux",
     "Phone video (H.264 or HEVC) needs an installed FFmpeg.\",\n      \"unavailable\": \"The Linux"),
    ("website/download.html", "0.7.0 preview for", "0.7.0 for"),
    ("website/download.html", "Every release is a preview.", "The installers are not signed with a paid certificate."),
    ("website/features.json", "such as HEIC (macOS only) and MP4, say so.", "such as HEIC and MP4, say so."),
    (HOME, "Common images (including HEIC on macOS)", "Common images (including HEIC on macOS and on Linux with libheif)"),
    (HOME, "On Windows and Linux Filewirl cannot open H.264 or HEVC video, which includes most phone recordings.",
     "H.264 and HEVC video, which includes most phone recordings, opens on Windows through Windows’ own decoders or an installed FFmpeg, and on Linux through an installed FFmpeg."),
    (HOME, "It is a preview: the installers", "The installers"),
    (HOME, "What changed in each published preview release.", "What changed in each published release."),

    # llms.txt.
    (LLMS, "version 0.7.0 is a public preview for", "version 1.0.0 is available for"),
    (LLMS, "There is no 1.0 release yet. ", ""),
    (LLMS, "HEIC/HEIF opens and saves on macOS only, through the system codec.",
     "HEIC/HEIF opens and saves on macOS through the system codec, on Linux with the system's libheif, and on Windows with a libheif.dll you add."),
    (LLMS, "properties, and saving pages as PNG or JPEG.",
     "properties, saving pages as PNG or JPEG, signing (a picture or typed name, not a certificate), filling forms, redaction, headers and footers, image watermarks, page resizing, size targets and repair."),
    (LLMS, "soundtracks can be saved from video; GIF and frame export.",
     "soundtracks can be saved from video; GIF and frame export; sound can be added to a video; subtitles can be converted, extracted and added; media metadata can be removed."),
    (LLMS, "Public builds cannot write H.264 or HEVC video, and on Windows and Linux cannot read it either, which includes most phone recordings.",
     "Filewirl ships no H.264 or HEVC codec of its own: macOS and Windows use the system's, and Linux an installed FFmpeg."),
    (LLMS, "splitting and joining large files.", "splitting and joining large files, and making and reading barcodes."),
    (LLMS, "lossy JPEG XL, HEIC on Windows/Linux and offline AI enhancement.", "lossy JPEG XL, certificate signatures, PDF/A and offline AI enhancement."),

    # Comparisons, documentation, questions and changelog.
    (PAGES, "Filewirl {version} is a desktop preview, not a browser or phone app. OCR, certificate signatures and AI background removal are not available in this release.", "Filewirl {version} is a desktop app, not a browser or phone app. OCR, certificate signatures and AI background removal are not available in this release."),
    (PAGES, "Electronic signatures and signature requests.", "Signature requests sent to other people."),
    (PAGES, NOT_NOW, NOT),
    (PAGES, UNSIGNED_NOW, UNSIGNED),
    (PAGES, "The preview is not signed with a paid certificate", "The installer is not signed with a paid certificate"),
    (PAGES, "\"HEIC photos open and save on macOS only.\"",
     "\"HEIC photos open and save on macOS, and on Linux with the system's libheif. On Windows they need a libheif.dll you add beside the program.\""),
    (PAGES, "On Windows and Linux, H.264 and HEVC video, which includes most phone recordings, cannot be opened. WebM and MKV work.",
     "H.264 and HEVC video, which includes most phone recordings, opens on Windows through Windows' own decoders or an installed FFmpeg, and on Linux through an installed FFmpeg."),
    (PAGES, "Saving M4A, AAC, Apple Lossless, AIFF and CAF uses macOS encoders.",
     "Saving Apple Lossless, AIFF and CAF uses macOS encoders. M4A and AAC can also be saved on Windows, and on Linux with an installed FFmpeg."),
    (PAGES, "The preview installers are not signed", "The installers are not signed"),
    (PAGES, "No. {version} is a preview, and there is no 1.0 release.",
     "{version} is the first 1.0 release. Its installers are not signed, and Windows and Linux are tested by automated checks rather than by hand."),
    (PAGES, "\"On a Mac, yes. On Windows and Linux, HEIC photos and H.264 or HEVC video cannot be opened.\"",
     "\"On a Mac, yes. On Linux, with libheif and FFmpeg installed. On Windows, video usually opens (HEVC needs Microsoft's extension); HEIC photos need a libheif.dll you add.\""),
    (PAGES, "Filewirl Changelog: published preview releases", "Filewirl Changelog: published releases"),
    (PAGES, "What changed in each published Filewirl preview release,", "What changed in each published Filewirl release,"),
    (PAGES, "the latest version is {version}. Each is a preview for testing.", "the latest version is {version}. Versions before 1.0.0 were previews."),
    (PAGES, "\"heading\": \"Version 0.7.0, 13 December 2026\",",
     "\"heading\": \"Version 1.0.0, {date}\",\n     \"list\": [\"15 new tools, 87 in all: sign, fill, redact, resize and repair PDFs, headers and footers, image watermarks, size targets, subtitles, adding sound to video, removing media metadata and barcodes.\", \"HEIC opens on Linux, and phone video (H.264 or HEVC) on Windows and Linux, through what the computer has.\", \"Merging and splitting PDFs keeps bookmarks, form fields and links.\", \"One consistent set of controls on every settings screen.\"],\n     \"links\": [[\"Release 1.0.0 on GitHub\", \"https://github.com/RohitPulamarasetty/filewirl/releases/tag/v1.0.0\"]]\n    },\n    {\n     \"heading\": \"Version 0.7.0, 13 December 2026\","),

    # Task pages that described what 0.7.0 could not do.
    (GUIDE, "\"link\": \"HEIC to JPG on Mac\"", "\"link\": \"HEIC to JPG\""),
    (GUIDE, "HEIC to JPG on Mac — Free Offline Converter", "HEIC to JPG — Free Offline Converter"),
    (GUIDE, "Convert iPhone HEIC photos to JPG or PNG on your Mac, in batches and without uploading them. Free and open source.",
     "Convert iPhone HEIC photos to JPG or PNG on a Mac or Linux computer, in batches and without uploading them. Free and open source."),
    (GUIDE, "Convert HEIC photos to JPG on a Mac", "Convert HEIC photos to JPG"),
    (GUIDE, "macOS 13 or later only. Filewirl does not open HEIC on Windows or Linux.",
     "macOS 13 or later, and Linux with the system's libheif. Windows needs a libheif.dll you add beside the program."),
    (GUIDE, "[\"Why only on a Mac\", \"HEIC relies on patented video technology. Filewirl uses the support built into macOS and does not ship its own copy of that technology.\"]",
     "[\"Why it depends on the system\", \"HEIC relies on patented video technology. Filewirl uses the codec already on your computer and does not ship its own copy of that technology.\"]"),
    (GUIDE, "Filewirl cannot open HEIC there. Export JPEG from the phone, or convert on a Mac.",
     "Linux works once libheif and an HEVC plugin are installed. Windows needs a libheif.dll beside the program; without one, export JPEG from the phone."),
    (GUIDE, "JPEG photos work on every system; HEIC photos open on a Mac only.",
     "JPEG photos work on every system; HEIC photos need a Mac, or Linux with libheif."),
    (GUIDE, "HEIC on macOS", "HEIC where the system supports it"),
    (GUIDE, "On a Mac, yes, including HEIC. On Windows and Linux, HEIC photos cannot be opened in Filewirl.",
     "Yes, including HEIC on a Mac, and on Linux with libheif installed."),
    (GUIDE, "Reads WebM and MKV with open codecs (VP8, VP9). It cannot open the H.264 or HEVC video most phones record",
     "WebM and MKV always; H.264 and HEVC phone video through Windows' own decoders or an installed FFmpeg"),
    (GUIDE, "so in the current release those formats are handled only on a Mac, by Apple's converter.",
     "so Filewirl opens those formats with what your computer already has: Apple's converter, Windows' own codecs or an installed FFmpeg."),
    (GUIDE, "so they need WebM or MKV with open codecs, even on a Mac.", "which opens phone video where your computer can decode it."),
    (GUIDE, "On a Mac, Convert video does, to MP4 or MOV. On Windows and Linux it does not.",
     "Usually. A Mac and Windows open it themselves (HEVC on Windows needs Microsoft's extension), and Linux needs FFmpeg installed."),
    (GUIDE, "M4A, AAC, ALAC, AIFF and CAF use Apple's system encoders on a Mac, so they are not guaranteed elsewhere.",
     "M4A and AAC use the system's encoder on a Mac and on Windows, or an installed FFmpeg. ALAC, AIFF and CAF need a Mac."),
    (GUIDE, "Merging keeps the pages and their content. Bookmarks, fillable form fields and accessibility tags from the sources are not carried into the new file.",
     "Merging keeps bookmarks, form fields, accessibility tags and internal links. Attachments, scripts and page labels are left out, and Filewirl lists what it could not carry over."),
    (GUIDE, "[\"Can I ask for a target size such as 2 MB?\", \"No. You can choose lossless or one of three picture levels only. If the result is still too large, pick the next level down and check that text is readable.\"]",
     "[\"Can I ask for a target size such as 2 MB?\", \"Yes. Use Compress PDF to a size. It lowers picture quality step by step until the file fits, or says that it cannot.\"]"),
    (GUIDE, "\"related\": [\"merge-pdf\", \"compress-images\", \"split-pdf\"]", "\"related\": [\"merge-pdf\", \"compress-images\", \"split-pdf\", \"repair-pdf\", \"redact-pdf\"]"),
    (GUIDE, "\"related\": [\"split-pdf\", \"compress-pdf\", \"images-to-pdf\", \"organize-pdf\"]",
     "\"related\": [\"split-pdf\", \"compress-pdf\", \"organize-pdf\", \"sign-pdf\", \"fill-pdf-form\"]"),
    (GUIDE, "\"related\": [\"audio-converter\", \"compress-images\", \"extract-audio-from-video\"]",
     "\"related\": [\"audio-converter\", \"extract-audio-from-video\", \"subtitle-tools\"]"),
    (GUIDE, "\"related\": [\"verify-file-checksum\", \"batch-rename-files\", \"compress-images\", \"qr-code-generator\"]",
     "\"related\": [\"verify-file-checksum\", \"batch-rename-files\", \"qr-code-generator\", \"barcode-generator\"]"),
    (GUIDE, "\"related\": [\"find-duplicate-files\", \"verify-file-checksum\", \"convert-images\"]",
     "\"related\": [\"find-duplicate-files\", \"verify-file-checksum\", \"barcode-generator\"]"),

    (GUIDE, "\"related\": [\"merge-pdf\", \"split-pdf\", \"add-pdf-page-numbers\"]", "\"related\": [\"merge-pdf\", \"split-pdf\", \"add-pdf-page-numbers\", \"repair-pdf\"]"),

    (GUIDE, "\"related\": [\"audio-converter\", \"video-converter\", \"zip-and-7z\"]", "\"related\": [\"audio-converter\", \"video-converter\", \"subtitle-tools\"]"),

    (GUIDE, "Save MP3, WAV, FLAC or Opus on any system, and M4A on a Mac.", "Save MP3, WAV, FLAC or Opus on any system, and M4A on a Mac or Windows."),
    (GUIDE, "trim it and set the quality. M4A on a Mac. Nothing is uploaded.", "trim it and set the quality. M4A on a Mac or Windows. Nothing is uploaded."),
    (GUIDE, "MP3, WAV, FLAC and Opus on every system; M4A, AAC, ALAC, AIFF and CAF use macOS system encoders and are not guaranteed elsewhere",
     "MP3, WAV, FLAC and Opus on every system; M4A and AAC on macOS and Windows, or with an installed FFmpeg; ALAC, AIFF and CAF on macOS"),

    # The keyword map follows the pages.
    ("docs/upgrade/keyword-map.md", "206 queries mapped to 49 existing pages.", "224 queries mapped to 55 existing pages."),
    ("docs/upgrade/keyword-map.md", "| Mac only; say so |", "| Say which systems open HEIC |"),
]


def guide(slug, group, link, title, description, heading, lede, facts, steps, details, questions, related):
    return dict(slug=slug, group=group, link=link, title=title, description=description, heading=heading, lede=lede,
                facts=facts, steps=steps, details=details, questions=questions, related=related)


ALL_SYSTEMS = ["Runs on", "macOS, Windows and Linux"]

GUIDES = [
    guide(
        "sign-pdf", "PDF", "Sign a PDF", "Sign a PDF Offline — Free, Without Uploading",
        "Draw, type or upload a signature and place it on a PDF on your own computer. A visual signature, not a certificate one. Free and open source.",
        "Sign a PDF without uploading it",
        "Put your signature, a date or a short note on a form or contract that someone sent you.",
        [["Adds", "Signatures, initials, dates, text, pictures, highlights and notes"], ["Kind of signature", "Visual only, not a certificate signature"], ALL_SYSTEMS],
        ["Add the PDF and choose Sign and add to PDF.", "Draw, type or upload your signature and drag it into place on the page.", "Save a new copy and check it before you send it."],
        [["What a visual signature is", "It is a picture or typed name on the page. It does not prove who signed or show later changes, so use a certificate signing service when the recipient requires that."],
         ["Saved signatures", "A signature is kept on your computer only if you choose to keep it, and you can delete it again."]],
        [["Is my document uploaded to be signed?", "No. The page is drawn and the signature is added by the app on your computer."],
         ["Will an existing digital signature stay valid?", "No. Any edit breaks a certificate signature, and Filewirl warns you before you change such a file."]],
        ["fill-pdf-form", "redact-pdf", "protect-pdf"],
    ),
    guide(
        "fill-pdf-form", "PDF", "Fill a PDF form", "Fill a PDF Form Offline — Free and Private",
        "Fill text boxes, tick boxes and lists in a PDF form on your computer, then flatten it if you like. Nothing is uploaded. Free and open source.",
        "Fill in a PDF form on your computer",
        "Complete applications and paperwork that hold personal details without handing them to a website.",
        [["Fills", "Text boxes, tick boxes, option buttons and lists"], ["Saves", "A new PDF, editable or flattened"], ALL_SYSTEMS],
        ["Add the form and choose Fill PDF form.", "Type into the fields that Filewirl finds.", "Flatten if the answers should no longer change, then save."],
        [["Forms that do not work", "Forms built only with Adobe's XFA technology are refused. Buttons, signature fields and password fields are not filled."],
         ["Flattening", "Flattening turns the answers into page content, which is useful before sending a finished form to someone else."]],
        [["What if the PDF has no fields to click?", "Use Sign and add to PDF to type text anywhere on the page instead."],
         ["Are the values I type stored anywhere?", "Only in the new PDF that you save."]],
        ["sign-pdf", "redact-pdf", "merge-pdf"],
    ),
    guide(
        "redact-pdf", "PDF", "Redact a PDF", "Redact a PDF Offline — Remove Text for Good",
        "Black out names, numbers and pictures in a PDF so the content underneath is removed, not just covered. Runs on your computer. Free.",
        "Redact a PDF so the text is really gone",
        "Share a statement or record without the account number, address or name that others should not read.",
        [["Removes", "Whatever lies under the areas you mark"], ["Marked pages", "Saved as pictures, so their text is no longer selectable"], ALL_SYSTEMS],
        ["Add the PDF and choose Redact PDF.", "Draw boxes over everything that must disappear, on every page where it appears.", "Save, then open the copy and read it through."],
        [["What else is removed", "The new file drops document information, bookmarks, attachments, forms, links and notes, so hidden copies of the text do not travel with it."],
         ["The limit to remember", "Only marked areas are removed. The same name on another page stays unless you mark it there as well."]],
        [["Can the hidden text be copied out afterwards?", "No. A marked page is replaced by a picture of the page with the areas painted over."],
         ["Does it search for words to redact?", "No. You mark each area yourself, and there is no text recognition."]],
        ["sign-pdf", "blur-and-redact-photos", "protect-pdf"],
    ),
    guide(
        "repair-pdf", "PDF", "Repair a PDF", "Repair a Damaged PDF Offline — Free Tool",
        "Rebuild a PDF that will not open and save the pages that can still be read, on your own computer. Lost data cannot be recovered.",
        "Repair a PDF that will not open",
        "For a download that was cut short or a file that a reader reports as damaged.",
        [["Rebuilds", "A lost or wrong index and a destroyed page list"], ["Saves", "A new file; the damaged one is left as it is"], ALL_SYSTEMS],
        ["Add the damaged file and choose Repair PDF.", "Run it and read how many pages came back.", "Open the new copy and compare it with what you expected."],
        [["What cannot be fixed", "Bytes that are missing are gone. A file cut off part-way can give pages that look blank because their fonts or pictures were in the lost part."],
         ["Warnings", "The result names pages with missing content, fonts or pictures and says when the page order may have changed."]],
        [["Will it always work?", "No. It recovers what is still in the file, and some files hold nothing readable."],
         ["Can it remove a forgotten password?", "No. Repair is for damaged files, and a protected PDF still needs its password."]],
        ["compress-pdf", "merge-pdf", "unlock-pdf"],
    ),
    guide(
        "barcode-generator", "Files and utilities", "Barcode generator", "Offline Barcode Generator and Reader — Free",
        "Make EAN, UPC, Code 128, Data Matrix and PDF417 barcodes as PNG or SVG, or read them from pictures, on your own computer.",
        "Make and read barcodes offline",
        "Label stock, prepare a sample or check what a photographed barcode says.",
        [["Makes", "Code 128, Code 39, EAN-13, EAN-8, UPC-A, ITF, Data Matrix and PDF417"], ["Saves", "PNG or SVG; reading saves the values as text"], ALL_SYSTEMS],
        ["Choose Make barcodes.", "Pick the kind and type a value, or give a list with one value on each line.", "Save the pictures and test one with your scanner."],
        [["Check digits", "For EAN and UPC codes the check digit is calculated, or verified when you type it, and each code is read back before it is saved."],
         ["Reading from pictures", "Read barcodes needs a sharp and fairly straight picture. Glare and steep angles can stop it."]],
        [["Can I use these numbers to sell products?", "A barcode only draws a number. Retail numbers are issued by GS1, and Filewirl does not provide them."],
         ["Does it make QR codes too?", "Yes, with the separate QR code tools."]],
        ["qr-code-generator", "batch-rename-files", "images-to-pdf"],
    ),
    guide(
        "subtitle-tools", "Audio, video and archives", "Subtitle converter", "Subtitle Converter and Extractor — Offline",
        "Convert SRT, VTT and ASS subtitles, shift their timing, save them out of a video or add them to one. Runs on your computer.",
        "Convert, extract and add subtitles",
        "Fix captions that run late, or keep the words from a video in a file of their own.",
        [["Formats", "SRT, WebVTT and ASS or SSA"], ["Adding", "Into MKV or WebM without re-encoding the picture"], ALL_SYSTEMS],
        ["Choose Convert, Extract or Add subtitles.", "Add your files, and enter a shift in seconds if the timing is off.", "Save the new file and play a few lines to check it."],
        [["Styling", "Converting away from ASS keeps the words and timing only, and Filewirl says so when it happens."],
         ["Picture subtitles", "Subtitles from discs and broadcasts are images. They cannot be turned into text, because there is no text recognition."]],
        [["Can it burn subtitles into the picture?", "No. They are added as a track that the player can turn on or off."],
         ["Can it extract captions from any MP4?", "The usual MP4 subtitle kind needs an installed FFmpeg; the bundled engine says when it cannot read a track."]],
        ["video-converter", "extract-audio-from-video", "audio-converter"],
    ),
]

KEYWORDS = [
    (query, "Transactional", slug, role, need, "P2")
    for slug, need, queries in [
        ("sign-pdf", "Visual signature only; say so", ["sign pdf offline", "add signature to pdf without uploading", "draw signature on pdf free"]),
        ("fill-pdf-form", "AcroForm only; flatten", ["fill pdf form offline", "fill pdf form without uploading", "flatten filled pdf form"]),
        ("redact-pdf", "Removal and its limits", ["redact pdf offline", "black out text in pdf permanently", "redact pdf without uploading"]),
        ("repair-pdf", "What cannot be recovered", ["repair damaged pdf offline", "fix pdf that will not open", "recover pages from corrupted pdf"]),
        ("barcode-generator", "Kinds and limits", ["offline barcode generator", "ean 13 barcode maker free", "read barcode from image offline"]),
        ("subtitle-tools", "Formats and limits", ["convert srt to vtt offline", "extract subtitles from video", "add subtitles to mkv without re-encoding"]),
    ]
    for role, query in zip(["primary", "supporting", "supporting"], queries)
]
