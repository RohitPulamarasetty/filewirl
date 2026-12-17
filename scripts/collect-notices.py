#!/usr/bin/env python3
"""Collect required license texts for the exact Cargo resolution, without local paths."""
import argparse
from functools import lru_cache
import hashlib
import json
from pathlib import Path
import re
import subprocess
import sys
import urllib.request

ROOT = Path(__file__).resolve().parent.parent
CACHE = None


@lru_cache(maxsize=None)
def fetch(url):
    cached = CACHE / (hashlib.sha256(url.encode()).hexdigest() + ".json") if CACHE else None
    if cached and cached.exists():
        record = json.loads(cached.read_text())
        if record["url"] != url or hashlib.sha256(record["text"].encode()).hexdigest() != record["sha256"]:
            raise RuntimeError("Invalid notice cache record.")
        return record["text"]
    print(f"Reading license source: {url}", file=sys.stderr, flush=True)
    request = urllib.request.Request(url, headers={"User-Agent": "Filewirl-notice-builder"})
    with urllib.request.urlopen(request, timeout=30) as response:
        text = response.read().decode("utf-8")
    if cached:
        cached.parent.mkdir(parents=True, exist_ok=True)
        cached.write_text(json.dumps({"url": url, "sha256": hashlib.sha256(text.encode()).hexdigest(), "text": text}))
    return text


def license_texts(package):
    directory = Path(package["manifest_path"]).parent
    files = sorted(p for p in directory.iterdir() if p.is_file() and p.name.upper().startswith(("LICENSE", "LICENCE", "COPYING", "NOTICE", "COPYRIGHT", "PATENTS")))
    texts = [(file.name, file.read_text(errors="replace")) for file in files]
    # Some crates keep their texts in a LICENSES folder instead.
    if not texts and (directory / "LICENSES").is_dir():
        texts = [(file.name, file.read_text(errors="replace")) for file in sorted((directory / "LICENSES").iterdir()) if file.is_file()]
    # These archives omit their monorepo's MIT text. Pin to their recorded VCS revision.
    if not texts and package["name"] in {"objc2", "objc2-encode", "block2", "dispatch2"}:
        sha = json.loads((directory / ".cargo_vcs_info.json").read_text())["git"]["sha1"]
        texts = [("LICENSE.md", fetch(f"https://raw.githubusercontent.com/madsmtm/objc2/{sha}/LICENSE.md"))]
    if not texts and package["name"] == "r-efi":
        authors = (directory / "AUTHORS").read_text()
        mit = authors.split("AUTHORS-MIT:\n", 1)[1].split("AUTHORS-ASL:", 1)[0]
        copyright = authors.split("COPYRIGHT:", 1)[1].split("AUTHORS:", 1)[0]
        texts = [("AUTHORS — MIT option and copyright", copyright.strip() + "\n\n" + mit.strip())]
    # Some published monorepo archives omit their root license. Use their exact
    # recorded VCS revision, never a moving branch or an inferred license grant.
    monorepos = {
        "alloc-stdlib": ("dropbox/rust-alloc-no-stdlib", ["LICENSE"]),
        # Each was published from its own repository without the licence files.
        "dasp_frame": ("rustaudio/dasp", ["LICENSE-MIT", "LICENSE-APACHE"]),
        "dasp_sample": ("rustaudio/sample", ["LICENSE-MIT", "LICENSE-APACHE"]),
        "atomig-macro": ("LukasKalbertodt/atomig", ["LICENSE-MIT", "LICENSE-APACHE"]),
        "profiling": ("aclysma/profiling", ["LICENSE-MIT", "LICENSE-APACHE"]),
        "profiling-procmacros": ("aclysma/profiling", ["LICENSE-MIT", "LICENSE-APACHE"]),
        "dlopen2": ("OpenByteDev/dlopen2", ["LICENSE"]),
        "dlopen2_derive": ("OpenByteDev/dlopen2", ["LICENSE"]),
        "jni-sys-macros": ("jni-rs/jni-sys", ["LICENSE-MIT", "LICENSE-APACHE"]),
        "mac-notification-sys": ("h4llow3En/mac-notification-sys", ["LICENSE-MIT"]),
        "libappindicator-sys": ("tauri-apps/libappindicator-rs", ["LICENSE-MIT", "LICENSE-APACHE"]),
        "ndk": ("rust-mobile/ndk", ["LICENSE-MIT", "LICENSE-APACHE"]),
        "ndk-sys": ("rust-mobile/ndk", ["LICENSE-MIT", "LICENSE-APACHE"]),
        "ndk-context": ("rust-windowing/android-ndk-rs", ["LICENSE-MIT", "LICENSE-APACHE"]),
        "tauri-plugin": ("tauri-apps/tauri", ["LICENSE-MIT"]),
        "webview2-com": ("wravery/webview2-rs", ["LICENSE"]),
        "webview2-com-sys": ("wravery/webview2-rs", ["LICENSE"]),
        "webview2-com-macros": ("wravery/webview2-rs", ["LICENSE"]),
    }
    if not texts and package["name"].startswith("objc2-"):
        sha = json.loads((directory / ".cargo_vcs_info.json").read_text())["git"]["sha1"]
        texts = [("LICENSE.md", fetch(f"https://raw.githubusercontent.com/madsmtm/objc2/{sha}/LICENSE.md"))]
    if not texts and package["name"] in monorepos:
        repo, names = monorepos[package["name"]]
        sha = json.loads((directory / ".cargo_vcs_info.json").read_text())["git"]["sha1"]
        texts = [(name, fetch(f"https://raw.githubusercontent.com/{repo}/{sha}/{name}")) for name in names]
    if package["name"] == "cesu8" and package["version"] == "1.1.0":
        # The archive retains COPYRIGHT-RUST.txt and source copyright headers,
        # but references an omitted MIT text. Preserve both authors' notice.
        notice = "\n".join((directory / "src/lib.rs").read_text().splitlines()[:9])
        texts += [("Original source notice", notice), ("Rust MIT terms", fetch("https://raw.githubusercontent.com/rust-lang/rust/0.12.0/LICENSE-MIT"))]
    if not texts and package["name"] == "selectors":
        notice = "\n".join((directory / "lib.rs").read_text().splitlines()[:5])
        texts = [("Original source notice", notice), ("Mozilla Public License 2.0", fetch("https://www.mozilla.org/media/MPL/2.0/index.815ca599c9df.txt"))]
    if not texts and package["name"] in {"winapi-i686-pc-windows-gnu", "winapi-x86_64-pc-windows-gnu"} and package["version"] == "0.4.0":
        notice = "\n".join((directory / "src/lib.rs").read_text().splitlines()[:6])
        # Parent winapi 0.3.9 pins these import-library packages at 0.4.0.
        url = "https://raw.githubusercontent.com/retep998/winapi-rs/796a8e6c2971dc2ff1bcff166e6671284f9b5b6b/LICENSE-MIT"
        texts = [("Original source notice", notice), ("Parent winapi MIT license", fetch(url))]
    if package["name"] == "color_quant" and package["version"] == "1.1.0":
        # Preserve both the source's 2014 MIT notice and Anthony Dekker's
        # additional NeuQuant grant; the packaged LICENSE alone omits them.
        source = (directory / "src/lib.rs").read_text()
        notice = source.split("/*", 1)[1].split("*/", 1)[0].strip()
        texts += [("Original source notice and NeuQuant grant", notice)]
    if package["name"] == "libwebp-sys2" and package["version"] == "0.1.11":
        # Rust bindings and bundled C codec have separate grants. Preserve the
        # complete WebP BSD terms, patent grant and original source notices.
        vendor = directory / "c_src"
        texts += [("Bundled libwebp 1.5.0 — " + name, (vendor / name).read_text()) for name in ["COPYING", "PATENTS"]]
        notices = sorted({line.strip().removeprefix("//").strip() for folder in [vendor / "src", vendor / "sharpyuv"] for path in folder.rglob("*") if path.suffix in {".c", ".h"} for line in path.read_text(errors="replace").splitlines() if "Copyright" in line})
        texts += [("Bundled codec source copyright notices", "\n".join(notices))]
        # The build script explicitly credits this original scaffold version.
        url = "https://raw.githubusercontent.com/rust-lang/libz-sys/a502d7ad20b8ea06d18514fb908df9ce2e69fd88/LICENSE-MIT"
        texts += [("Original libz-sys build scaffold MIT notice", fetch(url))]
    if not texts:
        raise RuntimeError(f"Missing license text: {package['name']} {package['version']}")
    return texts


def main():
    global CACHE
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true")
    parser.add_argument("--manifest-path", type=Path, default=ROOT / "Cargo.toml")
    parser.add_argument("--output", type=Path, default=ROOT / "assets/licenses/RUST-NOTICES.txt")
    parser.add_argument("--cache-dir", type=Path, help="Optional local cache of source URLs, texts and hashes")
    args = parser.parse_args()
    CACHE = args.cache_dir
    metadata = json.loads(subprocess.check_output(["cargo", "metadata", "--format-version", "1", "--locked", "--manifest-path", str(args.manifest_path)], cwd=ROOT))
    packages = sorted((p for p in metadata["packages"] if p["source"]), key=lambda p: (p["name"], p["version"]))
    chunks = ["Filewirl — third-party Rust license inventory\n\nThis inventory covers the exact Cargo resolution, including platform-specific and build dependencies. A listed crate may not be present in every platform binary. Original Filewirl software remains Apache-2.0.\n\nLicense alternatives retain their upstream text. MIT is selected where offered; otherwise the stated Apache, BSD, bzip2, BSL, ISC, Zlib, LLVM-exception, Unicode or MPL-2.0 terms apply. Conjunctive and additional terms are retained. MPL source links accompany the affected records.\n"]
    for package in packages:
        license = package.get("license")
        approved={"0BSD OR MIT OR Apache-2.0", "MIT OR Apache-2.0", "Apache-2.0 OR MIT", "MIT", "Zlib OR Apache-2.0 OR MIT", "Unlicense OR MIT", "MIT/Apache-2.0", "Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT", "MIT OR Zlib OR Apache-2.0", "BSD-3-Clause OR Apache-2.0", "MIT OR Apache-2.0 OR LGPL-2.1-or-later", "(MIT OR Apache-2.0) AND Unicode-3.0", "(Apache-2.0 OR MIT) AND BSD-3-Clause", "(MIT OR Apache-2.0) AND ISC", "Zlib", "MIT OR Apache-2.0 OR Zlib"}
        approved.update({"BSD-2-Clause", "Apache-2.0", "Apache-2.0 / MIT", "Apache-2.0 AND MIT", "Apache-2.0 WITH LLVM-exception", "Apache-2.0/MIT", "BSD-2-Clause OR Apache-2.0 OR MIT", "BSD-3-Clause", "BSD-3-Clause AND MIT", "BSD-3-Clause OR MIT OR Apache-2.0", "BSD-3-Clause/MIT", "CC0-1.0 OR MIT-0 OR Apache-2.0", "CC0-1.0 OR Apache-2.0", "CC0-1.0", "(MIT OR Apache-2.0) AND NCSA", "ISC", "MPL-2.0", "Unicode-3.0", "Unlicense/MIT", "Apache-2.0 OR BSL-1.0", "bzip2-1.0.6", "CC0-1.0 OR MIT-0"})
        if license not in approved:
            raise RuntimeError(f"License needs review: {package['name']} {license}")
        source = package.get("repository") or "https://crates.io/crates/" + package["name"]
        if package["name"] == "libwebp-sys2":
            source = package["homepage"]
        chunks.append(f"\n{'=' * 72}\n{package['name']} {package['version']}\nDeclared license: {license}\nSource: {source}\n")
        if license == "MPL-2.0":
            chunks.append(f"Unmodified MPL-2.0 source is available at https://crates.io/api/v1/crates/{package['name']}/{package['version']}/download\nRecipients retain their rights to this source under MPL-2.0.\n")
        for name, text in license_texts(package):
            chunks.append(f"\n--- {name} ---\n{text.rstrip()}\n")
    gif_notice = ROOT / "assets/licenses/GIF-FORMAT-NOTICE.txt"
    if gif_notice.exists():
        chunks.append(f"\n{'=' * 72}\nGIF format acknowledgement\nSource: https://www.w3.org/Graphics/GIF/spec-gif89a.txt\n\n{gif_notice.read_text().rstrip()}\n")
    watermark_font = ROOT / "assets/fonts/filewirl-sans.ttf"
    if watermark_font.exists():
        font_licence = (ROOT / "assets/fonts/OFL.txt").read_text()
        chunks.append(f"\n{'=' * 72}\nFilewirl Sans watermark font\nDeclared license: OFL-1.1\nDerived from Mona Sans at https://github.com/github/mona-sans/tree/4bc6ba8b354c36b4fb66d32cd67b4c1f2beb0a06\nModification: renamed family and TTF format conversion; outlines and metrics retained.\nSHA-256: {hashlib.sha256(watermark_font.read_bytes()).hexdigest()}\n\n{font_licence.rstrip()}\n")
    version = subprocess.check_output(["rustc", "--version"], text=True).split()[1]
    if not re.fullmatch(r"\d+\.\d+\.\d+", version):
        raise RuntimeError("Use the pinned stable Rust toolchain for a release inventory.")
    for filename in ("LICENSE-MIT", "LICENSE-APACHE", "COPYRIGHT"):
        url = f"https://raw.githubusercontent.com/rust-lang/rust/{version}/{filename}"
        chunks.append(f"\n{'=' * 72}\nRust standard/runtime distribution {version} — {filename}\nSource: {url}\n\n{fetch(url).rstrip()}\n")
    output = args.output
    data = "\n".join(line.rstrip() for line in "\n".join(chunks).splitlines()) + "\n"
    if args.check:
        if not output.exists() or output.read_text() != data:
            raise SystemExit("Rust notices are stale; regenerate and review them.")
    else:
        output.parent.mkdir(parents=True, exist_ok=True)
        output.write_text(data)
    print(f"Collected {len(packages)} exact dependency records and Rust {version} notices.")


if __name__ == "__main__":
    main()
