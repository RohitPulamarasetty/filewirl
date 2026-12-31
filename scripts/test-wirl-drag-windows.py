#!/usr/bin/env python3
"""Holds Shift and drags real files out of File Explorer onto Wirl.

The pointer and the keys go through SendInput, as a remote desktop's do;
nothing is injected into Filewirl. Each check looks at what appeared on disk or
on screen, and a picture is kept of each step. Needs pillow and pywinauto.

  test-wirl-drag-windows.py --app filewirl-studio.exe --shots shots
"""
import argparse
import ctypes
import math
import os
import shutil
import subprocess
import tempfile
import time
from ctypes import wintypes
from pathlib import Path

from PIL import Image, ImageGrab
from pywinauto import Desktop

user = ctypes.WinDLL("user32", use_last_error=True)
user.SetProcessDpiAwarenessContext(ctypes.c_void_p(-4))
user.FindWindowW.restype = user.GetForegroundWindow.restype = wintypes.HWND

parser = argparse.ArgumentParser()
parser.add_argument("--app", type=Path, required=True)
parser.add_argument("--shots", type=Path, default=Path("wirl-drag"))
options = parser.parse_args()
options.shots.mkdir(parents=True, exist_ok=True)

SHIFT, ESCAPE = 0x10, 0x1B
LEFT_DOWN, LEFT_UP, MOVE, ABSOLUTE, DESK = 0x2, 0x4, 0x1, 0x8000, 0x4000


class Mouse(ctypes.Structure):
    _fields_ = [("dx", wintypes.LONG), ("dy", wintypes.LONG), ("data", wintypes.DWORD),
                ("flags", wintypes.DWORD), ("time", wintypes.DWORD), ("extra", ctypes.c_size_t)]


class Key(ctypes.Structure):
    _fields_ = [("vk", wintypes.WORD), ("scan", wintypes.WORD), ("flags", wintypes.DWORD),
                ("time", wintypes.DWORD), ("extra", ctypes.c_size_t)]


class Either(ctypes.Union):
    _fields_ = [("mouse", Mouse), ("key", Key)]


class Input(ctypes.Structure):
    _fields_ = [("type", wintypes.DWORD), ("u", Either)]


def send(item):
    if user.SendInput(1, ctypes.byref(item), ctypes.sizeof(Input)) != 1:
        raise ctypes.WinError(ctypes.get_last_error())


def mouse(flags, x=0, y=0):
    send(Input(0, Either(mouse=Mouse(x, y, 0, flags, 0, 0))))


def key(code, up=False):
    send(Input(1, Either(key=Key(code, user.MapVirtualKeyW(code, 0), 2 if up else 0, 0, 0))))


def at():
    point = wintypes.POINT()
    user.GetCursorPos(ctypes.byref(point))
    return point.x, point.y


def move(x, y, steps=14, pause=0.015):
    left, top, wide, high = (user.GetSystemMetrics(n) for n in (76, 77, 78, 79))
    x0, y0 = at()
    for n in range(1, steps + 1):
        px, py = x0 + (x - x0) * n / steps, y0 + (y - y0) * n / steps
        mouse(MOVE | ABSOLUTE | DESK, round((px - left) * 65535 / (wide - 1)), round((py - top) * 65535 / (high - 1)))
        time.sleep(pause)


def shot(name):
    ImageGrab.grab(all_screens=True).save(options.shots / f"{name}.png")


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
    window = user.FindWindowW(None, "Filewirl Wirl")
    if not window or not user.IsWindowVisible(window):
        return None
    place = wintypes.RECT()
    user.GetWindowRect(window, ctypes.byref(place))
    return place.left, place.top, place.right - place.left, place.bottom - place.top


def drag(from_, shift="before"):
    move(*from_)
    mouse(LEFT_DOWN)
    time.sleep(0.05)
    if shift == "before":
        key(SHIFT)
    move(from_[0] + 60, from_[1] + 90)
    if shift == "after":
        time.sleep(0.4)
        assert not wheel(), "the wheel opened without Shift"
        key(SHIFT)


def release():
    mouse(LEFT_UP)
    time.sleep(0.05)
    key(SHIFT, up=True)


def segment(j, n):
    x, y, w, h = wheel()
    turn = math.radians(360 * j / n)
    return round(x + w / 2 + 143 / 420 * w * math.sin(turn)), round(y + h / 2 - 143 / 420 * h * math.cos(turn))


def check(name, function):
    began = time.time()
    function()
    print(f"ok   {name} ({time.time() - began:.1f} s)", flush=True)


files = Path(tempfile.mkdtemp(prefix="wirl-pictures-")).resolve()
Image.effect_noise((640, 480), 60).convert("RGB").save(files / "photo.png")
original = (files / "photo.png").read_bytes()
subprocess.run(["taskkill", "/f", "/im", "filewirl-studio.exe"], capture_output=True)
app = subprocess.Popen([str(options.app), "--background"])
try:
    time.sleep(8)
    assert app.poll() is None, "Filewirl did not stay in the background"
    assert not wheel(), "the wheel is showing"
    subprocess.Popen(["explorer.exe", str(files)])
    explorer = until("File Explorer", lambda: next((w for w in Desktop(backend="uia").windows(class_name="CabinetWClass") if files.name in w.window_text()), None), 40)
    time.sleep(3)
    user.SetWindowPos(explorer.handle, None, 40, 40, 900, 520, 0x4)
    user.SetForegroundWindow(explorer.handle)
    time.sleep(2)

    def picture():
        item = next((i for i in explorer.descendants(control_type="ListItem") if i.window_text().startswith("photo")), None)
        return item and item.rectangle()

    place = until("the file in Explorer", picture, 20)
    icon = (place.left + min(30, (place.right - place.left) // 2), (place.top + place.bottom) // 2)
    shot("0-explorer")

    def drop_runs_the_action():
        drag(icon)
        until("the wheel", wheel, 4)
        time.sleep(1.5)
        shot("1-wheel")
        # Clockwise from the top: Resize…, WebP, JPEG, Compress…, Make PDF, More tools.
        move(*segment(1, 6))
        time.sleep(0.4)
        shot("2-over-an-action")
        release()
        until("a new file", lambda: len(list(files.iterdir())) > 1, 30)
        time.sleep(1)
        shot("3-done")
        # Else Escape and Enter go to File Explorer.
        until("the wheel to have the keyboard", lambda: user.GetForegroundWindow() == user.FindWindowW(None, "Filewirl Wirl"), 3)
        assert (files / "photo.png").read_bytes() == original, "the original changed"
        new = [p.name for p in files.iterdir() if p.name != "photo.png"]
        print("     made:", new)
        assert new == ["photo.webp"], "the action under the pointer was WebP"

    def escape_closes():
        key(ESCAPE)
        key(ESCAPE, up=True)
        until("the wheel to close", lambda: not wheel(), 5)

    def shift_can_come_later():
        time.sleep(0.6)
        drag(icon, shift="after")
        until("the wheel", wheel, 4)
        time.sleep(0.5)
        key(SHIFT, up=True)
        until("the wheel to close with Shift let go", lambda: not wheel(), 3)
        mouse(LEFT_UP)

    def nothing_without_shift():
        time.sleep(0.6)
        drag(icon, shift="never")
        time.sleep(1)
        assert not wheel(), "the wheel opened without Shift"
        release()

    def dropped_in_the_middle_closes():
        time.sleep(0.6)
        count = len(list(files.iterdir()))
        drag(icon)
        until("the wheel", wheel, 4)
        time.sleep(0.8)
        x, y, w, h = wheel()
        move(x + w // 2, y + h // 2)
        time.sleep(0.3)
        release()
        until("the wheel to close", lambda: not wheel(), 4)
        time.sleep(0.5)
        assert len(list(files.iterdir())) == count, "something was made"

    def an_action_with_settings_opens_studio():
        time.sleep(0.6)
        count = len(list(files.iterdir()))
        drag(icon)
        until("the wheel", wheel, 4)
        time.sleep(1.5)
        move(*segment(0, 6))
        time.sleep(0.4)
        release()

        def studio():
            window = user.FindWindowW(None, "Filewirl Studio")
            return window and user.IsWindowVisible(window)

        until("Studio", studio, 20)
        until("the wheel to close", lambda: not wheel(), 4)
        time.sleep(3)
        shot("4-studio")
        assert len(list(files.iterdir())) == count, "something was made"

    check("Shift and drag, drop on an action", drop_runs_the_action)
    check("Escape closes the finished wheel", escape_closes)
    check("Shift after the drag began, then let go", shift_can_come_later)
    check("no Shift, no wheel", nothing_without_shift)
    check("dropped in the middle does nothing", dropped_in_the_middle_closes)
    check("dropped on Resize, Studio opens", an_action_with_settings_opens_studio)
    assert (files / "photo.png").read_bytes() == original
    print("passed")
finally:
    mouse(LEFT_UP)
    key(SHIFT, up=True)
    subprocess.run(["taskkill", "/f", "/im", "filewirl-studio.exe"], capture_output=True)
    for window in Desktop(backend="uia").windows(class_name="CabinetWClass"):
        if files.name in window.window_text():
            window.close()
    shutil.rmtree(files, ignore_errors=True)
