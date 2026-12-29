#!/usr/bin/env python3
"""Holds Shift and drags real files out of a real file manager onto Wirl.

Runs on an X11 display that already has a window manager. The pointer and the
keys are real X events (xdotool); nothing is injected into Filewirl. Each check
looks at what appeared on disk or on screen, and a picture is kept of each step.

  test-wirl-drag-linux.py --app /usr/bin/filewirl-studio --manager thunar --shots shots
"""
import argparse
import math
import os
import shutil
import signal
import subprocess
import sys
import tempfile
import time
from pathlib import Path

from PIL import Image, ImageChops

parser = argparse.ArgumentParser()
parser.add_argument("--app", required=True)
parser.add_argument("--manager", default="thunar", choices=["thunar", "nautilus", "pcmanfm-qt", "dolphin"])
parser.add_argument("--shots", type=Path, default=Path("wirl-drag"))
options = parser.parse_args()
options.shots.mkdir(parents=True, exist_ok=True)

home = Path(tempfile.mkdtemp(prefix="wirl-home-"))
files = home / "Pictures"
files.mkdir()
env = {**os.environ, "HOME": str(home), "XDG_CONFIG_HOME": str(home / ".config"),
       "XDG_DATA_HOME": str(home / ".local/share"), "XDG_CACHE_HOME": str(home / ".cache"),
       "GDK_BACKEND": "x11", "QT_QPA_PLATFORM": "xcb", "NO_AT_BRIDGE": "1"}
started = []


def run(*args, check=True):
    return subprocess.run([str(a) for a in args], check=check, capture_output=True, text=True, env=env).stdout


def start(*args, log):
    process = subprocess.Popen([str(a) for a in args], env=env, start_new_session=True,
                               stdout=open(options.shots / f"{log}.log", "w"), stderr=subprocess.STDOUT)
    started.append(process)
    return process


def shot(name):
    run("import", "-window", "root", options.shots / f"{options.manager}-{name}.png")


def until(what, probe, seconds=15):
    end = time.time() + seconds
    while time.time() < end:
        found = probe()
        if found:
            return found
        time.sleep(0.05)
    shot("failed")
    raise SystemExit(f"FAILED: waited {seconds} s for {what}")


def wheel():
    """The wheel's window while it is on screen."""
    found = run("xdotool", "search", "--onlyvisible", "--name", "^Filewirl Wirl$", check=False).split()
    if not found:
        return None
    place = dict(line.split("=") for line in run("xdotool", "getwindowgeometry", "--shell", found[0]).split())
    return tuple(int(place[k]) for k in ("X", "Y", "WIDTH", "HEIGHT"))


def move(x, y, steps=12, pause=0.015):
    x0, y0 = (int(v.split(":")[1]) for v in run("xdotool", "getmouselocation").split()[:2])
    for n in range(1, steps + 1):
        run("xdotool", "mousemove", round(x0 + (x - x0) * n / steps), round(y0 + (y - y0) * n / steps))
        time.sleep(pause)


def drag(from_, shift="before"):
    move(*from_)
    run("xdotool", "mousedown", 1)
    if shift == "before":
        run("xdotool", "keydown", "shift")
    move(from_[0] + 60, from_[1] + 90)
    if shift == "after":
        time.sleep(0.3)
        assert not wheel(), "the wheel opened without Shift"
        run("xdotool", "keydown", "shift")


def release():
    run("xdotool", "mouseup", 1)
    run("xdotool", "keyup", "shift")


def made():
    return sorted(p.name for p in files.iterdir()) != before


def closing_without_a_tray():
    """This desktop has no tray: closing quits, unless a start at sign-in was chosen."""
    studio = lambda: run("xdotool", "search", "--onlyvisible", "--name", "^Filewirl Studio$", check=False).split()
    entry = home / ".config/autostart/filewirl.desktop"

    def opened(name):
        process = start(options.app, log=name)
        until("Studio", studio, 30)
        time.sleep(6)  # The wheel is made ahead of the first drag; it must not keep the app.
        return process

    app = opened("close-quits")
    run("wmctrl", "-c", "Filewirl Studio")
    until("Filewirl to quit when its window is closed", lambda: app.poll() is not None, 20)
    assert app.returncode == 0, f"it ended with {app.returncode}"

    entry.parent.mkdir(parents=True, exist_ok=True)
    entry.write_text(f"[Desktop Entry]\nType=Application\nName=Filewirl\nExec={options.app} --background\n")
    app = opened("close-waits")
    run("wmctrl", "-c", "Filewirl Studio")
    until("the window to close", lambda: not studio(), 10)
    time.sleep(3)
    assert app.poll() is None, "it quit although it should wait for drags from sign-in"
    start(options.app, log="reopened")
    until("the window to come back", studio, 15)
    entry.unlink()
    run("wmctrl", "-c", "Filewirl Studio")
    until("Filewirl to quit once that is turned off", lambda: app.poll() is not None, 20)


def check(name, function):
    began = time.time()
    function()
    print(f"ok   {name} ({time.time() - began:.1f} s)", flush=True)


Image.effect_noise((640, 480), 60).convert("RGB").save(files / "photo.png")
# Stays when the picture is moved away, so the folder never looks empty.
(files / "a-note.txt").write_text("Stays here.\n")
before = ["a-note.txt", "photo.png"]
original = (files / "photo.png").read_bytes()

try:
    check("closing the window without a tray", closing_without_a_tray)
    app = start(options.app, "--background", log="app")
    time.sleep(6)
    assert app.poll() is None, "Filewirl did not stay in the background"
    assert not run("xdotool", "search", "--onlyvisible", "--name", "Filewirl", check=False).split(), "a window opened"
    start(options.manager, files, log=options.manager)
    window = until("the file manager", lambda: run("xdotool", "search", "--onlyvisible", "--class", options.manager, check=False).split())
    time.sleep(3)
    window = run("xdotool", "getactivewindow").strip()
    run("xdotool", "windowsize", window, 760, 480, "windowmove", window, 60, 60)
    time.sleep(1.5)
    # The picture's icon: found by what changes when it goes away.
    run("xdotool", "mousemove", 1000, 800)
    time.sleep(0.6)
    run("import", "-window", "root", home / "with.png")
    (files / "photo.png").rename(home / "photo.png")
    time.sleep(1.8)
    run("import", "-window", "root", home / "without.png")
    (home / "photo.png").rename(files / "photo.png")
    time.sleep(1.8)
    # The status bar changes too, so keep to the middle of the window.
    region = (60, 140, 820, 480)
    changed = ImageChops.difference(Image.open(home / "with.png").convert("RGB").crop(region),
                                    Image.open(home / "without.png").convert("RGB").crop(region)).convert("L").point(lambda v: 255 * (v > 24))
    box = changed.getbbox()
    assert box, "the file is not visible in the file manager"
    # Other icons can shift a little; the picture is the last one in the row.
    columns = [any(changed.crop((x, box[1], x + 1, box[3])).getextrema()) for x in range(box[0], box[2])]
    left = right = len(columns)
    while left > 0 and any(columns[max(0, left - 14):left]):
        left -= 1
    box = (box[0] + left, box[1], box[0] + right, box[3])
    # Held by the name, a second press can start a rename in Dolphin, and the
    # next drag then carries the marked letters instead of the file.
    assert box[3] - box[1] > 40, "the file manager draws no icon to hold the file by: is its icon theme installed?"
    icon = (region[0] + (box[0] + box[2]) // 2, region[1] + box[1] + min(30, (box[3] - box[1]) // 3))
    shot("0-manager")

    def segment(j, n):
        x, y, w, h = wheel()
        turn = math.radians(360 * j / n)
        return round(x + w / 2 + 143 / 420 * w * math.sin(turn)), round(y + h / 2 - 143 / 420 * h * math.cos(turn))

    def drawn(name):
        """How much of the wheel's square looks different from before."""
        x, y, w, h = wheel()
        area = (max(x, 0), max(y, 0), x + w, y + h)
        a, b = (Image.open(options.shots / f"{options.manager}-{n}.png").convert("RGB").crop(area) for n in ("0-manager", name))
        r, g, b = ImageChops.difference(a, b).split()
        most = ImageChops.lighter(ImageChops.lighter(r, g), b).point(lambda v: 255 * (v > 3))
        return most.histogram()[255] / (most.width * most.height)

    def drop_runs_the_action():
        drag(icon)
        until("the wheel", wheel, 4)
        time.sleep(1.2)
        shot("1-wheel")
        share = drawn("1-wheel")
        print(f"     drawn: {share:.0%} of its square")
        assert share > 0.5, "the wheel is open but was not drawn"
        # Clockwise from the top: Resize…, WebP, JPEG, Compress…, Make PDF, More tools.
        move(*segment(1, 6))
        time.sleep(0.3)
        shot("2-over-an-action")
        release()
        until("a new file", made, 20)
        time.sleep(0.8)
        shot("3-done")
        assert (files / "photo.png").read_bytes() == original, "the original changed"
        new = [p.name for p in files.iterdir() if p.name not in before]
        print("     made:", new)
        assert new == ["photo.webp"], "the action under the pointer was WebP"

    def shift_can_come_later():
        run("xdotool", "key", "Escape")
        until("the wheel to close", lambda: not wheel(), 5)
        time.sleep(0.5)
        drag(icon, shift="after")
        until("the wheel", wheel, 4)
        # The pointer rests from here on. The files must still reach the wheel.
        time.sleep(1.2)
        shot("5-resting")
        share = drawn("5-resting")
        print(f"     drawn under a resting pointer: {share:.0%} of its square", flush=True)
        assert share > 0.5, "the wheel stays blank while the pointer rests"
        time.sleep(1)
        assert wheel(), "the wheel left while Shift was still held"
        run("xdotool", "keyup", "shift")
        until("the wheel to close with Shift let go", lambda: not wheel(), 3)
        release()

    def nothing_without_shift():
        time.sleep(0.5)
        drag(icon, shift="never")
        time.sleep(1)
        assert not wheel(), "the wheel opened without Shift"
        release()
        # Some file managers now ask whether to copy or move.
        time.sleep(0.3)
        run("xdotool", "key", "Escape")

    def dropped_beside_it_closes():
        time.sleep(0.5)
        count = len(list(files.iterdir()))
        drag(icon)
        until("the wheel", wheel, 4)
        time.sleep(0.8)
        x, y, w, h = wheel()
        move(x + w // 2, y + h // 2)
        time.sleep(0.3)
        release()  # In the middle: no action.
        until("the wheel to close", lambda: not wheel(), 4)
        time.sleep(0.5)
        assert len(list(files.iterdir())) == count, "something was made"

    def an_action_with_settings_opens_studio():
        time.sleep(0.5)
        count = len(list(files.iterdir()))
        drag(icon)
        until("the wheel", wheel, 4)
        time.sleep(1.2)
        move(*segment(0, 6))
        time.sleep(0.3)
        release()
        until("Studio", lambda: run("xdotool", "search", "--onlyvisible", "--name", "^Filewirl Studio$", check=False).split(), 15)
        until("the wheel to close", lambda: not wheel(), 4)
        time.sleep(2)
        shot("4-studio")
        assert len(list(files.iterdir())) == count, "something was made"

    check("Shift and drag, drop on an action", drop_runs_the_action)
    check("Shift after the drag began, then let go", shift_can_come_later)
    check("no Shift, no wheel", nothing_without_shift)
    check("dropped in the middle does nothing", dropped_beside_it_closes)
    check("dropped on Resize, Studio opens", an_action_with_settings_opens_studio)
    assert (files / "photo.png").read_bytes() == original
    print("passed with", options.manager)
finally:
    run("xdotool", "mouseup", 1, "keyup", "shift", check=False)
    for process in started:
        try:
            os.killpg(process.pid, signal.SIGTERM)
        except ProcessLookupError:
            pass
    shutil.rmtree(home, ignore_errors=True)
