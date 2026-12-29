#!/usr/bin/env python3
"""Opens Wirl from the file menu's command on native Wayland, with no X server, and uses it.

  test-wayland-wheel.py --app filewirl-studio --shots shots

Runs sway without a screen. The wheel must be drawn, both when it starts the
app and when Studio is already open, and pressing 2 must save the WebP copy.
Needs sway, swaybg, grim, wtype and pillow.
"""
import argparse
import json
import os
import shutil
import subprocess
import sys
import tempfile
import time
from pathlib import Path

from PIL import Image

parser = argparse.ArgumentParser()
parser.add_argument("--app", required=True)
parser.add_argument("--shots", type=Path, default=Path("wayland-wheel"))
options = parser.parse_args()
options.shots.mkdir(parents=True, exist_ok=True)
BACK = (32, 128, 64)


def windows(node):
    if node.get("pid"):
        yield node
    for child in node.get("nodes", []) + node.get("floating_nodes", []):
        yield from windows(child)


def check(name, studio_first):
    run = Path(tempfile.mkdtemp(prefix="wayland-"))
    home, files = run / "home", run / "files"
    home.mkdir(), files.mkdir()
    env = {**os.environ, "HOME": str(home), "XDG_RUNTIME_DIR": str(run), "XDG_SESSION_TYPE": "wayland", "XDG_CURRENT_DESKTOP": "sway"}
    env.pop("DISPLAY", None)
    bus = subprocess.run(["dbus-daemon", "--session", "--fork", "--print-address"], env=env, capture_output=True, text=True, check=True)
    env["DBUS_SESSION_BUS_ADDRESS"] = bus.stdout.strip()
    (run / "conf").write_text("xwayland disable\noutput HEADLESS-1 resolution 1280x900\noutput * bg #208040 solid_color\n"
                              'for_window [title="Filewirl Wirl"] floating enable\n')
    desk = subprocess.Popen(["sway", "-c", str(run / "conf")], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
                            env=env | {"WLR_BACKENDS": "headless", "WLR_LIBINPUT_NO_DEVICES": "1", "WLR_RENDERER": "pixman"})
    log = open(options.shots / f"{name}.log", "w")
    started = [desk]

    def start(*arguments):
        started.append(subprocess.Popen([options.app, *map(str, arguments)], env=env, stdout=log, stderr=log))

    def until(what, probe, seconds):
        end = time.time() + seconds
        while time.time() < end:
            if found := probe():
                return found
            time.sleep(0.2)
        subprocess.run(["grim", str(options.shots / f"{name}-failed.png")], env=env)
        raise RuntimeError(f"waited {seconds} s for {what}")

    def shown(title):
        tree = subprocess.run(["swaymsg", "-r", "-t", "get_tree", "-s", str(next(run.glob("sway-ipc*")))], env=env, capture_output=True, text=True).stdout
        return next((w["rect"] for w in windows(json.loads(tree or "{}")) if w["name"] == title), None)

    def drawn(title):
        """How many colours the window shows; an undrawn one shows what is behind it."""
        place = shown(title)
        if not place:
            return 0
        path = options.shots / f"{name}.png"
        subprocess.run(["grim", str(path)], env=env, check=True)
        x, y, w, h = (place[k] for k in ("x", "y", "width", "height"))
        with Image.open(path) as picture:
            middle = picture.convert("RGB").crop((x + w // 4, y + h // 4, x + w * 3 // 4, y + h * 3 // 4))
            return len(middle.getcolors(1 << 24))

    try:
        env["WAYLAND_DISPLAY"] = until("sway", lambda: next((s.name for s in run.glob("wayland-*") if s.suffix != ".lock"), None), 15)
        until("sway's socket", lambda: next(run.glob("sway-ipc*"), None), 10)
        if studio_first:
            start()
            until("Studio", lambda: drawn("Filewirl Studio") > 200, 40)
        photo = files / "photo.png"
        Image.effect_noise((640, 480), 60).convert("RGB").save(photo)
        original = photo.read_bytes()
        began = time.time()
        start("--wirl", photo)
        until("the wheel's window", lambda: shown("Filewirl Wirl"), 30)
        # Behind an undrawn wheel, Studio alone could show many colours: its page is hidden first.
        if studio_first:
            subprocess.run(["swaymsg", "-s", str(next(run.glob("sway-ipc*"))), '[title="Filewirl Studio"] move scratchpad'], env=env, capture_output=True)
        until("the wheel to be drawn", lambda: drawn("Filewirl Wirl") > 200, 15)
        print(f"ok   {name}: drawn after {time.time() - began:.1f} s", flush=True)
        time.sleep(1)
        # The first moment of a new virtual keyboard is lost in any window, so it waits before and after.
        subprocess.run(["wtype", "-s", "800", "-d", "200", "2", "-s", "800"], env=env, check=True)
        made = until("the WebP copy", lambda: [p for p in files.iterdir() if p != photo and p.suffix == ".webp"], 15)
        with Image.open(made[0]) as picture:
            assert picture.format == "WEBP" and picture.size == (640, 480)
        assert photo.read_bytes() == original, "the original changed"
        time.sleep(1)
        drawn("Filewirl Wirl")
        print(f"ok   {name}: pressing 2 made {made[0].name}", flush=True)
        return True
    except (RuntimeError, AssertionError) as problem:
        print(f"FAIL {name}: {problem}", flush=True)
        return False
    finally:
        for process in reversed(started):
            process.kill()
            process.wait()
        log.close()
        shutil.rmtree(run, ignore_errors=True)


results = [check("the wheel starts the app", False), check("Studio is already open", True)]
sys.exit(not all(results))
