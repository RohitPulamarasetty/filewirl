#!/usr/bin/env python3
"""HEIC through the system's libheif (Linux). Needs libheif1, its libde265 and
x265 plugins, and libheif-examples (`heif-convert`) as the independent reader.

  test-heic-system.py --engine PATH

Checks: decoding the two committed HEIC fixtures (one with alpha, one with
orientation and GPS) matches `heif-convert` pixel for pixel; a PNG saved as HEIC
reads back through both Filewirl and `heif-convert` identically and is close to
the source; with libheif's plugins absent the tools say so instead of failing
obscurely (checked by the caller via --expect-unavailable).
"""
import argparse, subprocess, sys, tempfile
from pathlib import Path
import numpy as np
from PIL import Image

ap = argparse.ArgumentParser()
ap.add_argument("--engine", required=True)
ap.add_argument("--expect-unavailable", action="store_true")
args = ap.parse_args()
fx = Path(__file__).resolve().parent.parent / "crates/core/tests/fixtures/modern"
work = Path(tempfile.mkdtemp(prefix="fw-heic-"))
failures = []

def check(ok, what):
    print(("PASS " if ok else "FAIL ") + what)
    if not ok:
        failures.append(what)

def run(*a):
    return subprocess.run([args.engine, *map(str, a)], capture_output=True, text=True)

def pixels(p):
    return np.asarray(Image.open(p).convert("RGBA"), float)

def psnr(a, b):
    if a.shape != b.shape:
        return -1
    m = ((a - b) ** 2).mean()
    return 999 if m == 0 else 10 * np.log10(255**2 / m)

if args.expect_unavailable:
    r = run("convert", fx / "gps.heic", "--to", "png", "--output-dir", work)
    text = r.stdout + r.stderr
    check(r.returncode != 0 and "HEVC decoder" in text and "libheif" in text, f"missing codec is explained: {text.strip()[:160]}")
    sys.exit(1 if failures else 0)

for name in ("alpha", "gps"):
    out = work / name
    out.mkdir()
    r = run("convert", fx / f"{name}.heic", "--to", "png", "--output-dir", out)
    ref = work / f"{name}-ref.png"
    subprocess.run(["heif-convert", fx / f"{name}.heic", ref], capture_output=True)
    ok = r.returncode == 0 and (out / f"{name}.png").exists() and ref.exists()
    check(ok, f"{name}.heic decodes ({r.stderr.strip()[:120]})")
    if ok:
        check(psnr(pixels(out / f"{name}.png"), pixels(ref)) == 999, f"{name}.heic matches heif-convert exactly")

src = fx / "source.png"
enc = work / "enc"
enc.mkdir()
r = run("convert", src, "--to", "heic", "--output-dir", enc)
check(r.returncode == 0 and (enc / "source.heic").exists(), f"PNG saves as HEIC ({r.stdout.strip()[-120:]})")
if (enc / "source.heic").exists():
    back = work / "back"
    back.mkdir()
    run("convert", enc / "source.heic", "--to", "png", "--output-dir", back)
    ref = work / "enc-ref.png"
    subprocess.run(["heif-convert", enc / "source.heic", ref], capture_output=True)
    a = pixels(back / "source.png")
    check(psnr(a, pixels(ref)) == 999, "saved HEIC reads back the same in Filewirl and heif-convert")
    p = psnr(a, pixels(src))
    check(p > 30, f"saved HEIC is close to the source ({p:.1f} dB)")
print("FAILED" if failures else "ALL PASSED")
sys.exit(1 if failures else 0)
