#!/usr/bin/env python3
"""Build a pinned, locally signed PDF engine outside the source checkout."""
# Copyright © 2026 Rohit Kumar Pulamarasetty. SPDX-License-Identifier: Apache-2.0
import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
import re
import shlex
import shutil
import subprocess
import sys
import tarfile
import tempfile
import urllib.request

ROOT = Path(__file__).resolve().parent.parent
SOURCES = json.loads((ROOT / "assets/engines/qpdf-sources.json").read_text())


def digest(path):
    h = hashlib.sha256()
    with path.open("rb") as stream:
        for chunk in iter(lambda: stream.read(1024 * 1024), b""):
            h.update(chunk)
    return h.hexdigest()


def outside(path):
    path = path.resolve()
    if path == ROOT or ROOT in path.parents:
        raise ValueError("Build outputs and caches must be outside the checkout.")
    return path


def source(spec, cache, destination, offline):
    archive = cache / spec["archive"]
    if not archive.exists():
        if offline:
            raise ValueError("Missing cached source: " + spec["archive"])
        with tempfile.NamedTemporaryFile(dir=cache) as staged:
            with urllib.request.urlopen(spec["url"], timeout=60) as response:
                total = 0
                while chunk := response.read(1024 * 1024):
                    total += len(chunk)
                    if total > 80 * 1024 * 1024:
                        raise ValueError("Source archive exceeded its size limit.")
                    staged.write(chunk)
            staged.flush()
            if digest(Path(staged.name)) != spec["sha256"]:
                raise ValueError("Source checksum mismatch: " + spec["archive"])
            os.link(staged.name, archive)
    if digest(archive) != spec["sha256"]:
        raise ValueError("Cached checksum mismatch; file left unchanged: " + spec["archive"])
    with tarfile.open(archive) as package:
        entries = package.getmembers()
        if len(entries) > 30000 or sum(e.size for e in entries) > 800 * 1024 * 1024:
            raise ValueError("Source archive exceeded its extraction limits.")
        package.extractall(destination, filter="data")
    folder = spec["archive"].removesuffix(".tar.gz")
    return destination / folder


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    parser.add_argument("--cache", type=Path)
    parser.add_argument("--offline", action="store_true")
    parser.add_argument("--jobs", type=int, default=4)
    args = parser.parse_args()
    if sys.version_info < (3, 12) or sys.platform != "darwin":
        parser.error("Use Python 3.12 or later on macOS.")
    arch = platform.machine()
    if arch not in ("arm64", "x86_64") or not 1 <= args.jobs <= 16:
        parser.error("Use an arm64/x86_64 Mac and 1–16 build jobs.")
    for program in ("cmake", "ctest", "make", "perl", "pkg-config", "xcrun", "codesign"):
        if not shutil.which(program):
            parser.error("Required build tool is missing: " + program)
    output = outside(args.output)
    output.mkdir(parents=True, exist_ok=True)
    if any(output.iterdir()):
        parser.error("Choose a fresh, empty output directory.")
    cache = outside(args.cache) if args.cache else output / "cache"
    cache.mkdir(parents=True, exist_ok=True)
    logs = output / "logs"
    logs.mkdir()
    sources = {name: source(spec, cache, output / "source", args.offline)
               for name, spec in SOURCES.items()}
    env = os.environ.copy()
    sdk = Path(subprocess.check_output(
        ["xcrun", "--sdk", "macosx", "--show-sdk-path"], text=True).strip()).resolve()
    if not (sdk / "usr/include/zlib.h").is_file() or not (sdk / "usr/lib/libz.tbd").is_file():
        raise RuntimeError("The macOS SDK zlib headers and library are required.")
    env["SDKROOT"] = str(sdk)
    # The crypto provider must not load user configuration or external modules.
    env["OPENSSL_CONF"] = "/dev/null"
    jobs = str(args.jobs)

    def diagnostic(text):
        # CI needs actionable failures without publishing full build logs or
        # the developer's local paths. Keep the original logs in the build dir.
        print(text.replace(str(output), "<build>").replace(str(Path.home()), "<home>"),
              file=sys.stderr, flush=True)

    def run(name, command, cwd=None, custom_env=None):
        print(name + ": starting", flush=True)
        logfile = logs / (name + ".log")
        with logfile.open("wb") as log:
            result = subprocess.run(list(map(str, command)), cwd=cwd, env=custom_env or env,
                                    stdout=log, stderr=subprocess.STDOUT, timeout=1800)
        if result.returncode:
            with logfile.open("rb") as log:
                log.seek(max(0, logfile.stat().st_size - 8192))
                diagnostic(log.read(8192).decode(errors="replace"))
            if name == "qpdf-tests":
                for log in sorted((output / "qpdf-build").glob("*/qtest.log")):
                    with log.open("rb") as stream:
                        excerpt = stream.read(262144)
                    failure = excerpt.find(b" FAILED\n")
                    if failure >= 0:
                        diagnostic(log.parent.name + " test detail:\n" +
                                   excerpt[max(0, failure - 256):failure + 8192].decode(errors="replace"))
            raise RuntimeError(name + " failed; inspect its build log.")
        print(name + ": passed", flush=True)

    ssl_build = output / "openssl-build"
    ssl_build.mkdir()
    ssl_prefix = output / "openssl-stage/usr/local"
    # Relative source arguments and a logical install prefix keep local paths
    # out of OpenSSL's compiled build information.
    configure = os.path.relpath(sources["openssl"] / "Configure", ssl_build)
    ssl_target = "darwin64-arm64-cc" if arch == "arm64" else "darwin64-x86_64-cc"
    run("openssl-configure", ["perl", configure, ssl_target, "no-shared", "no-module",
        "no-engine", "-mmacosx-version-min=13.0", "--prefix=/usr/local",
        "--openssldir=/etc/ssl"], ssl_build)
    run("openssl-build", ["make", "-j" + jobs], ssl_build)
    run("openssl-tests", ["make", "test", "HARNESS_JOBS=" + jobs], ssl_build)
    ssl_tests = (logs / "openssl-tests.log").read_text()
    if "All tests successful." not in ssl_tests or not re.search(r"Tests=[1-9]\d*", ssl_tests):
        raise RuntimeError("OpenSSL did not report a nonzero passing test run.")
    run("openssl-install", ["make", "install_sw", "DESTDIR=" + str(output / "openssl-stage")], ssl_build)
    for pc in (ssl_prefix / "lib/pkgconfig").glob("*.pc"):
        pc.write_text(pc.read_text().replace("prefix=/usr/local", "prefix=" + str(ssl_prefix)))

    jpeg_build = output / "jpeg-build"
    jpeg_prefix = output / "jpeg-install"
    mapped = shlex.quote("-ffile-prefix-map=" + str(output) + "=/filewirl-build")
    flags = ["-DCMAKE_BUILD_TYPE=Release", "-DCMAKE_OSX_DEPLOYMENT_TARGET=13.0",
             "-DCMAKE_OSX_ARCHITECTURES=" + arch, "-DCMAKE_OSX_SYSROOT=" + str(sdk),
             "-DCMAKE_C_FLAGS=" + mapped, "-DCMAKE_CXX_FLAGS=" + mapped]
    run("jpeg-configure", ["cmake", "-S", sources["jpeg"], "-B", jpeg_build, *flags,
        "-DENABLE_SHARED=OFF", "-DENABLE_STATIC=ON", "-DWITH_TURBOJPEG=OFF",
        "-DWITH_TESTS=ON", "-DCMAKE_INSTALL_PREFIX=" + str(jpeg_prefix)])
    run("jpeg-build", ["cmake", "--build", jpeg_build, "--parallel", jobs])
    run("jpeg-tests", ["ctest", "--test-dir", jpeg_build, "--output-on-failure", "--parallel", jobs])
    if not re.search(r"100% tests passed(?:, 0 tests failed)? out of [1-9]\d*", (logs / "jpeg-tests.log").read_text()):
        raise RuntimeError("JPEG did not report a nonzero passing test run.")
    run("jpeg-install", ["cmake", "--install", jpeg_build])

    qpdf_build = output / "qpdf-build"
    qpdf_prefix = output / "qpdf-install"
    env["PKG_CONFIG_PATH"] = os.pathsep.join(str(p / "lib/pkgconfig") for p in (ssl_prefix, jpeg_prefix))
    # Do not fall back to Homebrew's unrelated headers/libraries. In particular,
    # a global zlib include directory can contain an incompatible JPEG ABI.
    env["PKG_CONFIG_LIBDIR"] = env["PKG_CONFIG_PATH"]
    env.pop("PKG_CONFIG_SYSROOT_DIR", None)
    pinned_includes = " ".join(shlex.quote("-I" + str(p / "include"))
                               for p in (jpeg_prefix, ssl_prefix)) + " " + mapped

    run("qpdf-configure", ["cmake", "-S", sources["qpdf"], "-B", qpdf_build, *flags,
        "-DCMAKE_C_FLAGS=" + pinned_includes, "-DCMAKE_CXX_FLAGS=" + pinned_includes,
        "-DZLIB_H_PATH=" + str(sdk / "usr/include"),
        "-DZLIB_LIB_PATH=" + str(sdk / "usr/lib/libz.tbd"),
        "-DBUILD_STATIC_LIBS=OFF", "-DBUILD_DOC=OFF", "-DINSTALL_EXAMPLES=OFF",
        "-DUSE_IMPLICIT_CRYPTO=OFF", "-DREQUIRE_CRYPTO_OPENSSL=ON",
        "-DREQUIRE_CRYPTO_NATIVE=OFF", "-DSTATIC_OPENSSL=ON", "-DSTATIC_JPEG=ON",
        "-DCMAKE_INSTALL_RPATH=@loader_path/../lib", "-DCMAKE_INSTALL_PREFIX=" + str(qpdf_prefix)])
    configured = (logs / "qpdf-configure.log").read_text()
    for expected in ("Found openssl, version 3.5.10", "Found libjpeg, version 3.2.0"):
        if expected not in configured:
            raise RuntimeError("qpdf selected an unexpected dependency version.")
    run("qpdf-build", ["cmake", "--build", qpdf_build, "--parallel", jobs])
    run("qpdf-tests", ["ctest", "--test-dir", qpdf_build, "--output-on-failure", "--parallel", jobs])
    if not re.search(r"100% tests passed(?:, 0 tests failed)? out of [1-9]\d*", (logs / "qpdf-tests.log").read_text()):
        raise RuntimeError("qpdf did not report a nonzero passing test run.")
    for component in ("lib", "cli"):
        run("qpdf-install-" + component, ["cmake", "--install", qpdf_build, "--component", component])

    pack = output / "qpdf-12.4.2"
    for folder in ("bin", "lib", "notices"):
        (pack / folder).mkdir(parents=True)
    shutil.copyfile(qpdf_prefix / "bin/qpdf", pack / "bin/qpdf")
    (pack / "bin/qpdf").chmod(0o755)
    shutil.copyfile(qpdf_prefix / "lib/libqpdf.30.4.2.dylib", pack / "lib/libqpdf.30.dylib")
    notices = {
        "qpdf-LICENSE.txt": sources["qpdf"] / "LICENSE.txt",
        "qpdf-NOTICE.md": sources["qpdf"] / "NOTICE.md",
        "openssl-LICENSE.txt": sources["openssl"] / "LICENSE.txt",
        "openssl-AUTHORS.md": sources["openssl"] / "AUTHORS.md",
        "jpeg-LICENSE.md": sources["jpeg"] / "LICENSE.md",
        "jpeg-README.ijg": sources["jpeg"] / "README.ijg",
    }
    for name, origin in notices.items():
        shutil.copyfile(origin, pack / "notices" / name)
    for relative in ("lib/libqpdf.30.dylib", "bin/qpdf"):
        binary = pack / relative
        if str(Path.home()).encode() in binary.read_bytes():
            raise RuntimeError("A local home directory was embedded in the engine.")
        run("sign-" + binary.name, ["codesign", "--force", "--sign", "-", binary])
        run("verify-" + binary.name, ["codesign", "--verify", "--strict", binary])
        with (logs / (binary.name + "-libraries.log")).open("wb") as log:
            subprocess.run(["otool", "-L", str(binary)], stdout=log, check=True)
        linked = (logs / (binary.name + "-libraries.log")).read_text().splitlines()[1:]
        if any(not line.strip().startswith(("/usr/lib/", "/System/Library/", "@rpath/libqpdf.30.dylib")) for line in linked):
            raise RuntimeError("A non-system dynamic library was linked into the engine.")
        version = subprocess.check_output(["xcrun", "vtool", "-show-build", str(binary)], text=True)
        if not re.search(r"minos\s+13\.0\b", version):
            raise RuntimeError("The engine deployment target changed.")
    run("version", [pack / "bin/qpdf", "--version"])
    manifest = {"schema": 1, "engine": "qpdf", "version": "12.4.2", "platform": "macos",
                "architecture": arch, "minimum_macos": "13.0", "sources": SOURCES,
                "files": {str(p.relative_to(pack)): digest(p) for p in sorted(pack.rglob("*")) if p.is_file()}}
    (pack / "pack.json").write_text(json.dumps(manifest, indent=2) + "\n")
    print("Development PDF engine built; all upstream tests passed. No release signature or installer was created.")
    print(pack)


if __name__ == "__main__":
    main()
