"""What test-studio-real.py must type, do and expect, tool by tool.

VALUES   what a person would type into a field, or a sensible number for it.
AFTER    what a setting needs before it can show anything: a password for a
         protected copy, a picture for a picture watermark.
EXPECTED every result that is allowed to be a refusal, a failure or the same
         file, with the reason. Anything else the test flags fails the run,
         and so does an entry here that no longer happens.
"""
import re
import time

# (tools, field, value): the first that fits is used.
VALUES = [
    ("video-.*|audio-.*", r"^Start$", "0:01"), ("video-.*|audio-.*", r"^End$", "0:01.5"),
    ("video-frames", r"^(At|From)$", "0:01"), ("video-frames", r"^To$", "0:00.6"),
    ("video-convert", r"^(Top|Bottom|Left|Right)$", "40"), ("video-convert", r"^Largest size$", "0.1"),
    ("pdf-crop", r"^(Top|Bottom|Left|Right)$", "24"),
    ("crop", r"^Crop (width|height)$", "300"), ("crop", r"^[XY]$", "40"),
    ("resize", r"^(Width|Height) \(px\)$", "500"),
    ("subtitle-.*", r"^Move the times by$", "1.5"), ("subtitle-add", r"^Language$", "fra"),
    ("batch-rename", r"^Cut from the (start|end)$", "3"), ("batch-rename", r"^Find$", "h"),
    ("sheet-edit", r"^Find$", "n"), ("sheet-edit", r"^Value$", "12"),
    ("file-split", r"^Part size$", "0.05"), ("pdf-split", r"^Largest file$", "0.05"), ("pdf-split", r"^Pages per file$", "2"),
    ("batch-rename", r"^Pattern$", "trip-{n}"),
    ("pdf-target-size", r"^Maximum size$", "0.4"),
    ("pdf-number", r"^Format$", "Page {n} of {total}"),
    ("checksum", r"^Expected checksum$", "0" * 64),
    (".*", r"Icon sizes", "24, 48"), (".*", r"^Maximum size$", "60"),
    (".*", r"File name", "chosen name"), (".*", r"Pages", "2-3"), (".*", r"Length of each part", "2"), (".*", r"HEX|hex", "#3366cc"),
    (".*", r"Bitrate", "900"), (".*", r"^(New |Owner )?[Pp]assword|Confirm", "s3cret-test"), (".*", r"Year", "2024"), (".*", r"Track", "3"),
    (".*", r"Words to find", "page"), (".*", r"Date", "23 December 2026"), (".*", r"page numbers", "2"), (".*", r"Range", "1-2"), (".*", r"Search", "Item"),
]


def value_for(tool, name, default=None):
    return next((v for t, n, v in VALUES if re.fullmatch(t, tool) and re.search(n, name)), default)


def password(s):
    for field in ("Password", "Confirm"):
        c = next((c for c in s.controls("settings") if c["kind"] == "password" and c["name"].startswith(field)), None)
        if c:
            s.fill(c["name"], "s3cret-test", exact=True)


def add_mark(s):
    """Puts one more mark on the page, in the colour and thickness chosen for the next one."""
    if s.find("Add in the middle of the page", "settings"):
        s.press("Add in the middle of the page", "settings")
    elif s.js("!!document.querySelector('.stage-paper.drawing')"):
        draw(s, ".stage-paper", STROKE)


STROKE = [(0.2, 0.6), (0.3, 0.55), (0.4, 0.65), (0.5, 0.55), (0.6, 0.62)]


def draw(s, surface, points):
    done = s.d("drag", surface, points)
    assert done is True, done


def across_words(s):
    draw(s, ".stage-paper", [(0.1, 0.1), (0.4, 0.11), (0.7, 0.12)])


def initials(s):
    """Draws in the box, takes a stroke back, clears it all, draws again and adds that."""
    for button in ("Undo stroke", "Clear drawing", None):
        for points in (STROKE, [(0.3, 0.3), (0.5, 0.35), (0.7, 0.3)]):
            draw(s, ".pad-paper canvas", points)
            time.sleep(0.05)
        if button:
            s.press(button, "settings")
    s.press("Add to page", "settings")


def upload(s):
    s.give_picture("PNG, JPEG or WebP", s.fixtures.on_white())
    s.until(lambda: s.js("!!document.querySelector('.stage-hit')"), "the uploaded picture is not on the page", 5)


def write_note(s):
    add_mark(s)
    s.fill("Note", "Look here", exact=True)


def sign(s):
    """A typed signature or initials."""
    if not s.find("Add to page", "settings"):
        return
    s.press("Type", "settings", kinds=["radio"], group="^Make")
    s.fill(re.compile("^Your (name|initials)$"), "Al")
    s.press("Add to page", "settings")


def find_words(s):
    """Searches the PDF and marks what was found."""
    if not s.find("Words to find", "settings"):
        pass
    elif not s.find("Words to find", "settings")["state"]:
        s.fill("Words to find", "page")
    s.press("Find in this PDF", "settings")
    s.press("Mark all", "settings")


def compare(s):
    """The answer is on the page: a wrong checksum must not match, the right one must."""
    right = s.js("document.querySelector('.hash-value').value")
    for typed, wanted in (("0" * 64, "No match"), (right, "Match")):
        s.fill("Expected checksum", typed)
        s.press("Compare", "settings", exact=True)
        s.until(lambda: (s.d("text", ".ck-result") or [""])[0].startswith(wanted), f"comparing with {typed[:8]}… does not say {wanted}", 3)


def mark_picture(s):
    s.pick([s.fixtures.logo()])
    s.press(re.compile("^(Choose|Replace) (a |the )?(watermark )?(image|picture)"), "settings")


def cut(s):
    s.press(re.compile("^Add (a )?(split point|cut)"), "settings", "preview", "main")


# (tools, "Group / Name = value", what a person does next)
AFTER = [
    (".*", r"^(.* / )?Protect (the copy )?with a password|^(.* / )?Protect the copy with a password", password),
    ("pdf-protect", r"^(.* / )?Password", lambda s: s.fill("Confirm", "s3cret-test")),
    ("pdf-protect", r"^(.* / )?Confirm", lambda s: s.fill("Password", "s3cret-test", exact=True)),
    ("audio-split|video-split", r"Split points", cut),
    ("watermark", r"Watermark content / (Image|Both)", mark_picture),
    ("crop", r"/ ([XY]|\+ .*) = ", lambda s: (s.fill("Crop width", "300"), s.fill("Crop height", "300"))),
    ("checksum", r"^Expected checksum", compare),
    ("pdf-redact", r"^(Words to find|Find / (Emails|Phones|Cards)|Match case|Whole words only)", find_words),
    ("pdf-sign", r"^Mark up / Note", write_note),
    ("pdf-sign", r"^(Mark up / (?!Note)|Colour|([−+] )?Thickness)", add_mark),
    ("pdf-sign", r"^Sign and write / Signature", sign),
    # The initials' pad stays open, so its own controls are tried.
    ("pdf-sign", r"^(Ink colour|Pen / )", initials),
    ("pdf-sign", r"^Make initials / Type", sign),
    ("pdf-sign", r"^(Make initials / Upload|Sign and write / Picture)", upload),
    ("pdf-sign", r"^Follow the text", across_words),
    ("sheet-edit", r"Keep only rows", lambda s: s.fill("Value", "North", exact=True)),
    ("batch-rename", r"Rename originals", lambda s: s.fill("Pattern", "trip-{n}", exact=True)),
    ("barcode-create", r"Barcode type = EAN-13", lambda s: s.fill("Text or number", "400638133393")),
    ("barcode-create", r"Barcode type = EAN-8", lambda s: s.fill("Text or number", "9638507")),
    ("barcode-create", r"Barcode type = UPC-A", lambda s: s.fill("Text or number", "03600029145")),
    ("barcode-create", r"Barcode type = ITF", lambda s: s.fill("Text or number", "12345678")),
    ("batch-rename", r"Replace with", lambda s: s.fill("Find", "h", exact=True)),
    ("sheet-edit", r"Replace with", lambda s: s.fill("Find", "n", exact=True)),
    ("pdf-header-footer", r"^(Header / )?Date\b", lambda s: s.fill("Header centre", "On {date}")),
]


def follow(tool, label):
    return [act for tools, what, act in AFTER if re.fullmatch(tools, tool) and re.search(what, label)]


# (tools, "Group / Name = value", flag, reason[, system])
# Tools with nothing to set.
NO_SETTINGS = set()
OPENS = "opens the saved file or its folder in another program"
SAME_START = "starts from the value already in use; the field it brings out is then changed"
# None as the system: it may or may not happen, and may not be there at all.
EXPECTED = [
    (".*", r"(^|/ )[−+] .* = $", "never on", "a stepper's button is off at its limit; the number beside it is changed too"),
    (".*", r"(^|/ )(Open|Open folder|Show (.* )?in (its )?folder) = press", "same file", OPENS),
    (".*", r"^(.* / )?(Password|Confirm) = .*<.*Protect", "still shows|same file", "typed when protection was turned on, or nothing could be saved; the copy is encrypted then"),
    (".*", r"^(.* / )?[+−] (Number|Start number|First number).* <.*Custom filenames", "same file", "the pattern has no {n} yet"),
    (".*", r"^Quality / Custom", "same file", SAME_START),
    (".*", r"Change folder = press", "same file", "the same folder is chosen again"),
    ("archive-convert|archive-extract|archive-test|pdf-text|pdf-sheets|pdf-repair|pdf-target-size|ocr", r"^Password = ", "same file", "this file has no password; protected ones are opened in the settings matrix"),
    ("pdf-protect", r"^Compress losslessly", "same file", "the test PDF is packed already; the settings matrix packs one that is not", None),
    ("pdf-protect", r"^(Owner password|Password|Confirm) = ", "same file", "a password does not show in the pages; the settings matrix opens the copies with each", None),
    # Sound and film: the test file already has the property chosen.
    ("audio-convert|audio-merge|video-audio", r"^Channels / Stereo", "same file", "the file is in stereo"),
    ("audio-convert|audio-merge", r"^Sample rate / 44.1", "same file", "the file has this rate"),
    ("video-audio", r"^\+ Fade out = press", "same file", "the film ends in more than 0.1 s of silence; the longer fade beside it is heard"),
    ("video-audio", r"^Sample rate / 48", "same file", "the file has this rate"),
    ("video-convert|video-merge|video-split", r"^Resolution = Up to (720p|1080p|4K)", "same file", "never enlarged: the film is 540 lines high; 480 and below shrink it. macOS' encoder may write other bytes for it", None),
    ("video-frames", r"^Size = Up to (720p|1080p)", "same file", "never enlarged: the film is 540 lines high; 480 and below shrink it"),
    ("video-convert|video-merge", r"^Frame rate = 24", "same file", "the film has this rate; the system encoder's size can differ by a few bytes between runs", None),
    ("video-convert", r"^Crop the picture", "same file", SAME_START + "; macOS' encoder may write other bytes for it", None),
    ("video-convert", r"^(Aspect ratio / 16:9|Fit by / Adding black bars.*<Aspect ratio / 16:9)", "same file", "the film has this shape; macOS' encoder wrote other bytes in 1 of 60 runs, with the same pictures (49.5 dB)", None),
    ("video-convert", r"^(Common sizes / 100? MB|Largest size unit / KB)", "same file", "the film is smaller than that at its best quality", None),
    ("video-convert", r"^Resolution = Up to 480p <.*GIF", "same file", "a GIF starts at this size", "Darwin"),
    ("video-convert", r"^Quality = (720p|540p) \(H.264\)", "same file", "the film is 540 lines high: it is not enlarged, and 540 is its own size", "Darwin"),
    ("video-convert", r"^Quality = (4K \(H.264\)|Best quality)", "same file", "the same as the tool starts with for a film this small", "Darwin"),
    ("video-convert", r"^Largest size = 0.1", "failed: .* at best, over the 100 KB", "Windows' own encoder does not go lower, and says so", "Windows"),
    # Pictures
    ("convert|metadata|compress", r"Allow enlargement = click <.*ICO", "same file", "both pictures are larger than an icon"),
    ("icons", r"Allow enlargement = click", "same file", "both pictures are larger than an icon"),
    ("icons", r"Colour profile / Keep original", "same file", "neither picture has a colour profile"),
    ("compress", r"^(Common limits / 200 KB|Maximum size unit / MB|Image settings / ([+−] )?(Maximum size|Minimum quality)) = ?.*<.*Set a size limit", "same file", "the noisy photo can't be made that small at this quality, and is refused by name; 500 KB and 1 MB can"),
    ("convert", r"Set a size limit = click <", "same file", "both pictures are smaller than the limit it starts with"),
    ("convert", r"GIF transparency = Keep binary", "same file", "the logo has hard edges"),
    ("convert", r"([+−] )?Alpha cutoff = .*GIF", "same file", "the logo has hard edges; soft ones are cut in the settings matrix"),
    ("metadata", r"(Inspect version / Saved copy|Inspect metadata|Image metadata fields) = ", "same file", "shows what a file holds and changes nothing"),
    ("metadata", r"Suggested output formats / ICO", "no longer there", "offered only while it is the chosen format"),
    ("watermark", r"Choose watermark image = press", "same file", "the same picture is chosen again"),
    ("watermark", r"Enlarge watermark if needed", "same file", "the logo is larger than its place already"),
    ("palette", r"Colour \d hex = ", "same file", "shows a colour that was found"),
    ("resize", r"Resize method = Exact dimensions", "refused: .*Turn on Allow enlargement", "one picture is smaller than the size asked for"),
    ("resize", r"(Resize method = |[+−] .*<.*)Fit within bounds", "same file", "the width decides for both pictures"),
    ("redact", r"(Remove area 1|Clear this image) = press", "refused: .*Mark at least one area", "takes away the only area"),
    ("combine", r"(Columns = 300|[+−] (Columns|Rows) = press) <", "same file", "there are only two pictures"),
    ("combine", r"Image size = Custom height", "same file", SAME_START),
    ("images-pdf", r"^Spacing \(mm\) = ", "never on", "waits for more than one picture per page; the settings matrix measures it there"),
    ("images-pdf", r"^Page size = Custom size", "same file", SAME_START),
    # PDF
    ("pdf-resize", r"^Orientation / Landscape", "same file", "every page is wider than high already"),
    ("pdf-images", r"^Resolution / Custom", "same file", SAME_START),
    ("pdf-target-size", r"^(Lowest picture quality|Common limits / 2 MB|Maximum size unit / KB)", "same file", "the scan fits the limit before it matters; the settings matrix uses tighter ones"),
    ("pdf-split", r"^[+−] .*<Split into / File size", "same file", "the report is smaller than any of these"),
    ("pdf-redact", r"^(Remove area 1|Clear all 1 area) = press", "refused: .*Mark at least one area", "takes away the only area"),
    ("pdf-redact", r"^Clear all \d areas = press", "refused: .*Mark at least one area", "takes them all away"),
    ("pdf-redact", r"^(.* page \d = press|Area \d: page \d = click) <", "same file", "shows the place and changes nothing"),
    ("pdf-redact", r"^(All marked|Match \d is marked) = ", "never on", "already marked; the marks are in the saved file"),
    ("pdf-redact", r"^Find in this PDF = ", "never on", "waits for words; pressed when they are typed"),
    ("pdf-redact", r"^(Remove area 2|Clear all 2 areas) = press <Protect", "no longer there", "belongs to the area added before; it is tried by itself"),
    ("pdf-redact", r"^Repeat area on / Range", "same file", SAME_START),
    ("pdf-sign", r"^Selected date / Delete", "refused: .*Add something", "takes away the only mark"),
    ("pdf-sign", r"^Sign and write / (Date|Text|Picture) = click", "still shows", "adds it at once; for a picture, once one is chosen"),
    ("pdf-sign", r"^Apply to / Range", "same file", SAME_START),
    ("pdf-sign", r"^Keep it on this computer", "same file", "keeps the signature for next time; the file is the same"),
    ("pdf-sign", r"^Sign and write / Signature = click", "still shows", "the pad closes once the signature is on the page"),
    ("pdf-sign", r"^Sign and write / Initials = click", "same file", "brings out the pad; its controls are then used"),
    ("pdf-sign", r"^Mark up / Note = click", "still shows", "adds it at once instead of waiting for a place"),
    ("pdf-sign", r"^Selected signature / (Remove white background|Save this signature)", "same file", "a typed signature has no background; saving it is for next time"),
    ("pdf-sign", r"^(Undo stroke|Clear drawing|Add to page) = $", "never on", "off until something is drawn; every drawing step uses all three"),
    # Office files, text and archives
    ("sheet-edit|sheet-merge", r"Columns split by = Comma", "same file", "the table is split by commas"),
    ("sheet-edit|sheet-merge", r"Text encoding = UTF-8", "same file", "the table is UTF-8"),
    ("sheet-edit", r"Columns split by = (Semicolon|Pipe)", "same file", "every line is then one column and is written back unchanged"),
    ("sheet-edit", r"Separate with = Comma", "same file", "the table is split by commas"),
    ("sheet-edit", r"Columns / Keep.*<.*(split by|Text encoding)", "refused: .*Keep at least one column", "read that way there is only one column"),
    ("sheet-edit", r"Condition = (contains|starts with|ends with) <", "same file", "North is, contains, starts and ends the same rows"),
    ("sheet-edit", r"First row names the columns", "same file", "only sorting and filtering use the names, and neither is on"),
    ("sheet-edit", r"Fill empty cells", "same file", SAME_START),
    ("text-encoding", r"Original encoding = (Latin-1|Windows \(Western\))", "same file", "what it found by itself, or the same for these letters"),
    ("subtitle-add|subtitle-convert", r"Original encoding = UTF-16", "failed: .*No subtitles were found", "the file is UTF-8"),
    ("ocr", r"^Language of the text = ", "same file", "the page is in plain English, read alike by the languages that share its letters; Chinese ones differ", None),
    ("duplicates", r"^Likeness / ", "same file", "the smaller copy is alike at every setting; the settings matrix has pictures that are not"),
    ("file-split", r"^Common part sizes / ", "never on", "the photo is smaller than one part"),
    ("file-split", r"^Part size unit / GB", "same file", "the same size, shown in the other unit"),
    ("audio-split|video-split", r"Split by / Split points", "refused: .*Add at least one split point", "waits for a point; one is added when the page offers it"),
    ("checksum", r"^Expected checksum", "same file", "the answer is on the page, and read there for a wrong and a right checksum"),
    ("checksum", r"^Compare = ", "never on", "waits for a checksum; pressed when one is typed"),
    ("batch-rename", r"Add to the pattern / Name", "never on", "the pattern has it already"),
]


def flat(files):
    """The saved files, with those in a saved folder counted one by one."""
    return {k: v for n, f in files.items() for k, v in ({f"{n}/{m}": g for m, g in f["folder"].items()} if "folder" in f else {n: f}).items()}


def streams(files, kind):
    return [s for f in files.values() for s in f.get("streams", []) if s["type"] == kind]


def sounds(files, field):
    """A property of every sound: of a WAV file itself, or of the sound streams of the others."""
    return [f[field] for f in files.values() if "samples" in f] + [s.get(field) for s in streams(files, "audio")]


def lengths(files):
    return [f["seconds"] if "seconds" in f else f["frames"] / f["rate"] for f in files.values() if "seconds" in f or "samples" in f]


def near(values, wanted, share):
    return bool(values) and all(abs(v - wanted) <= wanted * share for v in values)


def every(values, test):
    return bool(values) and all(map(test, values))


# What a file is by its own content, for each format a tool can be asked to save.
KINDS = {"jpg": "JPEG", "jpeg": "JPEG", "png": "PNG", "webp": "WEBP", "tif": "TIFF", "tiff": "TIFF", "bmp": "BMP", "gif": "GIF", "ico": "ICO", "avif": "AVIF"}


def as_named(files):
    kinds = [(KINDS.get(n.rsplit(".", 1)[-1].lower()), f["format"]) for n, f in files.items() if "format" in f]
    return all(wanted in (None, is_) for wanted, is_ in kinds)


SOUND = "audio-convert|audio-merge|video-audio"
FILM = "video-convert|video-merge|video-split"
# (tools, "Group / Name = value" with the number asked for, what must be true, test).
# The test gets the saved files, that number, and the files saved before the change.
RIGHT = [
    (".*", r"()", "each picture is of the kind its name says", lambda f, n, was: as_named(f)),
    ("crop", r"Crop width = (\d+)$", "that wide", lambda f, n, was: every([x["size"][0] for x in f.values()], lambda w: w == n)),
    ("crop", r"Crop height = (\d+)$", "that high", lambda f, n, was: every([x["size"][1] for x in f.values()], lambda h: h == n)),
    ("canvas", r"Canvas width = (\d+)$", "that wide", lambda f, n, was: every([x["size"][0] for x in f.values()], lambda w: w == n)),
    ("canvas", r"Canvas height = (\d+)$", "that high", lambda f, n, was: every([x["size"][1] for x in f.values()], lambda h: h == n)),
    ("resize", r"Width \(px\) = (\d+)$", "no wider than that", lambda f, n, was: every([x["size"][0] for x in f.values()], lambda w: w <= n)),
    ("resize", r"Common sizes / (\d+) px", "that long at most", lambda f, n, was: every([max(x["size"]) for x in f.values()], lambda w: w <= n)),
    (SOUND, r"^Channels / Mono", "one channel", lambda f, n, was: every(sounds(f, "channels"), lambda c: c == 1)),
    (SOUND, r"^Sample rate / ([\d.]+) kHz", "that sample rate", lambda f, n, was: every(sounds(f, "rate"), lambda r: r == round(n * 1000))),
    # AAC stores pauses in almost nothing, so a recording that is mostly pauses stays below the rate asked for.
    # The exact rate is asked of the tools that get steady sound, and of every tool in the settings matrix.
    ("audio-convert|video-audio", r"^(?:Bitrate = |Quality / [A-Z][a-z ]+)(\d+) kbps", "that bitrate at most, and a third of it for the pauses", lambda f, n, was: every([x["rate"] / 1000 for x in f.values() if "streams" in x], lambda r: 0.33 * n <= r <= 1.1 * n)),
    ("audio-merge|audio-split", r"^(?:Bitrate = |Quality / [A-Z][a-z ]+)(\d+) kbps", "that bitrate, within a tenth", lambda f, n, was: near([x["rate"] / 1000 for x in f.values() if "streams" in x], n, 0.1)),
    (SOUND + "|video-convert", r"^Speed (?:= |/ )([\d.]+)×", "that much shorter or longer", lambda f, n, was: near(lengths(f), lengths(was)[0] / n, 0.08)),
    (SOUND + "|video-convert", r"^Start = 0:0(\d)", "that much shorter", lambda f, n, was: near(lengths(f), lengths(was)[0] - n, 0.08)),
    (SOUND + "|video-convert", r"^End = 0:0([\d.]+)", "that long", lambda f, n, was: near(lengths(f), n, 0.08)),
    (FILM, r"^Resolution = Up to (\d+)p", "no higher than that", lambda f, n, was: every([min(s["size"]) for s in streams(f, "video")] or [min(x["size"]) for x in f.values() if "frames" in x], lambda h: h <= n)),
    ("video-convert|video-merge", r"^Frame rate = (\d+) per second", "that frame rate", lambda f, n, was: near([s["fps"] for s in streams(f, "video")], n, 0.02)),
    (FILM, r"^Remove sound", "no sound", lambda f, n, was: bool(streams(f, "video")) and not streams(f, "audio")),
]


def wrong(tool, label, files, before):
    """What the saved files should be and are not."""
    files, before, found = flat(files), flat(before), []
    for tools, what, says, test in RIGHT:
        hit = re.fullmatch(tools, tool) and re.search(what, label)
        if hit and not test(files, float(hit[1] or 0) if hit.re.groups else 0, before):
            found.append(f"not as asked: {says}")
    return found


def reason(tool, entry, system):
    """The number of the entry that explains this flag, or None."""
    label = f"{entry['control']} = {entry['to']}" + (f" <{entry['after']}>" if entry.get("after") else "")
    for i, (tools, what, flag, _, *where) in enumerate(EXPECTED):
        if re.fullmatch(tools, tool) and re.search(what, label) and re.search(flag, entry["flag"]) and (not where or where[0] in (None, system)):
            return i
    return None
