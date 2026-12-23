#!/usr/bin/env python3
"""Check the product redesign tracker against the actual Studio tool registry."""

import argparse
import json
from collections import Counter
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
REGISTRY = ROOT / "apps/studio/src/toolRegistry.json"
TRACKER = ROOT / "docs/upgrade/product-tool-tracker.json"
REQUIRED = (
    "ui_redesign_completed", "file_management_verified", "settings_redesigned",
    "dynamic_settings_verified", "action_bar_integrated", "preview_verified",
    "responsive_layouts_verified", "functional_audit_completed",
    "output_accuracy_verified", "edge_cases_tested", "regression_tests_added",
)


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--strict", action="store_true", help="Fail on any incomplete tool")
    args = parser.parse_args()
    registry = json.loads(REGISTRY.read_text())
    tracked = json.loads(TRACKER.read_text())
    ids = [tool["id"] for tool in registry]
    rows = tracked["tools"]
    errors = []
    if len(ids) != len(set(ids)):
        errors.append("duplicate registry IDs")
    if set(ids) != set(rows):
        errors.append(f"registry drift: missing={sorted(set(ids)-set(rows))}, extra={sorted(set(rows)-set(ids))}")
    for tool in registry:
        row = rows.get(tool["id"])
        if not row:
            continue
        if row["name"] != tool["title"] or row["category"] != tool["category"]:
            errors.append(f"{tool['id']}: name/category mismatch")
        if not row.get("workspace_architecture"):
            errors.append(f"{tool['id']}: no workspace architecture")
        for field in REQUIRED:
            if field not in row or not isinstance(row[field], bool):
                errors.append(f"{tool['id']}: missing or invalid {field}")
    incomplete = [tid for tid, row in rows.items() if not all(row.get(field) for field in REQUIRED)]
    counts = Counter(row["category"] for row in rows.values())
    print(f"Registry: {len(ids)} tools; tracker: {len(rows)} tools")
    print("Categories: " + ", ".join(f"{key} {value}" for key, value in sorted(counts.items())))
    print(f"Not fully verified: {len(incomplete)}")
    for tid in incomplete:
        row = rows[tid]
        pending = [field for field in REQUIRED if not row.get(field)]
        print(f"  {tid}: {', '.join(pending)}")
    for error in errors:
        print(f"ERROR: {error}")
    return 1 if errors or (args.strict and incomplete) else 0


if __name__ == "__main__":
    raise SystemExit(main())
