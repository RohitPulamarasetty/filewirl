#!/usr/bin/env python3
"""Copy a verified PDF pack into a fresh bundle directory; emit its notices."""
import hashlib
import json
from pathlib import Path
import shutil
import sys

root = Path(__file__).resolve().parent.parent
source, destination = (Path(p).resolve() for p in sys.argv[1:])
if destination == root or root in destination.parents or destination.exists():
    raise SystemExit("Choose a fresh PDF pack destination outside the checkout.")
manifest_bytes = (source / "pack.json").read_bytes()
if len(manifest_bytes) > 65536:
    raise SystemExit("PDF pack manifest exceeds its limit.")
manifest = json.loads(manifest_bytes)
expected = json.loads((root / "assets/engines/qpdf-sources.json").read_text())
if manifest.get("sources") != expected or manifest.get("schema") != 1:
    raise SystemExit("PDF pack source inventory does not match.")
files = manifest.get("files", {})
required = {"bin/qpdf", "lib/libqpdf.30.dylib", "notices/qpdf-LICENSE.txt", "notices/qpdf-NOTICE.md", "notices/openssl-LICENSE.txt", "notices/openssl-AUTHORS.md", "notices/jpeg-LICENSE.md", "notices/jpeg-README.ijg"}
if not required.issubset(files) or len(files) > 16:
    raise SystemExit("PDF pack files or notices are missing.")
for name, digest in files.items():
    path = Path(name)
    if path.is_absolute() or ".." in path.parts or not (name in required or name.startswith("notices/") and len(path.parts) == 2):
        raise SystemExit("Invalid PDF pack path.")
    item = source / path
    if item.is_symlink() or not item.is_file() or item.stat().st_size > 16 * 1024 * 1024:
        raise SystemExit("Invalid PDF pack file.")
    if hashlib.sha256(item.read_bytes()).hexdigest() != digest:
        raise SystemExit("PDF pack checksum mismatch.")
# Copy only the inventoried files, preserving the exact signed bytes.
for name in files:
    output = destination / name
    output.parent.mkdir(parents=True, exist_ok=True)
    shutil.copy2(source / name, output)
(destination / "pack.json").write_bytes(manifest_bytes)
print("Optional PDF engine: qpdf 12.4.2 / OpenSSL 3.5.10 / libjpeg-turbo 3.2.0\n")
for name in sorted(files):
    if name.startswith("notices/"):
        print("\n" + name + "\n" + "=" * len(name) + "\n")
        print((destination / name).read_text())
