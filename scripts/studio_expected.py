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


def reason(tool, entry, system):
    """The number of the entry that explains this flag, or None."""
    label = f"{entry['control']} = {entry['to']}" + (f" <{entry['after']}>" if entry.get("after") else "")
    for i, (tools, what, flag, _, *where) in enumerate(EXPECTED):
        if re.fullmatch(tools, tool) and re.search(what, label) and re.search(flag, entry["flag"]) and (not where or where[0] == system):
            return i
    return None
