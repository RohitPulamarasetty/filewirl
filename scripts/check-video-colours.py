#!/usr/bin/env python3
"""Check that every video tool keeps the colours of a film.

    check-video-colours.py ENGINE

Films of twelve colour patches are written with the colour rules real cameras,
recorders and web videos use (BT.709 and BT.601, limited and full range, with
and without a label). Each result is read back by the rules it declares itself.
A film without a label is read as players do: HD is BT.709, the rest BT.601.
Needs numpy, pillow and av.
"""
import argparse, json, os, pathlib, subprocess, sys, tempfile
from concurrent.futures import ThreadPoolExecutor

import av
import numpy as np
from PIL import Image

parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
parser.add_argument("engine")
parser.add_argument("--jobs", type=int, default=3)
parser.add_argument("--only", default="")
args = parser.parse_args()
ENGINE = os.path.abspath(args.engine)
WORK = tempfile.TemporaryDirectory()
MATRIX = {"bt709": (.2126, .0722), "bt601": (.299, .114)}
# Coded values, so nothing is lost before the tool runs. Four across, three down.
PATCHES = [(191, 191, 191), (191, 191, 0), (0, 191, 191), (0, 191, 0), (191, 0, 191), (191, 0, 0),
           (0, 0, 191), (16, 16, 16), (235, 235, 235), (200, 120, 90), (60, 90, 140), (40, 80, 40)]
# Two conversions and lossy encoders move a colour by up to 8 of 255. The wrong matrix moves it by 30.
LIMIT = 10


def coded(rgb, matrix, full):
    kr, kb = MATRIX[matrix]
    r, g, b = (c / 255 for c in rgb)
    y = kr * r + (1 - kr - kb) * g + kb * b
    u, v = (b - y) / (2 - 2 * kb), (r - y) / (2 - 2 * kr)
    return (y * 255, 128 + u * 255, 128 + v * 255) if full else (16 + 219 * y, 128 + 224 * u, 128 + 224 * v)


def shown(y, u, v, matrix, full):
    kr, kb = MATRIX[matrix]
    y, u, v = float(y), float(u) - 128, float(v) - 128
    y, u, v = (y / 255, u / 255, v / 255) if full else ((y - 16) / 219, u / 224, v / 224)
    r, b = y + (2 - 2 * kr) * v, y + (2 - 2 * kb) * u
    return [min(255, max(0, c * 255)) for c in (r, (y - kr * r - kb * b) / (1 - kr - kb), b)]


def film(path, codec, size, matrix, full=False, label=True):
    w, h = size
    planes = [np.zeros((h, w), np.uint8), np.zeros((h // 2, w // 2), np.uint8), np.zeros((h // 2, w // 2), np.uint8)]
    for i, patch in enumerate(PATCHES):
        for n, (plane, value) in enumerate(zip(planes, coded(patch, matrix, full))):
            k = 2 if n else 1
            plane[i // 4 * h // 3 // k:(i // 4 + 1) * h // 3 // k, i % 4 * w // 4 // k:(i % 4 + 1) * w // 4 // k] = round(value)
    with av.open(str(path), "w") as out:
        fast = {"q": "2"} if codec == "mjpeg" else {"crf": "8"} if codec == "libx264" else {"crf": "8", "b": "0", "deadline": "realtime", "cpu-used": "8"} if codec == "libvpx-vp9" else {"b": "6M", "deadline": "realtime"}
        stream = out.add_stream(codec, rate=24, options=fast)
        stream.width, stream.height, stream.pix_fmt = w, h, "yuvj420p" if full and codec in ("libx264", "mjpeg") else "yuv420p"
        about = stream.codec_context
        if label:
            about.colorspace = about.color_primaries = about.color_trc = 1 if matrix == "bt709" else 6
            about.color_range = 2 if full else 1
        for _ in range(24):
            frame = av.VideoFrame(w, h, stream.pix_fmt)
            for plane, data in zip(frame.planes, planes):
                rows = np.zeros((plane.height, plane.line_size), np.uint8)
                rows[:, :data.shape[1]] = data
                plane.update(rows.tobytes())
            if label:
                frame.colorspace, frame.color_range = about.colorspace, about.color_range
            out.mux(stream.encode(frame))
        out.mux(stream.encode(None))


def moving_gif(path, size):
    w, h = size
    pixels = np.zeros((h, w, 3), np.uint8)
    for i, patch in enumerate(PATCHES):
        pixels[i // 4 * h // 3:(i // 4 + 1) * h // 3, i % 4 * w // 4:(i % 4 + 1) * w // 4] = patch
    frames = []
    for n in range(6):
        pixels[:4, :4] = n * 40
        frames.append(Image.fromarray(pixels))
    frames[0].save(path, save_all=True, append_images=frames[1:], duration=100, loop=0)


def patches(path):
    """The twelve colours a player shows, and how the file describes itself."""
    if path.suffix in (".png", ".jpg", ".gif", ".webp"):
        pixels = np.asarray(Image.open(path).convert("RGB")).astype(float)
        h, w = pixels.shape[:2]
        return path.suffix, [pixels[(2 * (i // 4) + 1) * h // 6, (2 * (i % 4) + 1) * w // 8] for i in range(12)]
    with av.open(str(path)) as c:
        frame = [f for f in c.decode(video=0)][3]
    h, w, name = frame.height, frame.width, frame.format.name
    if name not in ("yuv420p", "yuvj420p", "yuv444p", "yuvj444p", "yuv422p10le"):
        raise AssertionError(f"this check can't read {name}")
    planes = [np.frombuffer(p, np.uint8).reshape(-1, p.line_size) for p in frame.planes]
    if "10" in name:
        planes = [p.view("<u2") / 4 for p in planes]
    full = int(frame.color_range) == 2 or "j" in name
    matrix = {1: "bt709", 5: "bt601", 6: "bt601"}.get(int(frame.colorspace), "bt709" if min(w, h) >= 720 else "bt601")
    k, down = 1 if "444" in name else 2, 2 if "420" in name else 1
    found = []
    for i in range(12):
        y, x = (2 * (i // 4) + 1) * h // 6, (2 * (i % 4) + 1) * w // 8
        found.append(shown(planes[0][y, x], planes[1][y // down, x // k], planes[2][y // down, x // k], matrix, full))
    return f"{name} matrix {int(frame.colorspace)} range {int(frame.color_range)}", found


HD, SD = (1280, 720), (640, 480)
# VP8 is BT.601 by its own rules, at every size.
SOURCES = {
    "h264-hd-709": ("libx264", HD, "bt709"), "h264-sd-601": ("libx264", SD, "bt601"), "h264-hd-601": ("libx264", HD, "bt601"), "h264-sd-709": ("libx264", SD, "bt709"),
    "h264-hd-full": ("libx264", HD, "bt709", True), "h264-hd-plain": ("libx264", HD, "bt709", False, False), "h264-sd-plain": ("libx264", SD, "bt601", False, False),
    "vp9-hd-709": ("libvpx-vp9", HD, "bt709"), "vp9-sd-601": ("libvpx-vp9", SD, "bt601"), "vp9-hd-601": ("libvpx-vp9", HD, "bt601"), "vp9-hd-full": ("libvpx-vp9", HD, "bt709", True),
    "vp9-hd-plain": ("libvpx-vp9", HD, "bt709", False, False), "vp8-hd": ("libvpx", HD, "bt601", False, False), "vp8-sd": ("libvpx", SD, "bt601", False, False),
    # Older cameras. JPEG is BT.601 in full range, at every size.
    "mjpeg-hd": ("mjpeg", HD, "bt601", True, False), "mjpeg-sd": ("mjpeg", SD, "bt601", True, False),
    "gif-hd": (None, HD), "gif-sd": (None, SD),
}
JOBS = [("video-convert", "mp4", {}), ("video-convert", "mp4", {"aspect": True}), ("video-convert", "mov", {"flip": "horizontal"}), ("video-convert", "webm", {}),
        ("video-convert", "webm", {"flip": "horizontal"}), ("video-convert", "mkv", {"preset": "480p"}), ("video-convert", "gif", {}),
        ("video-frames", "png", {}), ("video-frames", "jpg", {}), ("video-merge", "mp4", {}), ("video-merge", "webm", {})]
if sys.platform == "darwin":
    # Apple's converter picks the range by what it saves.
    JOBS += [("video-convert", "mp4", {"preset": "hevc-1080p", "flip": "horizontal"}), ("video-convert", "mov", {"preset": "prores"}), ("video-convert", "mov", {"preset": "prores", "flip": "horizontal"})]
films = {}
for name, (codec, size, *more) in SOURCES.items():
    if args.only in name:
        path = films[name] = pathlib.Path(WORK.name) / f"{name}.{'gif' if codec is None else 'mov' if codec == 'mjpeg' else 'mp4' if codec == 'libx264' else 'webm'}"
        moving_gif(path, size) if codec is None else film(path, codec, size, *more)


def distance(found):
    return float(np.abs(np.array(found, float) - np.array(PATCHES)).max())


def check(item):
    name, (tool, to, options) = item
    source, label = films[name], f"{name:14} {tool:13} {to:4} {json.dumps(options)}"
    options = dict(options)
    if options.get("aspect"):
        options["aspect"] = "16:9" if SOURCES[name][1] == HD else "4:3"
    with tempfile.TemporaryDirectory(dir=WORK.name) as folder:
        inputs = [source, source] if tool == "video-merge" else [source]
        run = subprocess.run([ENGINE, "tool", tool, *map(str, inputs), "--output-dir", folder, "--to", to, "--options", json.dumps(options)], capture_output=True, text=True, encoding="utf-8", timeout=300)
        made = [p for p in pathlib.Path(folder).rglob("*") if p.is_file()]
        if run.returncode or not made:
            said = (run.stdout + run.stderr).strip().splitlines()[-1:]
            said = said[0] if said else "nothing was made"
            # No decoder or encoder on this system.
            fits = "codec_unavailable" in said or "Install FFmpeg" in said
            return "skipped" if fits else "FAIL", label, said[-230:]
        try:
            kind, found = patches(made[0])
        except AssertionError as error:
            return "FAIL", label, str(error)
        if options.get("flip"):
            found = [found[i // 4 * 4 + 3 - i % 4] for i in range(12)]
        off = distance(found)
        worst = int(np.abs(np.array(found, float) - np.array(PATCHES)).max(1).argmax())
        text = f"{kind}: off by {off:.0f}" + (f", {PATCHES[worst]} became {tuple(round(float(c)) for c in found[worst])}" if off > LIMIT else "")
        return ("ok" if off <= LIMIT else "FAIL"), label, text


for name, path in films.items():
    off = distance(patches(path)[1])
    if off > 6:
        sys.exit(f"The test film {name} is wrong itself, off by {off:.0f}.")
count = {"ok": 0, "FAIL": 0, "skipped": 0}
with ThreadPoolExecutor(args.jobs) as pool:
    for state, label, text in pool.map(check, [(n, j) for n in films for j in JOBS]):
        count[state] += 1
        print(f"{state:8}{label} {text}", flush=True)
print(f"{count['ok']} of {sum(count.values())} films keep their colours, {count['FAIL']} do not, {count['skipped']} can't be made on this system")
sys.exit(bool(count["FAIL"]) or not count["ok"])
