#!/usr/bin/env python3
"""Writes the per-tool readiness matrix from recorded runs of the real window.

    python scripts/readiness-matrix.py --runs a.json b.json --flows flows.json --out docs/readiness.md

`--runs` are reports of test-studio-real.py and `--flows` of
test-studio-flows.py. A tool without a record is written as "Not tested": the
table can only say what a run has shown. Whatever a run listed for a person to
judge is repeated below the table, so nothing is hidden by a status.
"""
import argparse
import json
from collections import Counter
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
# Tools whose screens the settings runner cannot press through; a flow does it by hand.
FLOW_FOR = {"checksum": "Verify a file", "animation": "GIF frames", "palette": "Colour palette", "pdf-image-watermark": "Watermark from a picture", "pdf-sign": "Sign and add to PDF"}


def short(text, most=150):
    text = " ".join(str(text).split()).replace("|", "\\|")
    return text if len(text) <= most else text[: most - 1] + "…"


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--runs", nargs="+", type=Path, required=True)
    parser.add_argument("--flows", type=Path, required=True)
    parser.add_argument("--build", required=True, help="what was tested, such as '0.9.0, commit abc1234, macOS 27.2 on Apple silicon'")
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    tools = json.loads((ROOT / "apps/studio/src/toolRegistry.json").read_text("utf-8"))
    runs = {}
    for path in args.runs:
        report = json.loads(path.read_text("utf-8"))
        for row in report if isinstance(report, list) else report["tools"]:
            runs[row["tool"]] = row
    flows = json.loads(args.flows.read_text("utf-8"))
    rows, notes, totals = [], [], Counter()
    for tool in tools:
        run = runs.get(tool["id"], {"tested": [], "problems": []})
        flow = next((f for f in flows if tool["id"] in FLOW_FOR and f["flow"].startswith(FLOW_FOR[tool["id"]])), None)
        controls = {t["control"] for t in run["tested"]}
        changed = sum(bool(t.get("effect")) for t in run["tested"])
        refused = sum(str(t.get("flag", "")).startswith("refused") for t in run["tested"])
        judged = [t for t in run["tested"] if t.get("flag") and not str(t["flag"]).startswith("refused")]
        if flow:
            status = "Verified on macOS" if flow["passed"] else "Needs improvement"
        elif run["problems"]:
            status = "Needs improvement"
        elif run["tested"]:
            status = "Verified on macOS"
        else:
            status = "Not tested"
        totals[status] += 1
        inputs = ", ".join(tool["input_formats"][:8]) + (f" and {len(tool['input_formats']) - 8} more" if len(tool["input_formats"]) > 8 else "") or "any file"
        rows.append(f"| {tool['title']} | {inputs} | {len(controls) or '–'} | {len(run['tested']) or '–'} | {changed or '–'} | {refused or '–'} | {short(flow['note'], 90) if flow else '–'} | {status} |")
        if judged or run["problems"]:
            lines = Counter(f"{short(t['control'], 60)} = {short(t['to'], 30)}: {short(t['flag'], 110)}" for t in judged)
            notes += [f"### {tool['title']}", "", *(f"- Problem: {short(p)}" for p in run["problems"] if not flow), *(f"- {line}" for line in list(lines)[:12]), *([f"- and {len(lines) - 12} more of these"] if len(lines) > 12 else []), ""]
    passed = sum(f["passed"] for f in flows)
    text = f"""# Everyday readiness

Written by `scripts/readiness-matrix.py` from runs of the real Studio window.
Tested: {args.build}.

{', '.join(f'{n} {status.lower()}' for status, n in totals.items())}, of {len(tools)} tools. {passed} of {len(flows)} everyday flows passed.

## What "Verified on macOS" means

The app's own window opened the tool, loaded real files, and a driver pressed or
changed each control it could reach, ran the tool after each change, and read
the saved files with software that is not Filewirl's. It does **not** mean that
a person used a mouse, that native choosers or Finder were involved, or that the
window was used on Windows or Linux. Those systems are covered by the automated
package and engine tests in CI, described in [tool verification](tool-verification.md).

- **Controls**: different settings pressed or changed.
- **Changes**: times the tool ran with one of them changed, boundaries included.
- **Changed the file**: how many of those an independent reader saw in the output.
- **Refused**: values that were turned down with a reason before anything ran.

## Tools

| Tool | Opens | Controls | Changes | Changed the file | Refused | Its own flow | Status |
| --- | --- | --- | --- | --- | --- | --- | --- |
{chr(10).join(rows)}

## Everyday flows

| Flow | Result | What was seen |
| --- | --- | --- |
{chr(10).join(f"| {short(f['flow'])} | {'Passed' if f['passed'] else 'Failed'} | {short(f['note'], 200)} |" for f in flows)}

## Changes that left the file as it was

Expected for many: a choice that only opens another field, a limit the test file
is already under, or a value equal to the default. They are listed so that a
person can judge.

{chr(10).join(notes)}"""
    args.out.write_text(text.rstrip() + "\n", "utf-8")
    print(dict(totals), f"flows {passed}/{len(flows)}")


if __name__ == "__main__":
    main()
