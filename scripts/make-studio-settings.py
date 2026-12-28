"""Writes scripts/studio_settings.json, the list of every control each tool must have,
from the reports of test-studio-real.py on all three systems. Read the diff: a line
that goes away is a setting people lose.

    python scripts/make-studio-settings.py REPORT.json [REPORT.json ...]
"""
import json
import sys
from collections import defaultdict
from pathlib import Path

SYSTEMS = {"Windows": "Windows", "Linux": "Linux", "macOS": "Darwin", "Darwin": "Darwin"}
seen, tools_on = defaultdict(lambda: defaultdict(set)), defaultdict(set)
for path in sys.argv[1:]:
    report = json.loads(Path(path).read_text("utf-8"))
    system = next(v for k, v in SYSTEMS.items() if report["system"].startswith(k))
    for tool in report["tools"]:
        tools_on[tool["tool"]].add(system)
        for control in tool["controls"]:
            seen[tool["tool"]][control].add(system)
out = Path(__file__).with_name("studio_settings.json")
registry = json.loads((Path(__file__).resolve().parent.parent / "apps/studio/src/toolRegistry.json").read_text("utf-8"))
short = [f"{t['id']} on {', '.join({'Windows', 'Linux', 'Darwin'} - tools_on[t['id']])}" for t in registry if len(tools_on[t["id"]]) < 3]
if short:
    sys.exit("No report for: " + "; ".join(short))
data = {t["id"]: {c: [] if len(on) == 3 else sorted(on) for c, on in sorted(seen[t["id"]].items())} for t in registry}
out.write_text(json.dumps(data, indent=1, ensure_ascii=False) + "\n", "utf-8")
print(sum(map(len, data.values())), "controls in", len(data), "tools")
