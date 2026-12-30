#!/usr/bin/env python3
"""Write docs/compatibility-matrix.md from the results of Tool verification.

    gh run download RUN --dir RESULTS
    make-compatibility-matrix.py RESULTS --commit SHA

RESULTS holds one folder for each system. A tool without a result is shown as
"not run", never as passed.
"""
import argparse, json, pathlib, re

ROOT = pathlib.Path(__file__).resolve().parents[1]
SYSTEMS = {"macOS": "macOS 15, arm64", "Windows": "Windows Server, x64", "Linux": "Ubuntu 24.04, x64"}
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("results", type=pathlib.Path)
parser.add_argument("--commit", required=True)
args = parser.parse_args()

tools = json.loads((ROOT / "apps/studio/src/toolRegistry.json").read_text(encoding="utf-8"))
seen, settings = {}, {}
for system in SYSTEMS:
    folder = args.results / f"tool-verification-{system}"
    seen[system] = {}
    sweep = folder / "tool-sweep.md"
    for line in sweep.read_text(encoding="utf-8").splitlines() if sweep.exists() else []:
        row = re.match(r"\| `([^`]+)` \| (.*?) \| (.*?) \| (.*?) \|$", line)
        if row:
            seen[system][row[1]] = row.groups()[1:]
    # The later files hold the rows that need FFmpeg or libjxl installed.
    found = {}
    for name in ["matrix", "ffmpeg", "jxl"]:
        rows = folder / f"settings-{name}.json"
        for row in json.loads(rows.read_text(encoding="utf-8")) if rows.exists() else []:
            key = (row["tool"], row["setting"])
            if row["status"] != "unverified" or key not in found:
                found[key] = row
    settings[system] = list(found.values())


def cell(system, tool):
    found = seen[system].get(tool)
    if not found:
        return "not run"
    valid, damaged, _ = found
    return "yes" if valid.startswith(("PASS", "pass", "ok", "yes")) else valid


out = [f"""# Tools on each system

Made by `scripts/make-compatibility-matrix.py` from the Tool verification run of commit `{args.commit[:8]}`. Do not edit by hand.

"Yes" means the release build of the command-line engine ran the tool on that system and another program opened the result and found what it should. It does not mean that anyone clicked through the tool in Studio or Wirl there. Platform notes are in [platforms](platforms.md), and formats in [formats and limits](capability-matrix.md).

| Tool | {" | ".join(SYSTEMS.values())} |
| --- | {" | ".join("---" for _ in SYSTEMS)} |"""]
for tool in tools:
    out.append(f"| {tool['title']} (`{tool['id']}`) | " + " | ".join(cell(s, tool["id"]) for s in SYSTEMS) + " |")
out.append("")
for system in SYSTEMS:
    done = sum(cell(system, t["id"]) == "yes" for t in tools)
    rows = settings[system]
    passed = sum(r["status"] in ("verified", "verified (new)", "no-effect-fixed") for r in rows)
    skipped = [r for r in rows if r["status"] == "unverified"]
    out.append(f"- {SYSTEMS[system]}: {done} of {len(tools)} tools; {passed} of {len(rows)} settings checks passed, {len(rows) - passed - len(skipped)} failed, {len(skipped)} not run.")
    out += [f"  - Not run: {r['tool']}, {r['setting']} ({r['observed'].splitlines()[0].split(': ')[0]})" for r in skipped]
(ROOT / "docs/compatibility-matrix.md").write_text("\n".join(out) + "\n", encoding="utf-8")
print("\n".join(l for l in out if l.startswith(("- ", "  - "))))
