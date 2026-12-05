#!/usr/bin/env python3
"""Keep Studio discovery metadata identical to the compiled core registry."""
import argparse,json,subprocess
from pathlib import Path
parser=argparse.ArgumentParser(description=__doc__)
parser.add_argument('engine',type=Path)
parser.add_argument('--check',action='store_true')
args=parser.parse_args()
root=Path(__file__).resolve().parent.parent
payload=json.loads(subprocess.check_output([str(args.engine.resolve()),'capabilities'],timeout=30))
result=json.dumps(payload['tools'],indent=2,ensure_ascii=False)+'\n'
path=root/'apps/studio/src/toolRegistry.json'
if args.check:
    if not path.exists() or path.read_text()!=result:raise SystemExit('Studio tool registry is stale. Regenerate from the current engine and review the changes.')
else:path.write_text(result)
print(f"Studio discovery matches {len(payload['tools'])} implemented core tools.")
