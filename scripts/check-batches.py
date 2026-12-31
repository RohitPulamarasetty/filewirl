#!/usr/bin/env python3
"""Run batches of 1 to 1,000 files, with broken ones among them.

    check-batches.py ENGINE [--largest N]

Every good file has to come out with its own contents, every bad one has to be
named, nothing else may be left behind, and memory may not grow with the batch.
Tools that join files must take all of them or refuse; they never leave one out.
    pip install Pillow psutil pypdf
"""
import argparse, concurrent.futures, hashlib, io, json, os, pathlib, subprocess, sys, tempfile, threading, time, zipfile
import psutil
from PIL import Image
from pypdf import PdfReader, PdfWriter

options = argparse.ArgumentParser()
options.add_argument("engine")
options.add_argument("--largest", type=int, default=1000)
options = options.parse_args()
ENGINE = str(pathlib.Path(options.engine).resolve())
SIZES = [n for n in (1, 2, 3, 10, 50, 250, 1000) if n <= options.largest]
POSIX = os.name == "posix" and os.geteuid() != 0


def picture(n):
    out = io.BytesIO()
    Image.new("RGB", (40 + n % 7, 30), (n % 256, n // 256 * 40, 90)).save(out, ("PNG", "BMP", "TIFF")[n % 3])
    return out.getvalue(), ("png", "bmp", "tiff")[n % 3]


def paper(n):
    writer, out = PdfWriter(), io.BytesIO()
    writer.add_blank_page(100 + n, 200)
    writer.write(out)
    return out.getvalue(), "pdf"


def table(n):
    return f"id,name\n{n},row {n}\n".encode(), "csv"


def note(n):
    return f"# Note {n}\n\nLine {n}.\n".encode(), "md"


def run(arguments, folder):
    # Windows takes about 32,000 characters; a list of 1,000 paths is longer.
    began = time.time()
    process = subprocess.Popen([ENGINE, *map(str, arguments)], stdout=subprocess.PIPE, stderr=subprocess.STDOUT, cwd=folder)
    peak = [0]

    def watch():
        try:
            seen = psutil.Process(process.pid)
            while process.poll() is None:
                peak[0] = max(peak[0], seen.memory_info().rss)
                time.sleep(0.02)
        except psutil.Error:
            pass
    watcher = threading.Thread(target=watch)
    watcher.start()
    text = process.communicate()[0].decode("utf-8", "replace")
    watcher.join()
    return process.returncode, text, time.time() - began, peak[0] / 1e6


def fill(folder, make, count, broken):
    """Files over three folders, so names repeat. Returns paths and which are bad."""
    paths, bad = [], {}
    for n in range(count):
        data, extension = make(n)
        path = pathlib.Path(f"{n % 3}") / f"{n // 3:03}.{extension}"
        whole = folder / path
        whole.parent.mkdir(exist_ok=True)
        kind = (n // 7) % 4 if broken and n % 7 == 5 else None
        if kind == 0:
            data = b"\0\1\2 not what the name says"
        if kind != 1:
            whole.write_bytes(data)
        if kind == 2:
            whole.write_bytes(b"") if make in (picture, paper) else whole.unlink()
        if kind == 3:
            if POSIX:
                whole.chmod(0)
            else:
                whole.unlink()
        if kind is not None and not (kind == 0 and make in (table, note)):
            bad[n] = path
        elif kind == 0:
            whole.write_bytes(make(n)[0])
        paths.append(path)
    return paths, bad


def separate(name, make, arguments, read):
    """A tool that makes one result for each file."""
    problems, peaks = [], {}
    for count in SIZES:
        with tempfile.TemporaryDirectory(prefix="filewirl-batch-", ignore_cleanup_errors=True) as place:
            folder = pathlib.Path(place)
            paths, bad = fill(folder, make, count, True)
            before = {p: (folder / p).read_bytes() for n, p in enumerate(paths) if n not in bad}
            (folder / "o").mkdir()
            code, text, seconds, peaks[count] = run(arguments(paths), folder)
            made = [p for p in (folder / "o").iterdir()]
            where = f"{name} {count}"
            if len(made) != count - len(bad):
                problems.append(f"{where}: {len(made)} results from {count - len(bad)} good files; {text[-300:]}")
                continue
            found = sorted(read(p) for p in made)
            expected = sorted(n for n in range(count) if n not in bad)
            if found != expected:
                problems.append(f"{where}: the results aren't those of the files given")
            unnamed = [str(p) for p in bad.values() if p.name not in text]
            told = text.count('"file":') if '"failures":[' in text else text.count('"error"')
            if bad and told < len(bad):
                problems.append(f"{where}: {told} of {len(bad)} bad files reported, without {unnamed[:3]}: {text[:300]}")
            if any((folder / p).read_bytes() != data for p, data in before.items()):
                problems.append(f"{where}: an original changed")
            print(f"{where:28}{len(bad):4} bad {seconds:6.1f} s {peaks[count]:6.0f} MB", flush=True)
    if len(SIZES) > 5 and peaks.get(SIZES[-1], 0) > peaks.get(50, 0) * 1.5 + 60:
        problems.append(f"{name}: memory grows with the batch: {peaks}")
    return problems


def joined(name, make, arguments, check):
    """A tool that makes one result from all files."""
    problems = []
    for count in SIZES:
        for broken in (False, True):
            if count < 6 and broken or name == "pdf merge" and count == 1:
                continue
            with tempfile.TemporaryDirectory(prefix="filewirl-batch-", ignore_cleanup_errors=True) as place:
                folder = pathlib.Path(place)
                paths, bad = fill(folder, make, count, broken)
                (folder / "o").mkdir()
                code, text, seconds, memory = run(arguments(paths), folder)
                made = list((folder / "o").iterdir())
                where = f"{name} {count}{' with bad files' if bad else ''}"
                if bad:
                    # Leaving one out would only show later, when it is missed.
                    if made and not all(p.name in text for p in bad.values()):
                        problems.append(f"{where}: left files out without naming them")
                    elif not made and code == 0:
                        problems.append(f"{where}: nothing made and no error")
                elif len(made) != 1 or code:
                    problems.append(f"{where}: {text[-300:]}")
                else:
                    fault = check(made[0], [(folder / p).read_bytes() for p in paths])
                    if fault:
                        problems.append(f"{where}: {fault}")
                print(f"{where:36}{seconds:6.1f} s {memory:6.0f} MB  {'refused' if not made else ''}", flush=True)
    return problems


def zipped(path, contents):
    with zipfile.ZipFile(path) as archive:
        packed = sorted(hashlib.sha256(archive.read(n)).hexdigest() for n in archive.namelist())
    return None if packed == sorted(hashlib.sha256(c).hexdigest() for c in contents) else f"{len(packed)} entries, or other contents"


def pages(path, contents):
    widths = [round(float(p.mediabox.width)) for p in PdfReader(path).pages]
    return None if widths == [100 + n for n in range(len(contents))] else "pages are missing or out of order"


def colour(path):
    r, g, _ = Image.open(path).convert("RGB").getpixel((5, 5))
    return round(g / 40) * 256 + r


def first_row(path):
    return int(json.loads(path.read_text("utf-8"))[0]["id"])


def digits(path):
    return int("".join(c for c in path.read_text("utf-8").split("Line")[1] if c.isdigit()))


out = ["--output-dir", "o"]
jobs = [
    (separate, "pictures", picture, lambda p: ["convert", *p, "--to", "png", "--json", *out], colour),
    (separate, "tables", table, lambda p: ["tool", "sheet-convert", *p, "--to", "json", *out], first_row),
    (separate, "documents", note, lambda p: ["tool", "document-convert", *p, "--to", "txt", *out], digits),
    (joined, "zip", note, lambda p: ["tool", "archive-create", *p, "--to", "zip", *out], zipped),
    (joined, "pdf merge", paper, lambda p: ["pdf", "merge", *p, *out], pages),
]
problems = []
with concurrent.futures.ThreadPoolExecutor(3) as pool:
    for found in pool.map(lambda job: job[0](*job[1:]), jobs):
        problems += found
print(*(["", *problems] if problems else []), sep="\n")
print(f"{len(jobs)} kinds of batch up to {SIZES[-1]} files, {len(problems)} problems.")
sys.exit(1 if problems else 0)
