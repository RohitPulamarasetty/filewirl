#!/usr/bin/env python3
"""The public Mac app: every Wirl action through Finder's service, then real Finder drags. Throwaway Macs only."""
import argparse, json, re, shutil, subprocess, sys, tempfile, time
from pathlib import Path
p = argparse.ArgumentParser(); p.add_argument("--ui"); p.add_argument("--shots", type=Path); p.add_argument("--part", default="1/1"); p.add_argument("--drag", action="store_true"); o = p.parse_args()
o.shots.mkdir(parents=True, exist_ok=True); o.shots = o.shots.resolve()
text = (Path(__file__).parent / "test-wirl-actions.py").read_text("utf-8")
import av, numpy, openpyxl, wave, zipfile
from docx import Document
from fractions import Fraction
from PIL import Image
from pptx import Presentation
from pypdf import PdfReader, PdfWriter
exec(compile(text[text.index("made = Path("):text.index('SHOWN = "')], "fixtures", "exec"))
KEYS = [18, 19, 20, 21, 23, 22]
from PIL import ImageFilter  # an ordinary photo, not pure noise, which no size limit can meet
for picture in [*made.glob("*.png"), *made.glob("*.jpg"), *made.glob("*.webp")]:
    with Image.open(picture) as noisy: soft = noisy.convert("RGB").filter(ImageFilter.GaussianBlur(9))
    soft.save(picture)
def ui(*a, timeout=60):
    r = subprocess.run([o.ui, *map(str, a)], capture_output=True, text=True, timeout=timeout)
    return json.loads(r.stdout.strip().splitlines()[-1]) if r.stdout.strip() else {"error": r.stderr[-300:]}
def shot(n): subprocess.run(["screencapture", "-x", str(o.shots / f"{n}.png")])
def wait(what, f, s=20):
    end = time.time() + s
    while time.time() < end:
        if v := f(): return v
        time.sleep(0.15)
    raise RuntimeError(f"timed out waiting for {what}")
def restart():
    subprocess.run(["pkill", "-x", "Filewirl"]); subprocess.run(["pkill", "-f", "Filewirl Studio"]); time.sleep(1.5)
    subprocess.run(["open", "/Applications/Filewirl.app"], check=True); time.sleep(4)
    subprocess.run(["pkill", "-f", "Filewirl Studio.app"])
base = Path.home() / "wirl-audit"; shutil.rmtree(base, ignore_errors=True); base.mkdir()
def place(names):
    d = Path(tempfile.mkdtemp(dir=base, prefix="row-"))
    for n in names: shutil.copyfile(made / n, d / n)
    return d, [d / n for n in names]
def studio(): return any("Studio" in w["owner"] for w in ui("windows"))
rows = []
def row(kind, action, f):
    try: r = {"files": kind, "action": action, "status": "PASS", "result": str(f())[:500]}
    except Exception as e: r = {"files": kind, "action": action, "status": "FAIL", "result": f"{type(e).__name__}: {e}"[:600]}; shot(re.sub(r"\W+", "-", f"failed {kind} {action}"))
    rows.append(r); print(r["status"], kind, "/", action, "->", r["result"], flush=True); return r["status"] == "PASS"
def settle(d, before, s=60):
    """New files, once they stop changing."""
    end, last = time.time() + s, None
    while time.time() < end:
        now = sorted((str(x), x.stat().st_size) for x in d.rglob("*") if x.is_file() and x not in before and not x.name.startswith("."))
        if now and now == last: return [x for x in sorted(d.iterdir()) if x not in before and not x.name.startswith(".")]
        last = now; time.sleep(0.7)
    raise RuntimeError(f"nothing was saved; the app says {ui('text', 'Filewirl')[:14]}")
print(ui("trusted")); restart(); shot("0-started"); print("windows", ui("windows"))
d, f = place(SELECTIONS["png"]); ui("service", *f); time.sleep(3); print("exposed:", ui("dump")); ui("key", 53); time.sleep(1)
from PIL import Image
def dialog(kind, title, count, answer):
    def go():
        d, files = place(SELECTIONS[kind])
        for n, f in enumerate(files):
            if title != "File details": Image.effect_noise((2400, 1600), 60).filter(ImageFilter.GaussianBlur(8)).convert("RGB").save(f)
        assert ui("service", *files) is True; w = wait("the wheel", lambda: (lambda v: v if v and v.get("actions") else None)(ui("wheel")), 20)
        names = [t.split(". ")[0] for t in w["actions"]]; before = {f: f.read_bytes() for f in files}; time.sleep(.3); ui("key", KEYS[names.index(title)]); time.sleep(3); shot(re.sub(r"\W+", "-", f"dialog {kind} {title}"))
        ui("key", answer); time.sleep(1.5); shot(re.sub(r"\W+", "-", f"after {kind} {title} {answer}"))
        if title == "File details" or answer == 53:
            time.sleep(3); assert sorted(f for f in d.iterdir() if not f.name.startswith(".")) == sorted(files), "it saved something"; return "closed, nothing saved"
        wait(f"{count} new files", lambda: len([x for x in d.iterdir() if x not in before and not x.name.startswith(".")]) >= count or "could not be processed" in str(ui("text", "Filewirl")), 60); new = settle(d, before); assert len(new) == count, new; assert all(f.read_bytes() == b for f, b in before.items()), "an original changed"
        return "; ".join(f"{x.name}: {readable(x, files)}, {x.stat().st_size} bytes" for x in new)
    row(kind, f"{title} then key {answer}", go); restart()
dialog("png", "Resize…", 1, 36); dialog("png", "Compress…", 1, 36); dialog("png", "Resize…", 0, 53); dialog("images", "Resize…", 3, 36); dialog("images", "Compress…", 3, 36); dialog("pdfs", "File details", 0, 36)
subprocess.run(["pkill", "-f", "Filewirl Studio"]); (o.shots / "rows.json").write_text(json.dumps(rows, indent=1, ensure_ascii=False))
bad = [r for r in rows if r["status"] != "PASS"]; print(f"\n{len(rows)} rows, {len(bad)} failed"); sys.exit(bool(bad) or not rows)
