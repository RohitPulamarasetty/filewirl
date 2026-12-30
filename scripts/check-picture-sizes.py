#!/usr/bin/env python3
"""Run every image tool on the largest and thinnest pictures.

    check-picture-sizes.py ENGINE [--jobs N] [--only TEXT]

At 268 million pixels, which any computer has to take, each tool must make the
right picture or name the limit of the format it was asked for. Just past the
limits it has to say what the limit is. Peak memory and time are printed.
    pip install Pillow psutil
"""
import argparse, concurrent.futures, json, pathlib, struct, subprocess, sys, tempfile, threading, time, zlib
import psutil
from PIL import Image

Image.MAX_IMAGE_PIXELS = None
options = argparse.ArgumentParser()
options.add_argument("engine")
options.add_argument("--jobs", type=int, default=1)
options.add_argument("--only", default="")
options = options.parse_args()
ENGINE = str(pathlib.Path(options.engine).resolve())
EDGE = 16_384  # squared, the 268 million of MIN_PICTURE_MEMORY / 8
SIDE = 65_535
JPEG_SIDE = 65_500  # the most libjpeg opens
COLOURS = [(200, 40, 40), (30, 140, 60), (40, 60, 190), (225, 205, 60)]


def quarters(width, height):
    """Four flat quarters: small files, and any corner shows if it moved."""
    picture = Image.new("RGB", (width, height), COLOURS[0])
    w, h = width // 2, height // 2
    for colour, box in zip(COLOURS[1:], [(w, 0, width, h), (0, h, w, height), (w, h, width, height)]):
        picture.paste(colour, box)
    return picture


def corners(picture):
    w, h = picture.size
    return [picture.convert("RGB").getpixel(p) for p in ((w // 8, h // 8), (w * 7 // 8, h // 8), (w // 8, h * 7 // 8), (w * 7 // 8, h * 7 // 8))] if w * h < 4e6 else \
        [picture.crop((x, y, x + 1, y + 1)).convert("RGB").getpixel((0, 0)) for x, y in ((w // 8, h // 8), (w * 7 // 8, h // 8), (w // 8, h * 7 // 8), (w * 7 // 8, h * 7 // 8))]


def header(path, width, height):
    """A PNG that claims a size and holds almost nothing."""
    def chunk(kind, body):
        return struct.pack(">I", len(body)) + kind + body + struct.pack(">I", zlib.crc32(kind + body))
    path.write_bytes(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0)) + chunk(b"IDAT", zlib.compress(b"\0" * 64)) + chunk(b"IEND", b""))


def run(arguments):
    began = time.time()
    process = subprocess.Popen([ENGINE, *map(str, arguments)], stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
    peak = [0]

    def watch():
        try:
            seen = psutil.Process(process.pid)
            while process.poll() is None:
                memory = seen.memory_info()
                peak[0] = max(peak[0], getattr(memory, "peak_wset", memory.rss))
                time.sleep(0.1)
        except psutil.Error:
            pass
    watcher = threading.Thread(target=watch)
    watcher.start()
    text = process.communicate()[0].decode("utf-8", "replace")
    watcher.join()
    return process.returncode, text, time.time() - began, peak[0] / 1e9


with tempfile.TemporaryDirectory(prefix="filewirl-sizes-", ignore_cleanup_errors=True) as folder:
    work = pathlib.Path(folder)
    big, wide, tall, dot, mark = (work / n for n in ("big.jpg", "wide.png", "tall.jpg", "dot.png", "mark.png"))
    quarters(EDGE, EDGE).save(big, quality=90)
    quarters(SIDE, 4096).save(wide)
    quarters(4096, JPEG_SIDE).save(tall, quality=90)
    Image.new("RGB", (1, 1), COLOURS[0]).save(dot)
    quarters(400, 200).save(mark)
    limit = json.loads(subprocess.run([ENGINE, "resources"], capture_output=True).stdout)["max_picture_pixels"]
    beyond, longer = work / "beyond.png", work / "longer.png"
    header(beyond, SIDE, limit // SIDE + 1)
    header(longer, SIDE + 1, 10)

    a, b, c, d = COLOURS
    full = (EDGE, EDGE)
    # name, arguments after the picture, size expected, corner colours expected (None: not compared)
    cases = [(f"convert to {to}", big, ["--to", to, *more], full, [a, b, c, d]) for to, more in
             [("jpg", []), ("png", []), ("tiff", []), ("bmp", [])]]
    cases += [
        ("webp, 16,383 a side", big, ["--to", "webp", "--width", 16383], (16383, 16383), [a, b, c, d]),
        ("lossy webp, 16,383 a side", big, ["--to", "webp", "--webp-lossy", "--width", 16383], (16383, 16383), [a, b, c, d]),
        ("compress to a size", big, ["--to", "jpg", "--target-bytes", 3_000_000, "--allow-downscale"], None, [a, b, c, d]),
        ("resize to half", big, ["--to", "png", "--resize-percent", 50], (8192, 8192), [a, b, c, d]),
        ("resize by one pixel", big, ["--to", "jpg", "--width", EDGE - 1], (EDGE - 1, EDGE - 1), [a, b, c, d]),
        ("crop", big, ["--to", "png", "--crop", f"0,0,{EDGE},8192"], (EDGE, 8192), [a, b, a, b]),
        ("rotate", big, ["--to", "jpg", "--rotate", 90], full, [c, a, d, b]),
        ("flip", big, ["--to", "jpg", "--flip-horizontal"], full, [b, a, d, c]),
        ("straighten", big, ["--to", "jpg", "--straighten", 2], None, [a, b, c, d]),
        ("exposure and contrast", big, ["--to", "jpg", "--exposure", 5, "--contrast", 10], full, None),
        ("greyscale", big, ["--to", "png", "--grayscale"], full, None),
        ("sharpen", big, ["--to", "jpg", "--sharpen", 30], full, [a, b, c, d]),
        ("denoise", big, ["--to", "jpg", "--denoise", 30], full, [a, b, c, d]),
        ("auto levels", big, ["--to", "jpg", "--auto-levels"], full, None),
        ("text watermark", big, ["--to", "jpg", "--watermark-text", "Draft"], full, None),
        ("picture watermark", big, ["--to", "jpg", "--watermark-image", mark], full, None),
        ("canvas", big, ["--to", "jpg", "--canvas", "8192x8192"], (8192, 8192), None),
        ("redact", big, ["--to", "jpg", "--redact", "100,100,900,900"], full, [a, b, c, d]),
        ("icon", big, ["--to", "ico"], (256, 256), None),
        ("panorama to jpg", wide, ["--to", "jpg", "--width", JPEG_SIDE], (JPEG_SIDE, 4094), [a, b, c, d]),
        ("panorama made smaller", wide, ["--to", "webp", "--width", 8000], (8000, 500), [a, b, c, d]),
        ("tall screenshot to png", tall, ["--to", "png"], (4096, JPEG_SIDE), [a, b, c, d]),
        ("tall screenshot turned", tall, ["--to", "png", "--rotate", 90], (JPEG_SIDE, 4096), [c, a, d, b]),
    ]
    cases += [(f"one pixel to {to}", dot, ["--to", to], (1, 1), [a] * 4) for to in ("jpg", "png", "webp", "tiff", "bmp", "gif", "ico")]
    # A limit of the format or the computer, which the message has to name.
    refused = [
        ("too many pixels", beyond, ["--to", "jpg"], "million pixels"),
        ("too long a side", longer, ["--to", "jpg"], "65535 pixels a side"),
        ("border past the limit", wide, ["--to", "png", "--border", 1], "65535 pixels a side"),
        ("jpg over its own limit", wide, ["--to", "jpg"], "65,500"),
        ("webp over its own limit", big, ["--to", "webp"], "16,383"),
        ("gif over its own limit", big, ["--to", "gif"], "million"),
    ]
    others = [
        ("palette", ["palette", big], None),
        ("metadata", ["metadata", big], None),
        ("split", ["split-image", big], 4),
        ("combine", ["combine-images", tall, mark], 1),
        ("pictures to PDF", ["images-to-pdf", big, tall], 1),
    ]
    problems, lines, saying = [], [], threading.Lock()

    def report(name, seconds, memory, fault):
        with saying:
            print(f"{'FAILED' if fault else 'ok':7}{name:28}{seconds:6.1f} s {memory:5.2f} GB  {fault or ''}", flush=True)
            if fault:
                problems.append(name)

    def convert(case):
        name, source, arguments, size, colours = case
        out = pathlib.Path(tempfile.mkdtemp(dir=work))
        code, text, seconds, memory = run(["convert", source, *arguments, "--output-dir", out])
        made = list(out.iterdir())
        fault = None
        if code or len(made) != 1:
            fault = text[-300:]
        else:
            with Image.open(made[0]) as picture:
                if size and picture.size != size and not (name == "icon" and max(picture.size) <= 256):
                    fault = f"{picture.size} instead of {size}"
                elif colours:
                    seen = corners(picture)
                    if any(abs(p - q) > 14 for x, y in zip(seen, colours) for p, q in zip(x, y)):
                        fault = f"colours {seen}"
        for path in made:
            path.unlink()
        report(name, seconds, memory, fault)

    def refuse(case):
        name, source, arguments, words = case
        out = pathlib.Path(tempfile.mkdtemp(dir=work))
        code, text, seconds, memory = run(["convert", source, *arguments, "--output-dir", out])
        fault = None if code and words in text and not list(out.iterdir()) else f"exit {code}: {text[-300:]}"
        report(name, seconds, memory, fault)

    def other(case):
        name, arguments, files = case
        out = pathlib.Path(tempfile.mkdtemp(dir=work))
        code, text, seconds, memory = run([*arguments, *(["--output-dir", out] if files else [])])
        made = [p for p in out.rglob("*") if p.is_file()]
        report(name, seconds, memory, text[-300:] if code or (files and len(made) != files) else None)

    work_list = [(convert, c) for c in cases] + [(refuse, c) for c in refused] + [(other, c) for c in others]
    work_list = [(f, c) for f, c in work_list if options.only in c[0]]
    with concurrent.futures.ThreadPoolExecutor(options.jobs) as pool:
        list(pool.map(lambda job: job[0](job[1]), work_list))
    print(f"{len(work_list)} sizes and tools, {len(problems)} failed. This computer takes {limit // 1_000_000} million pixels.")
sys.exit(1 if problems else 0)
