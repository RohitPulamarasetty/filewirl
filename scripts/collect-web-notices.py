#!/usr/bin/env python3
"""Retain notices for Studio's embedded runtime code, generated helpers and font."""
import argparse
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    chunks = ["Filewirl Studio — frontend notices\n\nOriginal Filewirl software is Apache-2.0. The embedded frontend includes the following unmodified upstream runtime code and font. Where a library offers a choice of licenses, such as JSZip, Filewirl uses it under MIT. Vite and Rolldown notices cover generated loading/module helpers. Build tools are not distributed as desktop runtimes.\n"]
    # Everything the app ships at run time, including what its libraries pull in.
    modules = ROOT / "apps/studio/node_modules"
    shipped = list(json.loads((ROOT / "apps/studio/package.json").read_text())["dependencies"])
    for name in shipped:
        needs = json.loads((modules / name / "package.json").read_text()).get("dependencies", {})
        shipped.extend(n for n in sorted(needs) if n not in shipped)
    for name in ("svelte", *sorted(shipped), "vite", "rolldown"):
        directory = ROOT / "apps/studio/node_modules" / name
        package = json.loads((directory / "package.json").read_text())
        chunks.append(f"\n{'=' * 72}\n{name} {package['version']}\nDeclared license: {package['license']}\nSource: https://www.npmjs.com/package/{name}/v/{package['version']}\n")
        files = sorted(file for file in directory.iterdir() if file.is_file() and file.name.upper().startswith(("LICENSE", "LICENCE", "COPYRIGHT", "COPYING", "NOTICE", "THIRD-PARTY-LICENSE")))
        if not files and name != "isarray":
            raise RuntimeError(f"Missing license text: {name}")
        if not files:
            chunks.append("\nIts license text is the MIT license in its README:\n" + (directory / "README.md").read_text().rstrip() + "\n")
        for file in files:
            chunks.append(f"\n--- {file.name} ---\n{file.read_text().rstrip()}\n")
    font = (ROOT / "website/assets/fonts/MonaSans-OFL.txt").read_text()
    chunks.append("\n" + "=" * 72 + "\nMona Sans variable font, unmodified\nSource: https://github.com/github/mona-sans/tree/4bc6ba8b354c36b4fb66d32cd67b4c1f2beb0a06\n\n" + font)
    text = "\n".join(line.rstrip() for line in "\n".join(chunks).splitlines()) + "\n"
    output = ROOT / "assets/licenses/STUDIO-WEB-NOTICES.txt"
    if args.check:
        if not output.exists() or output.read_text() != text:
            raise SystemExit("Studio frontend notices are stale; regenerate and review them.")
    else:
        output.write_text(text)
    print("Studio frontend runtime/helper/font notices checked.")


if __name__ == "__main__":
    main()
