#!/usr/bin/env python3
"""Take a file past 4 GB, and 70,000 small ones, through the tools that stream.

    check-large-files.py ENGINE [--gigabytes 4.5]

Sizes over 4 GB and counts over 65,535 need the wider fields of ZIP, 7Z and TAR.
What comes out is compared by hash, and Python's own readers open the archives.
Needs about four times the size in free space, less where the file system keeps
empty stretches for free.
    pip install psutil
"""
import argparse, hashlib, json, os, pathlib, shutil, subprocess, sys, tarfile, tempfile, threading, time, zipfile
import psutil

options = argparse.ArgumentParser()
options.add_argument("engine")
options.add_argument("--gigabytes", type=float, default=4.5)
options = options.parse_args()
ENGINE = str(pathlib.Path(options.engine).resolve())
problems = []


def run(*arguments):
    began = time.time()
    process = subprocess.Popen([ENGINE, "tool", *map(str, arguments)], stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
    peak = [0]

    def watch():
        try:
            seen = psutil.Process(process.pid)
            while process.poll() is None:
                peak[0] = max(peak[0], seen.memory_info().rss)
                time.sleep(0.1)
        except psutil.Error:
            pass
    watcher = threading.Thread(target=watch)
    watcher.start()
    text = process.communicate()[0].decode("utf-8", "replace")
    watcher.join()
    print(f"{' '.join(str(a).rsplit('/', 1)[-1] for a in arguments[:4])[:58]:60}{time.time() - began:6.1f} s {peak[0] / 1e6:6.0f} MB", flush=True)
    if process.returncode:
        problems.append(f"{arguments[0]}: {text[-300:]}")
    if peak[0] > 1.2e9:
        problems.append(f"{arguments[0]} {arguments[-1]}: used {peak[0] / 1e6:.0f} MB")
    return text


def digest(path):
    seen = hashlib.sha256()
    with open(path, "rb") as file:
        while block := file.read(1 << 22):
            seen.update(block)
    return seen.hexdigest()


def same(what, path, expected):
    if not path or not path.exists() or digest(path) != expected:
        problems.append(f"{what}: the contents differ")


with tempfile.TemporaryDirectory(prefix="filewirl-large-", ignore_cleanup_errors=True) as place:
    work = pathlib.Path(place)
    big, size = work / "recording.bin", int(options.gigabytes * 1e9)
    # Different data at both ends, in the middle and just past 4 GB.
    with open(big, "wb") as file:
        for at in (0, size // 2, (1 << 32) - (1 << 20), size - (4 << 20)):
            file.seek(max(0, at))
            file.write(os.urandom(3 << 20))
        file.truncate(size)
    expected = digest(big)

    def fresh(name):
        folder = work / name
        shutil.rmtree(folder, ignore_errors=True)
        folder.mkdir()
        return folder

    for kind in ("zip", "tar", "tar.gz"):
        packed, unpacked = fresh("packed"), fresh("unpacked")
        run("archive-create", big, "--to", kind, "--output-dir", packed, *(["--options", '{"level":1}'] if kind != "tar" else []))
        archive = next(packed.iterdir(), None)
        if not archive:
            continue
        if kind == "zip":
            with zipfile.ZipFile(archive) as z:
                if z.infolist()[0].file_size != size:
                    problems.append("zip: the size is wrong to other programs")
        elif kind == "tar":
            with tarfile.open(archive) as t:
                if t.getmembers()[0].size != size:
                    problems.append("tar: the size is wrong to other programs")
        run("archive-extract", archive, "--output-dir", unpacked)
        same(kind, next((p for p in unpacked.rglob("*") if p.is_file()), None), expected)
    shutil.rmtree(unpacked)
    shutil.rmtree(packed)

    parts, whole = fresh("parts"), fresh("whole")
    run("file-split", big, "--output-dir", parts, "--options", '{"part_bytes":2000000000}')
    pieces = sorted(p for p in parts.rglob("*") if p.suffix[1:].isdigit())
    if len(pieces) != -(-size // 2_000_000_000):
        problems.append(f"file-split: {len(pieces)} parts")
    if pieces:
        run("file-join", *pieces, "--output-dir", whole)
        same("split and join", next((p for p in whole.iterdir() if p.is_file()), None), expected)
    shutil.rmtree(parts)
    shutil.rmtree(whole)

    sums = fresh("sums")
    run("file-hashes", big, "--to", "sha256", "--output-dir", sums)
    made = next(sums.iterdir(), None)
    if not made or expected not in made.read_text():
        problems.append("file-hashes: another checksum than Python's")
    run("file-compare", big, big, "--to", "txt", "--output-dir", sums)
    big.unlink()

    many, packed, unpacked = work / "many.zip", fresh("packed"), fresh("unpacked")
    count = 70_000
    with zipfile.ZipFile(many, "w") as z:
        for n in range(count):
            z.writestr(f"{n // 1000}/{n}.txt", str(n))
    run("archive-convert", many, "--to", "tar", "--output-dir", packed)
    with tarfile.open(next(packed.iterdir())) as t:
        if len(t.getnames()) < count:
            problems.append("70,000 entries: some are missing from the TAR")
    run("archive-extract", many, "--output-dir", unpacked)
    found = {int(p.stem): p.read_text() for p in unpacked.rglob("*.txt")}
    if len(found) != count or any(str(n) != text for n, text in found.items()):
        problems.append(f"70,000 entries: {len(found)} were unpacked, or with other contents")

print(*problems, sep="\n")
print(f"{len(problems)} problems with files over 4 GB and 70,000 entries.")
sys.exit(1 if problems else 0)
