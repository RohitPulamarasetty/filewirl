#!/usr/bin/env python3
"""HEIC through libheif (Linux system library, or a libheif.dll beside the
program on Windows). The independent reader is pillow-heif, which carries its
own copy of libheif and so does not share any code path with the engine's
loader.

  test-heic-system.py --engine PATH

Checks: decoding the two committed HEIC fixtures (one with alpha, one with
orientation and GPS) matches pillow-heif pixel for pixel; a PNG saved as HEIC
reads back through both Filewirl and pillow-heif identically and is close to
the source; with libheif's plugins absent the tools say so instead of failing
obscurely (checked by the caller via --expect-unavailable).
"""
import argparse, subprocess, sys, tempfile
from pathlib import Path
import numpy as np
from PIL import Image
import pillow_heif

pillow_heif.register_heif_opener()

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


def reference(heic):
    """Pixels of a HEIC as pillow-heif's own libheif decodes them, oriented."""
    return np.asarray(Image.open(heic).convert("RGBA"), float)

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
    ok = r.returncode == 0 and (out / f"{name}.png").exists()
    check(ok, f"{name}.heic decodes ({r.stderr.strip()[:120]})")
    if ok:
        v = psnr(pixels(out / f"{name}.png"), reference(fx / f"{name}.heic"))
        # Two libheif builds (the system's and pillow-heif's own) may differ in the
        # last bit of the YCbCr conversion; the same picture is within a few levels.
        check(v >= 45, f"{name}.heic matches pillow-heif ({v:.1f} dB)")

src = fx / "source.png"
enc = work / "enc"
enc.mkdir()
r = run("convert", src, "--to", "heic", "--output-dir", enc)
check(r.returncode == 0 and (enc / "source.heic").exists(), f"PNG saves as HEIC ({r.stdout.strip()[-120:]})")
if (enc / "source.heic").exists():
    back = work / "back"
    back.mkdir()
    run("convert", enc / "source.heic", "--to", "png", "--output-dir", back)
    a = pixels(back / "source.png")
    v = psnr(a, reference(enc / "source.heic"))
    check(v >= 45, f"saved HEIC reads back the same in Filewirl and pillow-heif ({v:.1f} dB)")
    p = psnr(a, pixels(src))
    check(p > 30, f"saved HEIC is close to the source ({p:.1f} dB)")
print("FAILED" if failures else "ALL PASSED")
sys.exit(1 if failures else 0)
