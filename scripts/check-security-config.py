#!/usr/bin/env python3
"""Static checks that keep the repository's security posture from drifting.

    check-security-config.py            check the repository
    check-security-config.py --history  also scan every commit for secrets

Workflow rules (no network, no third-party packages):
  * every action is pinned to a full commit SHA;
  * every workflow declares its token permissions at the top level;
  * pull_request_target and workflow_run are never used;
  * `run:` steps never expand ${{ }} values an outsider can influence
    (inputs, event data, branch names); they go through `env:` instead;
  * checkouts do not keep the token, except in the two workflows that push.
Secret rules: no private key blocks, cloud or Git host tokens, or minisign
secret keys in any tracked file (and, with --history, in any commit).
"""
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
WORKFLOWS = ROOT / ".github/workflows"
# These workflows commit and push, so they keep the checkout credentials.
KEEPS_CREDENTIALS = {"website-release-sync.yml", "website-stats.yml"}
# Values a run step may expand: set by the workflow itself, not by a person.
SAFE_EXPRESSION = re.compile(r"^\s*(matrix\.[\w.-]+|runner\.[\w.]+|env\.[\w]+|steps\.[\w-]+\.outputs\.[\w-]+|github\.token|github\.sha|github\.workspace)\s*$")
RUNNER_CHOICE = re.compile(r"^\s*runner\.os == '[\w]+' && '[\w/]+' \|\| '[\w/]+'\s*$")
USES = re.compile(r"^\s*(?:-\s+)?uses:\s*([^\s#]+)")
PINNED = re.compile(r"^[\w.-]+/[\w./-]+@[0-9a-f]{40}$")

SECRETS = [
    ("private key block", re.compile(r"-----BEGIN (?:[A-Z]+ )?PRIVATE KEY-----")),
    ("AWS access key", re.compile(r"\b(?:AKIA|ASIA)[0-9A-Z]{16}\b")),
    ("GitHub token", re.compile(r"\b(?:gh[pousr]_[A-Za-z0-9]{36,}|github_pat_[A-Za-z0-9_]{50,})\b")),
    ("Slack token", re.compile(r"\bxox[abprs]-[A-Za-z0-9-]{10,}")),
    ("Google API key", re.compile(r"\bAIza[0-9A-Za-z_-]{35}\b")),
    ("minisign secret key", re.compile(r"\bRWRTY0I[A-Za-z0-9+/=]{40,}")),
    ("minisign secret key comment", re.compile(r"untrusted comment: [^\n]*sec" r"ret key", re.I)),
    ("npm token", re.compile(r"\bnpm_[A-Za-z0-9]{36}\b")),
]


def workflow_problems(name, text):
    problems = []
    lines = text.split("\n")
    if not re.search(r"^permissions:", text, re.M):
        problems.append(f"{name}: no top-level permissions block")
    if re.search(r"^\s*(pull_request_target|workflow_run)\s*:", text, re.M):
        problems.append(f"{name}: uses a privileged trigger (pull_request_target or workflow_run)")
    in_run = False
    run_indent = 0
    for number, line in enumerate(lines, 1):
        match = USES.match(line)
        if match and not match.group(1).startswith("./") and not PINNED.match(match.group(1)):
            problems.append(f"{name}:{number}: action is not pinned to a commit SHA: {match.group(1)}")
        if match and "actions/checkout@" in match.group(1) and name not in KEEPS_CREDENTIALS:
            following = "\n".join(lines[number:number + 4])
            if "persist-credentials: false" not in following:
                problems.append(f"{name}:{number}: checkout keeps the token (add persist-credentials: false)")
        start = re.match(r"^(\s*)(?:-\s+)?run:\s*(.*)$", line)
        if start:
            in_run = True
            run_indent = len(start.group(1))
            body = start.group(2)
        elif in_run and line.strip() and len(line) - len(line.lstrip()) <= run_indent:
            in_run = False
            body = ""
        else:
            body = line if in_run else ""
        for expression in re.findall(r"\$\{\{(.*?)\}\}", body):
            if not (SAFE_EXPRESSION.match(expression) or RUNNER_CHOICE.match(expression)):
                problems.append(f"{name}:{number}: run step expands untrusted-capable value: {expression.strip()}")
    return problems


def secret_problems(label, text):
    return [f"{label}: {kind}" for kind, pattern in SECRETS if pattern.search(text)]


def tracked_files():
    out = subprocess.run(["git", "ls-files", "-z"], cwd=ROOT, check=True, capture_output=True).stdout
    return [ROOT / p for p in out.decode().split("\0") if p]


def main(argv):
    problems = []
    for path in sorted(WORKFLOWS.glob("*.yml")):
        problems += workflow_problems(path.name, path.read_text(encoding="utf-8"))
    for path in tracked_files():
        if not path.is_file() or path.stat().st_size > 5_000_000:
            continue
        try:
            text = path.read_text(encoding="utf-8")
        except (UnicodeDecodeError, OSError):
            continue
        problems += secret_problems(str(path.relative_to(ROOT)), text)
    if "--history" in argv:
        log = subprocess.run(["git", "log", "--all", "-p", "--no-color", "--format=commit %H"], cwd=ROOT, check=True, capture_output=True).stdout
        commit = ""
        for line in log.decode("utf-8", "replace").split("\n"):
            if line.startswith("commit "):
                commit = line[7:19]
            elif line.startswith("+") and not line.startswith("+++"):
                problems += secret_problems(f"history {commit}", line)
    for problem in sorted(set(problems)):
        print(problem, file=sys.stderr)
    if problems:
        sys.exit(1)
    print("Workflow and secret checks passed.")


if __name__ == "__main__":
    main(sys.argv[1:])
