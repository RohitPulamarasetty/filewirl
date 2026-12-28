#!/usr/bin/env python3
"""Tests the settings matrix itself: would it notice an ignored setting?

    check-matrix-catches.py --engine PATH [--part 1/3] [--only TEXT]

Each row of test-settings-matrix.py runs once as it is, and then once for every
setting it passes, with that setting taken away before the engine sees it. An
engine that ignored the setting would behave the same, so the row must fail.
A setting whose loss no row notices is listed, and the exit code is 1.
"""
import argparse
import json
import sys
from collections import defaultdict
from pathlib import Path

parser = argparse.ArgumentParser()
parser.add_argument("--engine", required=True)
parser.add_argument("--part", default="1/1")
parser.add_argument("--only", default="")
parser.add_argument("--json")
args = parser.parse_args()

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
source = (HERE / "test-settings-matrix.py").read_text("utf-8")
assert source.rstrip().endswith("\nmain()")
sys.argv = ["matrix", "--engine", args.engine]
matrix = {"__name__": "matrix", "__file__": str(HERE / "test-settings-matrix.py")}
exec(compile(source.rstrip().removesuffix("main()"), "test-settings-matrix.py", "exec"), matrix)

# How the job is set up rather than what it does.
# Settings that by design change nothing in the file, with the reason.
QUIET = {("convert", "--performance"): "only how many cores work at once; the row proves the files are identical"}
STRUCTURE = {"--output-dir", "--options", "--to", "--json"}
real = matrix["engine"]
used, taken, here = set(), None, ""


def engine(*a):
    a = [str(x) for x in a]
    named = a[1] if a[0] == "tool" else f"{a[0]}-{a[1]}" if a[0] in ("pdf", "image") else a[0]
    # The picture tools all run as `convert`, so that is never another tool.
    if named != "convert" and named not in here and any(named == r[0] for r in matrix["ROWS"]):
        return real(*a)  # another tool, making a file for this row
    out, i = [], 0
    while i < len(a):
        if a[i] == "--options":
            options = json.loads(a[i + 1])
            if isinstance(options, dict):
                used.update(options)
                options.pop(taken, None)
            out += [a[i], json.dumps(options)]
            i += 2
            continue
        if a[i].startswith("--") and a[i] not in STRUCTURE:
            used.add(a[i])
            if a[i] == taken:
                i += 1 if i + 1 >= len(a) or a[i + 1].startswith("--") else 2
                continue
        out.append(a[i])
        i += 1
    return real(*out)


matrix["engine"] = engine
part, parts = map(int, args.part.split("/"))
kept, noticed, tried, broken = defaultdict(set), defaultdict(set), 0, []
# All rows of a tool stay together: a setting counts as noticed when any of them notices.
# A row can be for several tools, "pdf-number / pdf-watermark"; those go together too.
groups = []
for name in sorted({r[0] for r in matrix["ROWS"]}):
    ids = set(name.split(" / "))
    joined = [g for g in groups if g[1] & ids]
    groups = [g for g in groups if g not in joined] + [({name}.union(*(g[0] for g in joined)), ids.union(*(g[1] for g in joined)))]
tools = {n: i for i, g in enumerate(groups[part - 1 :: parts]) for n in g[0]}
rows = [r for r in matrix["ROWS"] if r[0] in tools and args.only in f"{r[0]} {r[1]}"]
for tool, setting, _, _, media, system, function in rows:
    if (media and not matrix["HAS_MEDIA"]) or (system and not matrix["SYSTEM_MEDIA"]) or tool == matrix.get("ALL"):
        continue
    used.clear()
    taken, here = None, tool
    try:
        function()
    except matrix["Unverified"]:
        continue
    except Exception as e:  # noqa: BLE001
        broken.append(f"{tool}: {setting}: {str(e)[:120]}")
        continue
    for taken in sorted(used - noticed[tools[tool]]):
        tried += 1
        try:
            function()
            kept[tool].add((taken, setting))
        except Exception:  # noqa: BLE001 - any failure is the row noticing
            noticed[tools[tool]].add(taken)
    print(f"  {tool}: {setting}: {len(used)}", flush=True)
taken = None
missed = [(tool, key, setting) for tool, all_ in sorted(kept.items()) for key, setting in sorted(all_) if key not in noticed[tools[tool]] and (tool, key) not in QUIET]
print(f"{tried} settings taken away in {len(rows)} rows; {len(missed)} were not missed by the row that sets them")
for tool, key, setting in missed:
    print(f"  NOT NOTICED {tool}: {key} ({setting})")
for line in broken:
    print(f"  FAILS AS IT IS {line}")
if args.json:
    Path(args.json).write_text(json.dumps({"tried": tried, "missed": missed, "noticed": {k: sorted(noticed[i]) for k, i in tools.items()}, "broken": broken}))
matrix["shutil"].rmtree(matrix["work"], ignore_errors=True)
sys.exit(1 if missed or broken else 0)
