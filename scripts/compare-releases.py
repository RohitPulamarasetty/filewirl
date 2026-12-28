#!/usr/bin/env python3
"""The same jobs through two versions of the engine, side by side.

    python scripts/compare-releases.py --old ENGINE --new ENGINE --work FOLDER [--report FILE.json]

Each version works with its own media engine and its own empty settings folder.
A result that grew, lost pictures, changed length or takes far longer fails,
and so does a job only the old version could do.
"""
import argparse
import json
import os
import platform
import subprocess
import sys
import time
from pathlib import Path

import av
import numpy as np

a = argparse.ArgumentParser()
a.add_argument("--old", type=Path, required=True)
a.add_argument("--new", type=Path, required=True)
a.add_argument("--work", type=Path, required=True)
a.add_argument("--report", type=Path)
a = a.parse_args()
W = a.work.resolve()
W.mkdir(parents=True, exist_ok=True)


def clip(name, size, rate, seconds, codec, sound=True, gaps=False):
    """A moving picture with fine detail; `gaps` gives it the uneven timing of a screen recording."""
    path = W / name
    with av.open(str(path), "w") as out:
        v = out.add_stream(codec, rate=rate)
        v.width, v.height, v.pix_fmt = *size, "yuv420p"
        v.bit_rate = 4_000_000
        s = out.add_stream("aac" if path.suffix == ".mp4" else "libopus", rate=48000) if sound else None
        some = np.random.default_rng(3)
        ground = some.integers(0, 255, (size[1] + 64, size[0] + rate * seconds * 2, 3), np.uint8)
        ground = (ground.astype(np.uint16) + np.roll(ground, 1, 0) + np.roll(ground, 1, 1) + np.roll(ground, 2, 1)) // 4
        at = 0
        for i in range(rate * seconds):
            if gaps and i % 7 in (3, 4):
                continue
            frame = av.VideoFrame.from_ndarray(ground[i % 32:i % 32 + size[1], i * 2:i * 2 + size[0]].astype(np.uint8).copy(), "rgb24")
            frame.pts = i
            out.mux(v.encode(frame))
        out.mux(v.encode(None))
        if s:
            t = np.arange(48000 * seconds) / 48000
            wave = np.stack([0.3 * np.sin(2 * np.pi * 440 * t), 0.3 * np.sin(2 * np.pi * 660 * t)]).astype(np.float32)
            for at in range(0, wave.shape[1] - 959, 960):
                packed = s.format.is_packed
                part = wave[:, at:at + 960]
                frame = av.AudioFrame.from_ndarray((part.T.reshape(1, -1) if packed else part).copy(), "flt" if packed else "fltp", "stereo")
                frame.sample_rate, frame.pts = 48000, at
                out.mux(s.encode(frame))
            out.mux(s.encode(None))
    return path


def look(path):
    if path.suffix == ".gif":
        with av.open(str(path)) as c:
            return {"bytes": path.stat().st_size, "pictures": sum(1 for _ in c.decode(video=0)), "seconds": round(c.duration / 1e6, 2)}
    with av.open(str(path)) as c:
        seconds = round(c.duration / 1e6, 2)
        kinds = [s.codec_context.name for s in c.streams]
        pictures = sum(1 for _ in c.decode(video=0)) if c.streams.video else 0
    return {"bytes": path.stat().st_size, "pictures": pictures, "seconds": seconds, "codecs": kinds}


def run(engine, side, n, job):
    tool, inputs, to, options = job
    out = W / side / str(n)
    out.mkdir(parents=True, exist_ok=True)
    home = W / side / "home"
    home.mkdir(exist_ok=True)
    env = {**os.environ, "HOME": str(home), "CFFIXED_USER_HOME": str(home), "XDG_CONFIG_HOME": str(home), "APPDATA": str(home), "LOCALAPPDATA": str(home)}
    command = [str(engine), "tool", tool, *map(str, inputs), "--to", to, "--options", json.dumps(options), "--output-dir", str(out)]
    began = time.time()
    done = subprocess.run(command, capture_output=True, text=True, encoding="utf-8", errors="replace", timeout=600, env=env)
    took = round(time.time() - began, 2)
    files = sorted(p for p in out.rglob("*") if p.is_file())
    if done.returncode or not files:
        return {"refused": (done.stderr or done.stdout).strip()[-200:]}
    return {**look(files[0]), "took": took}


even, uneven, small = clip("even.mp4", (1280, 720), 30, 4, "libx264"), clip("uneven.mp4", (1280, 720), 60, 4, "libx264", gaps=True), clip("film.webm", (640, 360), 24, 4, "libvpx-vp9")
jobs = [("video-convert", [source], to, options) for source in (even, uneven, small) for to in ("mp4", "webm", "mkv", "mov", "gif")
        for options in ([{}] if to in ("mov", "gif") else [{}, {"quality": "smaller"}, {"quality": "high"}])]
jobs += [("video-convert", [even], "mp4", {"fps": 24}), ("video-convert", [even], "webm", {"video_bitrate": 1500}), ("video-convert", [even], "mp4", {"video_bitrate": 1500}), ("video-merge", [even, uneven], "mp4", {}), ("video-merge", [even, uneven], "webm", {})]
jobs += [("video-audio", [even], to, {"bitrate": 128}) for to in ("mp3", "m4a", "opus")]
versions = [subprocess.run([str(e), "--version"], capture_output=True, text=True).stdout.strip() for e in (a.old, a.new)]
print(platform.platform(), "|", " against ".join(versions))
bad, rows = [], []
for n, job in enumerate(jobs):
    # One after the other: the times are compared.
    old, new = run(a.old, "old", n, job), run(a.new, "new", n, job)
    name = f"{job[0]} {' + '.join(p.name for p in job[1])} to {job[2]} {json.dumps(job[3]) if job[3] else ''}".strip()
    why = []
    if "refused" in new and "refused" not in old:
        why.append("only the old version can do it: " + new["refused"])
    elif "refused" not in new and "refused" not in old:
        if new["bytes"] > old["bytes"] * 1.15:
            why.append(f"{new['bytes'] / old['bytes']:.2f} times the size")
        if new["pictures"] < old["pictures"] - 1:
            why.append("pictures are missing")
        if abs(new["seconds"] - old["seconds"]) > 0.15:
            why.append("another length")
        if new["took"] > old["took"] * 1.5 + 1:
            why.append("much slower")
    rows.append({"job": name, "old": old, "new": new, "why": why})
    short = lambda r: r.get("refused", "")[:70] and "refused: " + r["refused"][:70] or f"{r['bytes']:>9} bytes {r['pictures']:>4} pictures {r['seconds']:>5} s, took {r['took']} s"
    print(f"{'BAD ' if why else 'ok  '} {name}\n       {short(old)}\n       {short(new)}{'   ' + '; '.join(why) if why else ''}", flush=True)
    bad += [f"{name}: {w}" for w in why]
if a.report:
    a.report.write_text(json.dumps({"system": platform.platform(), "versions": versions, "rows": rows}, indent=1), "utf-8")
print(f"{len(rows) - len({b.split(':')[0] for b in bad})} of {len(rows)} jobs are as good as before or better.")
sys.exit(bool(bad))
