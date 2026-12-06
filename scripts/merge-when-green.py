#!/usr/bin/env python3
"""Merge a pull request only when every check has finished successfully.

A timeout, a pending check, a failure, a cancellation or a head commit that
changed while waiting all end with a non-zero exit and no merge. The merge
itself is pinned to the commit that was verified.

Usage: scripts/merge-when-green.py PR_NUMBER [--timeout MINUTES] [--check-only]
"""
import argparse
import json
import subprocess
import sys
import time

GOOD = {"SUCCESS", "SKIPPED", "NEUTRAL"}


def gh(*args):
    done = subprocess.run(["gh", *args], capture_output=True, text=True)
    if done.returncode:
        sys.exit(f"gh {' '.join(args)} failed: {done.stderr.strip()}")
    return done.stdout


def state(pr):
    data = json.loads(gh("pr", "view", pr, "--json", "headRefOid,state,isDraft,statusCheckRollup"))
    problems, pending = [], []
    checks = data["statusCheckRollup"] or []
    for item in checks:
        if item.get("__typename") == "StatusContext":
            name, status, result = item["context"], "COMPLETED", item["state"]
            if result in ("PENDING", "EXPECTED"):
                status = "IN_PROGRESS"
        else:
            name, status, result = item["name"], item["status"], item.get("conclusion") or ""
        if status != "COMPLETED":
            pending.append(name)
        elif result not in GOOD:
            problems.append(f"{name}: {result or 'no conclusion'}")
    return data, checks, problems, pending


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("pr")
    parser.add_argument("--timeout", type=int, default=60)
    parser.add_argument("--check-only", action="store_true")
    args = parser.parse_args()
    deadline = time.time() + args.timeout * 60
    first_head = None
    while True:
        data, checks, problems, pending = state(args.pr)
        head = data["headRefOid"]
        first_head = first_head or head
        if data["state"] != "OPEN" or data["isDraft"]:
            sys.exit(f"PR is {data['state']}{' (draft)' if data['isDraft'] else ''}; not merging.")
        if head != first_head:
            sys.exit(f"Head moved from {first_head[:7]} to {head[:7]} while waiting; run again.")
        if problems:
            sys.exit("Not merging. Failed checks:\n  " + "\n  ".join(problems))
        if not checks:
            sys.exit("Not merging: no checks are reported for this commit.")
        if not pending:
            break
        if args.check_only:
            sys.exit(f"Not ready: {len(pending)} check(s) still running: {', '.join(pending)}")
        if time.time() > deadline:
            sys.exit(f"Not merging: timed out with checks still running: {', '.join(pending)}")
        print(f"Waiting on {len(pending)} check(s): {', '.join(pending)}", flush=True)
        time.sleep(60)
    print(f"All {len(checks)} checks succeeded on {head[:7]}.")
    if args.check_only:
        return
    gh("pr", "merge", args.pr, "--merge", "--delete-branch", "--match-head-commit", head)
    print("Merged.")


main()
