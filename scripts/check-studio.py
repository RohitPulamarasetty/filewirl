#!/usr/bin/env python3
"""Exercise a local macOS development bundle's real Studio IPC and worker.

Requires Pillow and a GUI session. This does not automate protected-folder
permissions, the native chooser or assistive technology acceptance.
"""
import argparse
import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import tempfile

from PIL import Image

ROOT = Path(__file__).resolve().parent.parent


def run(binary, args):
    result = subprocess.run([str(binary), *map(str, args)], capture_output=True, timeout=60)
    if result.returncode:
        raise RuntimeError(result.stderr.decode(errors="replace"))
    return result


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("bundle", type=Path)
    args = parser.parse_args()
    bundle = args.bundle.resolve()
    host = bundle / "Contents/MacOS/Filewirl"
    studio = (bundle / "Contents/Resources/Filewirl Studio.app" if host.is_file() else bundle)
    binary = studio / "Contents/MacOS/filewirl-studio"
    engine = (host.parent if host.is_file() else binary.parent) / "filewirl-engine"
    if not binary.is_file():
        raise SystemExit("Choose a built Filewirl or Filewirl Studio development bundle.")
    with tempfile.TemporaryDirectory(prefix="filewirl-studio-check-") as temporary:
        work = Path(temporary)
        source = work / "earth.png"
        shutil.copyfile(ROOT / "website/samples/sample.png", source)
        before = digest(source)
        receipt = work / "conversion.json"
        if host.is_file():
            run(host, ["--studio-smoke", source, "--receipt", receipt])
        else:
            run(binary, ["--smoke", source, receipt])
        payload = json.loads(receipt.read_text())
        assert not payload["result"]["failures"], payload
        assert not payload["result"]["cancelled"], payload
        output = Path(payload["outputs"][0])
        assert digest(source) == before
        with Image.open(source) as original, Image.open(output) as converted:
            assert original.size == converted.size
            assert original.convert("RGBA").tobytes() == converted.convert("RGBA").tobytes()
        print("Native Studio → IPC → worker: exact WebP pixels; original preserved; process exited.")
        second = work / "photo.jpg"
        shutil.copyfile(ROOT / "website/samples/sample-jpeg.jpg", second)
        originals = {path.name: (path, digest(path)) for path in (source, second)}
        receipt = work / "batch.json"
        run(binary, ["--smoke", source, receipt, "--also", second])
        payload = json.loads(receipt.read_text())
        assert not payload["result"]["failures"] and len(payload["result"]["results"]) == 2, payload
        for result in payload["result"]["results"]:
            original, before = originals[result["input_name"]]
            output = next(Path(path) for path in payload["outputs"] if Path(path).name == result["name"])
            assert digest(original) == before
            reference = original
            if original.suffix.lower() in (".jpg", ".jpeg"):
                # JPEG decoders may round differently. Verify that the native
                # WebP retains the same decoded pixels as a lossless PNG path,
                # then compare both lossless formats with Pillow's decoders.
                decoded = json.loads(run(engine, ["convert", original, "--to", "png", "--json"]).stdout)
                reference = Path(decoded["results"][0]["result"]["output"])
            with Image.open(reference) as a, Image.open(output) as b:
                assert a.size == b.size and a.convert("RGBA").tobytes() == b.convert("RGBA").tobytes()
        print("Native mixed PNG/JPEG batch: two lossless WebP results; originals preserved.")
        # Exercise the real checksum UI -> IPC -> streaming worker on arbitrary files.
        arbitrary = work / "document.txt"
        arbitrary.write_bytes(b"Filewirl offline checksum\x00\xff")
        empty = work / "empty.bin"
        empty.write_bytes(b"")
        archive = work / "archive.zip"
        import zipfile
        with zipfile.ZipFile(archive, "w") as zipped:
            zipped.writestr("notes.txt", "A real ZIP fixture.")
        checksums = {path.name: (path, digest(path)) for path in (arbitrary, empty, archive)}
        receipt = work / "checksums.json"
        run(binary, ["--smoke", arbitrary, receipt, "--checksum", "--also", empty, "--also", archive])
        payload = json.loads(receipt.read_text())
        assert not payload["failures"] and not payload["cancelled"] and len(payload["results"]) == 3, payload
        for result in payload["results"]:
            original, before = checksums[result["name"]]
            assert result["sha256"] == before == digest(original)
            assert result["bytes"] == original.stat().st_size
        print("Native SHA-256 text/empty/ZIP batch matches hashlib; originals unchanged.")
        large = work / "large.bin"
        with large.open("wb") as stream:
            stream.truncate(128 * 1024 * 1024)
        before = digest(large)
        for mode in ("cancel", "close"):
            receipt = work / (mode + "-hash.json")
            run(binary, ["--smoke", large, receipt, "--checksum", "--" + mode + "-on-hash"])
            payload = json.loads(receipt.read_text())
            assert payload["cancelled"] and not payload["results"] and not payload["failures"], payload
            assert digest(large) == before
            print(f"Native {mode} during hashing: no partial checksum; original unchanged; exited.")
        for mode in ("cancel", "close"):
            source = work / (mode + ".png")
            with Image.open(ROOT / "website/samples/sample.png") as image:
                image.convert("RGB").resize((4000, 3000)).save(source)
            before = digest(source)
            receipt = work / (mode + ".json")
            run(binary, ["--smoke", source, receipt, "--" + mode + "-on-encode"])
            payload = json.loads(receipt.read_text())
            assert "encoding" in payload["stages"], payload
            assert payload["result"]["cancelled"] and not payload["outputs"], payload
            assert digest(source) == before
            assert not list(work.glob(mode + "*.webp"))
            assert not list(work.glob("*.part"))
            print(f"Native {mode} during encoding: original preserved; no output; process exited.")


if __name__ == "__main__":
    main()
