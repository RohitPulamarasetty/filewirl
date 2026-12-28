"""What test-studio-real.py must type, do and expect, tool by tool.

VALUES   what a person would type into a field, or a sensible number for it.
AFTER    what a setting needs before it can show anything: a password for a
         protected copy, a picture for a picture watermark.
EXPECTED every result that is allowed to be a refusal, a failure or the same
         file, with the reason. Anything else the test flags fails the run,
         and so does an entry here that no longer happens.
"""
import re

# (tools, field, value): the first that fits is used.
VALUES = [
    ("video-.*|audio-.*", r"^Start$", "0:01"), ("video-.*|audio-.*", r"^End$", "0:01.5"),
    ("video-frames", r"^(At|From)$", "0:01"), ("video-frames", r"^To$", "0:01.5"),
    ("video-convert", r"^(Top|Bottom|Left|Right)$", "40"), ("video-convert", r"^Largest size$", "0.1"),
    ("pdf-crop", r"^(Top|Bottom|Left|Right)$", "24"),
    ("crop", r"^Crop (width|height)$", "300"), ("crop", r"^[XY]$", "40"),
    ("resize", r"^(Width|Height) \(px\)$", "500"),
    ("subtitle-.*", r"^Move the times by$", "1.5"), ("subtitle-add", r"^Language$", "fra"),
    ("batch-rename", r"^Cut from the (start|end)$", "3"), ("batch-rename", r"^Find$", "h"),
    ("sheet-edit", r"^Find$", "n"), ("sheet-edit", r"^Value$", "12"),
    ("file-split", r"^Part size$", "0.2"), ("pdf-split", r"^Largest file$", "0.01"),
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


def cut(s):
    s.press(re.compile("^Add (a )?(split point|cut)"), "settings", "preview", "main")


# (tools, "Group / Name = value", what a person does next)
AFTER = [
    (".*", r"^(.* / )?Protect (the copy )?with a password|^(.* / )?Protect the copy with a password", password),
    ("pdf-protect", r"^(.* / )?Password", lambda s: s.fill("Confirm", "s3cret-test")),
    ("pdf-protect", r"^(.* / )?Confirm", lambda s: s.fill("Password", "s3cret-test", exact=True)),
    ("audio-split|video-split", r"Split points", cut),
    ("watermark", r"Watermark content / (Image|Both)", lambda s: s.give_picture("", s.fixtures.logo())),
    ("barcode-create", r"Barcode type = EAN-13", lambda s: s.fill("Text or number", "400638133393")),
    ("barcode-create", r"Barcode type = EAN-8", lambda s: s.fill("Text or number", "9638507")),
    ("barcode-create", r"Barcode type = UPC-A", lambda s: s.fill("Text or number", "03600029145")),
    ("barcode-create", r"Barcode type = ITF", lambda s: s.fill("Text or number", "12345678")),
    ("batch-rename", r"Replace with", lambda s: s.fill("Find", "h", exact=True)),
    ("sheet-edit", r"Replace with", lambda s: s.fill("Find", "n", exact=True)),
    ("pdf-header-footer", r"^Header / Date", lambda s: s.fill("Header centre", "On {date}")),
]


def follow(tool, label):
    return [act for tools, what, act in AFTER if re.fullmatch(tools, tool) and re.search(what, label)]


# (tools, "Group / Name = value", flag, reason[, system])
# Tools with nothing to set.
NO_SETTINGS = set()
OPENS = "opens the saved file or its folder in another program"
SAME_START = "starts from the value already in use; the field it brings out is then changed"
EXPECTED = [
    (".*", r"(^|/ )[−+] = $", "never on", "a stepper's button is off at its limit; the number beside it is changed too"),
    (".*", r"(^|/ )(Open|Open folder|Show (.* )?in (its )?folder) = press", "same file", OPENS),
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
    (SOUND + "|audio-split", r"^(?:Bitrate = |Quality / [A-Z][a-z ]+)(\d+) kbps", "that bitrate, within a tenth", lambda f, n, was: near([x["rate"] / 1000 for x in f.values() if "streams" in x], n, 0.1)),
    (SOUND + "|video-convert", r"^Speed (?:= |/ )([\d.]+)×", "that much shorter or longer", lambda f, n, was: near(lengths(f), lengths(was)[0] / n, 0.08)),
    (SOUND + "|video-convert", r"^Start = 0:0(\d)", "that much shorter", lambda f, n, was: near(lengths(f), lengths(was)[0] - n, 0.08)),
    (SOUND + "|video-convert", r"^End = 0:0([\d.]+)", "that long", lambda f, n, was: near(lengths(f), n, 0.08)),
    (FILM, r"^Resolution = Up to (\d+)p", "no higher than that", lambda f, n, was: every([min(s["size"]) for s in streams(f, "video")], lambda h: h <= n)),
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
        if re.fullmatch(tools, tool) and re.search(what, label) and re.search(flag, entry["flag"]) and (not where or where[0] == system):
            return i
    return None
