"""Change every setting of every Studio tool in the real window and compare the
files it saves, read back with other libraries.

    python scripts/test-studio-real.py --app Test.app [--tools a,b] [--part 1/3] --report out.json

A setting passes when the control shows the change, Studio saves a file that
differs from the default one in a way the independent reader can see, and Reset
puts every control back. A refusal, a failure, the same file or a control that
is never on is a problem too, unless studio_expected.py gives the reason; a
reason there that no longer applies is a problem as well.
Exits 1 when any tool has a problem, could not save its file, reported a page
error, changed an original, or was not tried at all.
"""
import argparse
import base64
import hashlib
import json
import os
import re
import platform
import shutil
import subprocess
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
from studio_driver import Studio, beside
import studio_expected
from studio_fixtures import Fixtures
from studio_measure import differences, measure

ROOT = Path(__file__).resolve().parent.parent
TOOLS = json.loads((ROOT / "apps/studio/src/toolRegistry.json").read_text())
INVENTORY_FILE = Path(__file__).with_name("studio_settings.json")
INVENTORY = json.loads(INVENTORY_FILE.read_text("utf-8")) if INVENTORY_FILE.exists() else {}
SKIP = re.compile(r"^(Reset|Save these settings as a look|Delete the look|Hide settings|Close (settings|result)|What else|Which videos|Details|Advanced|Export options)")
# With --limits only number fields are tried, at the lowest and highest value the page allows.
LIMITS = False
# Steps that give a tool what it cannot start without.
NEEDS = {
    "pdf-extract": lambda s: s.press("Page 3: source", "main"),
    "pdf-rotate": lambda s: s.press("Rotate page 1 right", "main"),
    "pdf-redact": lambda s: s.press("Add an area to this page"),
    "pdf-protect": lambda s: (s.fill("Password", "test-pass", exact=True), s.fill("Confirm", "test-pass")),
    "pdf-header-footer": lambda s: s.fill("Header centre", "Quarterly {page}"),
    "pdf-fill": lambda s: s.fill("Full name", "Alex Morgan", exact=True),
    "pdf-crop": lambda s: s.fill("Top", "10", exact=True),
    "watermark": lambda s: s.fill("Watermark text", "Sample words"),
    "redact": lambda s: s.press("Add area"),
    "audio-tags": lambda s: s.fill("Title", "New title", exact=True),
    "qr-create": lambda s: s.fill("Text or link", "https://example.org/a"),
    "barcode-create": lambda s: s.fill("Text or number", "ABC-123"),
    "pdf-unlock": lambda s: (s.fill("Password", "open-me", "main"), s.press(re.compile("^(Unlock|Open)$"), "main")) if not s.js("!!document.querySelector('.tool-action-bar')") else None,
    "file-split": lambda s: (s.press("KB", "settings", exact=True) if s.find("KB", "settings", exact=True) else None, s.fill("Part size", "0.1", exact=True)),
    "pdf-image-watermark": lambda s: s.give_picture("PNG, JPEG or WebP", s.fixtures.on_white()),
    "pdf-sign": lambda s: s.press("Date", "settings", exact=True, kinds=["toggle"]),
}
# Tools whose answer is on the page, not in a file.
def checksums(s):
    """The checksums on the page, each compared with one made here."""
    shown = s.js("[...document.querySelectorAll('.hash-value')].map((e) => e.value)")
    right = [hashlib.sha256(p.read_bytes()).hexdigest() for p in s.fixtures.for_tool("checksum")]
    assert not shown or shown == right, f"the page shows {shown}, the files have {right}"
    return shown


SHOWN = {
    "palette": lambda s: sorted({str(c["state"]) for c in s.controls("settings") if re.fullmatch("#[0-9A-Fa-f]{6}", str(c["state"]))}),
    "checksum": checksums,
}
# Tools that start without help but whose default does not suit a small test file.
EVERY_TIME = {"file-split"}


class Person(Studio):
    def fill(self, name, value, *areas, **how):
        c = self.until(lambda: self.find(name, *(areas or ("settings", "preview", "main", "dialog")), kinds=["text", "textarea", "number", "password", "search", "color", "range"], **how), f"no field {name!r}", 4)
        done = self.d("set", c["i"], str(value))
        assert done is True, f"{name}: {done}"
        return c

    def give_picture(self, label, path):
        """Gives a file field a real picture, as its chooser would."""
        data = base64.b64encode(path.read_bytes()).decode()
        assert self.js(f"""(() => {{ const e = [...document.querySelectorAll('input[type=file]')].find((i) => i.labels?.[0]?.textContent.includes({json.dumps(label)}) && i.getClientRects().length);
            if (!e) return false; const bytes = Uint8Array.from(atob({json.dumps(data)}), (c) => c.charCodeAt(0));
            const box = new DataTransfer(); box.items.add(new File([bytes], {json.dumps(path.name)}, {{ type: 'image/png' }})); e.files = box.files; e.dispatchEvent(new Event('change', {{ bubbles: true }})); return true }})()"""), f"no file field named {label}"


def label(c):
    return " / ".join(x for x in (c["group"], c["name"]) if x)


def key(c):
    return (c["kind"], c["group"], c["name"], c["nth"])


def read(path):
    try:
        return measure(path)
    except Exception as e:  # noqa: BLE001 - a file no other program can read is this tool's failure, not the run's
        raise AssertionError(f"{path.name} was saved but cannot be read: {type(e).__name__}: {str(e)[:120]}") from None


def holders(path):
    """Windows' own answer to which programs have the file open."""
    import ctypes
    from ctypes import wintypes as w

    class Process(ctypes.Structure):
        _fields_ = [("pid", w.DWORD), ("started", w.FILETIME), ("app", w.WCHAR * 256), ("service", w.WCHAR * 64),
                    ("kind", ctypes.c_int), ("status", w.ULONG), ("session", w.DWORD), ("restartable", w.BOOL)]

    kernel = ctypes.WinDLL("kernel32")
    kernel.OpenProcess.restype = w.HANDLE

    def program(pid):  # by its file: the name above is only what the program calls itself
        size, text, process = w.DWORD(1024), ctypes.create_unicode_buffer(1024), kernel.OpenProcess(0x1000, False, pid)
        if process:
            kernel.QueryFullProcessImageNameW(w.HANDLE(process), 0, text, ctypes.byref(size))
            kernel.CloseHandle(w.HANDLE(process))
        return text.value.replace("\\", "/").rsplit("/", 1)[-1]

    rm, session, name = ctypes.WinDLL("rstrtmgr"), w.DWORD(), ctypes.create_unicode_buffer(33)
    if rm.RmStartSession(ctypes.byref(session), 0, name):
        return ["unknown"]
    try:
        needed, count, why, found = w.UINT(), w.UINT(16), w.DWORD(), (Process * 16)()
        if rm.RmRegisterResources(session, 1, (w.LPCWSTR * 1)(str(path)), 0, None, 0, None) or \
                rm.RmGetList(session, ctypes.byref(needed), ctypes.byref(count), found, ctypes.byref(why)):
            return ["unknown"]
        return [f"{x.app or x.service} ({program(x.pid) or x.pid})" for x in found[:count.value]]
    finally:
        rm.RmEndSession(session)


def remove(path, seconds=10):
    """Windows' virus scanner or search may read a new file for a moment. Filewirl may not:
    what it has saved, a person can move or delete at once."""
    end, told = time.monotonic() + seconds, None
    while True:
        try:
            return shutil.rmtree(path) if path.is_dir() else path.unlink()
        except PermissionError:
            if os.name != "nt" or path.is_dir():
                raise
            who = holders(path)
            assert not any("filewirl" in x.lower() for x in who), f"Filewirl still holds {path.name} after saving it: {who}"
            assert time.monotonic() < end, f"{path.name} is still held after {seconds} s by {who or 'nobody Windows can name'}"
            if who != told:
                print(f"  {path.name} was held for a moment by {who or 'a program that has let go'}", flush=True)
            told = who
            time.sleep(0.1)


class Tool:
    # False leaves the tool as it opens, without what it needs to start.
    ready = True

    def __init__(self, studio, fixtures, tool):
        self.s, self.fx, self.id, self.title = studio, fixtures, tool["id"], tool["title"]
        self.s.fixtures = fixtures
        self.out = fixtures.folder / "chosen folder"
        self.out.mkdir(exist_ok=True)
        self.record = {"tool": self.id, "title": self.title, "tested": [], "problems": []}
        self.tried = set()
        self.idle = {}  # controls that were off, with the reason they give

    def settings(self):
        seen, found = {}, []
        for c in self.s.controls("settings"):
            base = (c["kind"], c["group"], c["name"])
            c["nth"] = seen[base] = seen.get(base, -1) + 1
            found.append(c)
        return found

    def get(self, k):
        return next((c for c in self.settings() if key(c) == k), None)

    def expand(self):
        for _ in range(3):
            shut = [c for c in self.s.controls("settings") if c["kind"] == "summary" and c["state"] is False]
            if not shut:
                break
            self.s.d("click", shut[0]["i"])
            time.sleep(0.03)

    def prepare(self):
        if self.ready and self.id in NEEDS and (self.id in EVERY_TIME or self.s.d("run")["off"] is not False):
            NEEDS[self.id](self.s)
            time.sleep(0.05)

    def open(self):
        self.s.fresh()
        self.s.open(self.title)
        if self.id == "batch-rename":  # it may have renamed the originals, as asked: they are made again
            for name in [n for n in self.fx.cache if not (self.fx.folder / n).exists()]:
                del self.fx.cache[name]
        files = self.fx.for_tool(self.id)
        if files:
            self.s.pick(files)
            self.s.press(re.compile(r"^(Choose|Add|Open)\b", re.I), "main", "files", "preview", kinds=["button"])
            self.s.until(lambda: self.s.js("!!document.querySelector('.tw-tray, .pdf-locked, .ck-list')"), lambda: f"the files did not load; the page says {self.s.js('document.querySelector(`main`).innerText.slice(0, 600)')!r}", 15)
        time.sleep(0.6)
        self.expand()
        self.prepare()
        self.base_states = {key(c): c["state"] for c in self.settings()}

    def files(self):
        mine = set(self.fx.cache) | {"made", self.out.name}
        return [p for p in self.fx.folder.iterdir() if p.name not in mine] + list(self.out.iterdir())

    def clean(self):
        for p in self.files():
            remove(p)

    def run(self, seconds=90, back=True):
        """Presses the main button; returns what was saved, or the reason it would not.
        With back=False a result stays on screen in the settings' place."""
        self.clean()
        look = self.s.until(lambda: (r := self.s.d("run")) and (r["off"] is False or r["problem"] or r["bar"]) and r, "no action bar", 5)
        if look["off"]:
            time.sleep(0.4)
            look = self.s.d("run")
            if look["off"]:
                return {"refused": look["bar"] or look["problem"]}
        if "folder" in look["primary"]:
            self.s.pick([self.out])
        assert self.s.d("go") is True, "the main button did not press"
        time.sleep(0.03)
        # Permanent changes ask first: read the question and agree.
        agree = [c for c in self.s.controls("dialog") if c["kind"] == "button" and not re.match("Cancel|Close|Keep", c["name"])]
        if agree:
            self.s.d("click", agree[-1]["i"])
        end = time.monotonic() + seconds
        quiet = 0
        while time.monotonic() < end:
            time.sleep(0.04)
            look = self.s.d("run")
            if not look or look["busy"]:
                quiet = 0
                continue
            made = self.files()
            quiet = quiet + 1
            if (made and quiet >= 3) or (look["problem"] and quiet >= 3) or quiet > 40:
                break
        else:
            raise AssertionError("the run did not finish")
        # The result takes the settings' place until the person asks for them back.
        again = back and self.s.find("Change settings and run again")
        if again:
            self.s.d("click", again["i"])
            self.s.until(lambda: not self.s.find("Change settings and run again"), "the settings did not come back", 3)
            self.expand()
            self.prepare()
        if not made and self.id in SHOWN and (shown := SHOWN[self.id](self.s)):
            return {"in": "the page", "files": {"shown": shown}}
        if not made:
            toasts = self.s.d("toasts")
            for close in [c for c in self.s.controls("toast") if c["name"].startswith("Dismiss")][::-1]:
                self.s.d("click", close["i"])
            return {"problem": " / ".join(dict.fromkeys([*look["notes"], look["problem"], *(x["text"] for x in toasts)]))[:300] or look["bar"] or "nothing saved"}
        return {"in": "chosen" if made[0].parent == self.out else "beside", "files": {p.name: read(p) for p in sorted(made)}}

    def same(self, a, b):
        """Differences that the setting made: names are compared by order, not text."""
        if "files" not in a or "files" not in b:
            return [] if a == b else [f"{a.get('refused') or a.get('problem') or 'saved'} → {b.get('refused') or b.get('problem') or 'saved'}"]
        names = [] if sorted(a["files"]) == sorted(b["files"]) else [f"names {sorted(b['files'])[:3]}"]
        place = [] if a["in"] == b["in"] else [f"saved {b['in']}"]
        return place + names + differences(list(a["files"].values()), list(b["files"].values()))

    def reset(self):
        """Presses Reset; returns every setting that is not what the tool opened with.
        Which formats were used last and which sections are open are not settings."""
        button = self.s.find("Reset", "settings", exact=True)
        if not button and self.id == "animation":
            return []  # a frame to choose, and no settings
        if not button or button["off"]:
            # Renaming originals lets go of them, and the settings with them.
            if self.id == "batch-rename" and not self.settings():
                self.open()
                return []
            return ["Reset is off" if button else "there is no Reset"]
        self.s.d("click", button["i"])
        steady = 0
        for _ in range(25):
            time.sleep(0.04)
            self.expand()
            now = {key(c): c["state"] for c in self.settings()}
            steady = steady + 1 if not self.unlike(now) else 0
            if steady == 2:
                return []
            self.prepare()
        return self.unlike(now)

    def unlike(self, now):
        base = {k: v for k, v in self.base_states.items() if k[0] != "summary" and not k[1].startswith("Suggested ")}
        return [f"{k[1] or ''}/{k[2]}: {now[k]!r} not {v!r}" if k in now else f"{k[2]} missing" for k, v in base.items() if now.get(k) != v]

    def reset_result(self, first, steady):
        """Reset with a finished result on screen: the settings are back, and make the first file again."""
        self.run(back=False)
        wrong = self.reset()
        if not wrong and steady:
            self.prepare()
            wrong = [f"after Reset the file is not the first one: {d}" for d in self.same(first, self.run())]
            if wrong:
                # A system's video encoder can make a few slightly different files from the same settings.
                # Then both sides make several: a setting left behind gives no file in common.
                after = [self.run() for _ in range(4)]
                self.open()
                fresh = [first] + [self.run() for _ in range(4)]
                if any(not self.same(a, b) for a in after for b in fresh):
                    self.record["varies"], wrong = wrong[:3], []
        if wrong:
            self.record["problems"].append(f"Reset after a run: {'; '.join(wrong[:4])}")

    def options(self, c):
        """The changes a person can make with this control."""
        kind, state = c["kind"], c["state"]
        if SKIP.match(c["name"]):
            return []
        if c["off"]:
            self.idle.setdefault(key(c), (label(c), kind, c["why"]))
            return []
        self.tried.add(key(c))
        if LIMITS and kind != "number":
            return [("click", None)] if kind in ("switch", "radio") and str(state).lower() != "true" else []
        if kind in ("switch", "checkbox"):
            return [("click", None)]
        if kind in ("radio", "toggle", "tab"):
            return [] if str(state).lower() == "true" else [("click", None)]
        if kind in ("range", "number"):
            low, high = float(c["min"] or 0), float(c["max"] or max(float(state or 0) * 2, 10))
            step = float(c["step"]) if c["step"] and c["step"] != "any" else 1
            now = float(state or 0)
            middle = low + round((high - low) * 0.3 / step) * step
            if kind == "number" and not LIMITS and (typed := studio_expected.value_for(self.id, c["name"])):
                return [("set", typed)] if typed != str(state) else []
            if abs(middle - now) < step:
                middle = low + round((high - low) * 0.6 / step) * step
            if LIMITS:
                return [("set", f"{v:.12g}") for v in (low, high) if v != now and abs(v) < 1e6]
            values = [middle] if high - low > 1e4 else [low, middle, high] if kind == "range" else [middle]
            if high > 5000 and now:
                values = [max(low, round(now * 0.6)), round(now * 1.4)]
            return [("set", f"{v:.12g}") for v in dict.fromkeys(values) if v != now]
        if kind == "combobox":
            self.shut()
            self.expand()
            self.s.d("click", self.s.until(lambda: self.get(key(c)), f"{c['name']} is no longer there", 2)["i"])
            time.sleep(0.05)
            found = [o for o in self.s.controls() if o["kind"] == "option"]
            self.shut()
            for o in found:
                if o["off"]:
                    self.record["tested"].append({"control": label(c), "kind": kind, "to": o["name"], "flag": f"this choice is off: {o['why']}"})
            return [("choose", o["name"]) for o in found if not o["off"] and o["state"] != "true"]
        if kind == "select":
            return [("set", o["value"]) for o in self.s.d("options", c["i"]) if o["value"] != state and not o["off"]]
        if kind == "color":
            return [("set", "#3366cc")]
        if kind in ("text", "textarea", "password", "search"):
            value = studio_expected.value_for(self.id, c["name"], "Sample words")
            return [("set", value)] if value != state else []
        if kind == "button":
            return [("press", None)]
        return []

    def shut(self):
        """Closes an open list, so its choices are never taken for the next one's."""
        for _ in range(20):
            if not any(o["kind"] == "option" for o in self.s.controls()):
                return
            self.s.d("key", "Escape")
            time.sleep(0.03)
        raise AssertionError("Escape does not close the open list")

    def change(self, k, how, value):
        c = self.s.until(lambda: self.get(k), f"{k[2]} is no longer there", 1)
        assert not c["off"], f"{k[2]} is disabled: {c['why']}"
        # Scrolled into view first, as a person would: scrolling closes an open list.
        if self.s.d("moved", c["i"]):
            time.sleep(0.08)
            c = self.get(k)
        if how == "choose":
            assert self.s.d("click", c["i"]) is True
            option = self.s.until(lambda: next((o for o in self.s.controls() if o["kind"] == "option" and (o["name"] == value or value.startswith("Choose a folder") and o["name"].startswith(self.out.name))), None), f"no choice {value}", 2)
            done = self.s.d("click", option["i"])
        elif how == "set":
            done = self.s.d("set", c["i"], value)
        else:
            if re.search("folder", k[2], re.I):
                self.s.pick([self.out])
            done = self.s.d("click", c["i"])
        assert done is True, done
        time.sleep(0.05)
        if re.search("folder", k[2], re.I) and self.s.find(re.compile("^Choose (a )?folder"), "settings"):
            self.s.press(re.compile("^Choose (a )?folder"), "settings")
            time.sleep(0.15)
        for act in studio_expected.follow(self.id, f"{label(c)} = {value or how}"):
            self.expand()
            act(self.s)
            time.sleep(0.05)
        after = self.get(k)
        time.sleep(0.12)
        later = self.get(k)
        assert not after or not later or later["state"] == after["state"], f"the change was undone by itself: {after['state']!r} became {later['state']!r}"
        shown = after["state"] if after else "(gone)"
        # A format chosen from the list is shown as the pressed button above it.
        if how == "choose" and shown == c["state"] and (chip := next((x for x in self.settings() if x["kind"] == "toggle" and str(x["state"]) == "true" and value.startswith(x["name"])), None)):
            shown = chip["name"]
        return c["state"], shown

    def vary(self, controls, before, lead=None, depth=1):
        known = {key(c) for c in controls} | set(self.base_states)
        for c in controls:
            k = key(c)
            if lead and k == lead[0]:
                continue
            try:
                if lead:  # The last Reset took this setting away again.
                    self.change(*lead[:3])
                    self.expand()
                choices = self.options(c)
                if lead and (wrong := self.reset()):
                    self.record["problems"].append(f"Reset after {lead[3]}: {'; '.join(wrong[:4])}")
            except AssertionError as e:
                self.record["tested"].append({"control": label(c), "kind": c["kind"], "to": "", "flag": str(e)[:200]})
                self.open()
                continue
            for how, value in choices:
                entry = {"control": label(c), "kind": c["kind"], "to": value or how, **({"after": lead[3]} if lead else {})}
                self.record["tested"].append(entry)
                try:
                    if lead:
                        self.change(*lead[:3])
                        self.expand()
                    was, now = self.change(k, how, value)
                    if how != "press" and was == now:
                        entry["flag"] = f"the control still shows {now!r}"
                    self.expand()
                    result = self.run()
                    entry["effect"] = self.same(before, result)[:4]
                    if "files" not in result:
                        entry["flag"] = result.get("refused") and f"refused: {result['refused']}" or f"failed: {result['problem']}"
                    else:
                        self.record["problems"] += [f"{entry['control']} = {entry['to']}: {w}" for w in studio_expected.wrong(self.id, f"{entry['control']} = {entry['to']}", result["files"], before["files"])]
                        if not entry["effect"]:
                            entry["flag"] = "same file"
                    fresh = [x for x in self.settings() if key(x) not in known] if depth else []
                    wrong = self.reset()
                    if wrong:
                        entry["reset"] = wrong[:4]
                        self.record["problems"].append(f"Reset after {entry['control']} = {entry['to']}: {'; '.join(wrong[:4])}")
                        self.open()
                    if fresh and "files" in result:
                        self.vary(fresh, result, (k, how, value, f"{entry['control']} = {entry['to']}"), 0)
                except AssertionError as e:
                    entry["flag"] = str(e)[:200]
                    self.open()

    def save_elsewhere(self):
        """Saving to a chosen folder, which stays chosen until changed back."""
        c = self.s.find(re.compile("^(A folder you choose|Selected folder)$"), "settings", kinds=["radio"])
        if not c:
            return
        entry = {"control": f"{c['group']} / {c['name']}", "kind": "radio", "to": "click"}
        self.record["tested"].append(entry)
        try:
            self.s.pick([self.out])
            self.s.d("click", c["i"])
            time.sleep(0.15)
            choose = self.s.find(re.compile("^(Choose|Change).*folder", re.I), "settings")
            if choose and (self.s.d("run")["off"] or choose["name"].startswith("Choose")):
                self.s.pick([self.out])
                self.s.d("click", choose["i"])
                time.sleep(0.2)
            result = self.run()
            entry["effect"] = [f"saved {result.get('in', result)}"]
            if result.get("in") != "chosen":
                entry["flag"] = "not saved in the chosen folder"
            self.s.press(re.compile("^Beside (the original|originals|the first image|the image)$"), "settings", kinds=["radio"])
            time.sleep(0.05)
            back = self.run()
            if back.get("in") != "beside":
                entry["flag"] = f"did not go back to saving beside the original: {back.get('in', back)}"
        except AssertionError as e:
            entry["flag"] = str(e)[:200]

    def judge(self):
        """Every flag needs a reason written down beforehand; the rest are problems."""
        if LIMITS:
            self.record["problems"] = [f"{e['control']} = {e['to']}{' after ' + e['after'] if e.get('after') else ''}: {e['flag']}" for e in self.record["tested"] if e["kind"] == "number" and e.get("flag", "").startswith(("refused", "failed"))]
            return
        self.record["tested"] += [{"control": name, "kind": kind, "to": "", "flag": f"never on: {why}"} for k, (name, kind, why) in self.idle.items() if k not in self.tried]
        self.record["controls"] = found = sorted({f"{e['kind']} {e['control']}" for e in self.record["tested"]})
        known = INVENTORY.get(self.id)
        if known is not None:  # {control: [systems it is on]}, or [] for all of them
            here = {c for c, where in known.items() if not where or platform.system() in where}
            self.record["problems"] += [f"missing from the page: {c}" for c in sorted(here - set(found))]
            self.record["problems"] += [f"not in studio_settings.json, so nobody has looked at it: {c}" for c in found if c not in here]
        elif INVENTORY:
            self.record["problems"].append("the tool is not in studio_settings.json")
        used = set()
        for e in self.record["tested"]:
            if not e.get("flag"):
                continue
            found = studio_expected.reason(self.id, e, platform.system())
            if found is None:
                self.record["problems"].append(f"{e['control']} = {e['to']}{' after ' + e['after'] if e.get('after') else ''}: {e['flag']}")
            else:
                used.add(found)
                e["reason"] = studio_expected.EXPECTED[found][3]
        for i, (tools, what, flag, _, *where) in enumerate(studio_expected.EXPECTED):
            if self.id in tools.split("|") and i not in used and (not where or where[0] == platform.system()):
                self.record["problems"].append(f"expected but it no longer happens: {what}: {flag}")

    def test(self):
        began = time.monotonic()
        try:
            self.open()
            first = self.run()
            assert "files" in first, first
            again = self.run()
            noise = self.same(first, again)
            if noise:
                self.record["varies"] = noise[:3]
            self.vary([c for c in self.settings() if c["group"] not in ("Save to", "Save new files", "Save PDF")], again)
            self.save_elsewhere()
            if self.id != "animation":  # it has a frame to choose, and no settings
                self.open()
                self.reset_result(again, not noise)
        except AssertionError as e:
            self.record["problems"].append(str(e)[:300])
        self.clean()
        self.judge()
        self.record["problems"] += [f"page error: {e}" for e in self.s.errors()] + [f"{n} was changed" for n in self.fx.unchanged()]
        self.record["seconds"] = round(time.monotonic() - began)
        return self.record


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--app", required=True)
    parser.add_argument("--tools")
    parser.add_argument("--limits", action="store_true", help="only number fields, at both ends of what the page allows: none may be refused or fail")
    parser.add_argument("--part", default="1/1", help="2/4 runs every fourth tool, from the second")
    parser.add_argument("--port", type=int, default=4590)
    parser.add_argument("--work", required=True)
    parser.add_argument("--report", required=True)
    args = parser.parse_args()
    global LIMITS
    LIMITS = args.limits
    app = Path(args.app)
    fixtures = Fixtures(Path(args.work) / "files", beside(app, "filewirl-engine"))
    chosen = args.tools.split(",") if args.tools else [t["id"] for t in TOOLS]
    if unknown := set(chosen) - {t["id"] for t in TOOLS}:
        parser.error(f"no such tool: {', '.join(sorted(unknown))}")
    part, parts = map(int, args.part.split("/"))
    chosen = chosen[part - 1 :: parts]
    records = []
    commit = subprocess.run(["git", "-C", str(ROOT), "rev-parse", "HEAD"], capture_output=True, text=True).stdout.strip()
    with Person(app, args.port, Path(args.work) / "home") as studio:
        for tool in sorted((t for t in TOOLS if t["id"] in chosen), key=lambda t: chosen.index(t["id"])):
            records.append(Tool(studio, fixtures, tool).test())
            Path(args.report).write_text(json.dumps({"commit": commit, "system": platform.platform(), "asked": chosen, "tools": records}, indent=1, default=str))
            flagged = [e for e in records[-1]["tested"] if e.get("reason")]
            print(tool["id"], len(records[-1]["tested"]), "changes,", len(flagged), "with a known reason,", records[-1]["seconds"], "s", records[-1]["problems"] or "", flush=True)
    broken = [r["tool"] for r in records if r["problems"] or not r["tested"] and r["tool"] not in studio_expected.NO_SETTINGS]
    missing = [t for t in chosen if t not in {r["tool"] for r in records}] or ([] if records else ["every tool"])
    print(f"{len(records) - len(broken)} of {len(chosen)} tools without problems.", *broken, *(f"never tried: {t}" for t in missing))
    return 1 if broken or missing else 0


if __name__ == "__main__":
    sys.exit(main())
