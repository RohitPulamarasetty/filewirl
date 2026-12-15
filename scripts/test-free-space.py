#!/usr/bin/env python3
"""Free-space protection: a hostile archive must be refused before it fills the
output volume, and must leave the volume as it was.

Run with the output folder on a small volume (a 700 MiB tmpfs, disk image or
VHD). The engine stops extracting when fewer than 512 MiB would remain, so the
volume must be larger than that but smaller than the archive's expansion.

  test-free-space.py --engine PATH --volume DIR [--expand-mb 900]

Checks: (1) a ZIP of zeros that would not fit is refused with a message about
space, the run exits non-zero, the volume's free space returns to within 16 MiB
of its start, and no staging folder is left; (2) a small archive extracts
normally on the same volume; (3) the input archive is unchanged.
"""
import argparse, hashlib, os, shutil, subprocess, sys, tempfile, zipfile
from pathlib import Path

ap = argparse.ArgumentParser()
ap.add_argument("--engine", required=True)
ap.add_argument("--volume", required=True, help="folder on the small volume")
ap.add_argument("--expand-mb", type=int, default=900)
args = ap.parse_args()
vol = Path(args.volume)
work = Path(tempfile.mkdtemp(prefix="fw-free-"))  # archives live on the normal disk
out = vol / "fw-out"
failures = []

def free():
    return shutil.disk_usage(vol).free

def check(ok, what):
    print(("PASS " if ok else "FAIL ") + what)
    if not ok:
        failures.append(what)

def sha(p):
    return hashlib.sha256(p.read_bytes()).hexdigest()

def make_zip(path, mb):
    chunk = bytes(1024 * 1024)
    with zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED, compresslevel=9) as z, z.open("zeros.bin", "w", force_zip64=True) as f:
        for _ in range(mb):
            f.write(chunk)

def extract(archive):
    out.mkdir(exist_ok=True)
    return subprocess.run([args.engine, "tool", "archive-extract", str(archive), "--output-dir", str(out)],
                          capture_output=True, text=True, timeout=600)

start = free()
print(f"volume free at start: {start // 2**20} MiB; hostile archive expands to {args.expand_mb} MB")
if start > args.expand_mb * 10**6 or start < 600 * 2**20:
    sys.exit(f"volume must have between 600 MiB and {args.expand_mb} MB free (has {start // 2**20} MiB)")

hostile = work / "hostile.zip"
make_zip(hostile, args.expand_mb)
before = sha(hostile)
r = extract(hostile)
text = (r.stdout + r.stderr).lower()
print("engine said:", (r.stdout + r.stderr).strip()[:300])
check(r.returncode != 0, f"hostile archive refused (exit {r.returncode})")
check("space" in text or "disk" in text or "full" in text, "refusal says why (space)")
leftover = [p.name for p in out.iterdir()] if out.exists() else []
check(not leftover, f"nothing left in the output folder: {leftover}")
check(abs(free() - start) < 16 * 2**20, f"free space restored ({(free() - start) // 2**20:+d} MiB vs start)")
check(sha(hostile) == before, "input archive unchanged")

small = work / "small.zip"
make_zip(small, 20)
r = extract(small)
check(r.returncode == 0, f"small archive extracts on the same volume (exit {r.returncode}) {r.stderr[-200:]}")
sizes = [p.stat().st_size for p in out.rglob("*") if p.is_file()]
check(sizes == [20 * 1024 * 1024], f"extracted size correct: {sizes}")

shutil.rmtree(out, ignore_errors=True)
shutil.rmtree(work, ignore_errors=True)
print("FAILED" if failures else "ALL PASSED")
sys.exit(1 if failures else 0)
