#!/usr/bin/env python3
"""Check an optional PDF development bundle using real Studio IPC and PDFKit.

Requires macOS, a GUI session, Xcode command-line tools and Pillow. Fixtures and
rendered pages exist only in a temporary directory. This does not establish
native chooser permissions, assistive technology or release signing readiness.
"""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import shutil
import tempfile

from PIL import Image

RENDERER = r'''
import AppKit
import PDFKit
let args = CommandLine.arguments
let document = PDFDocument(url: URL(fileURLWithPath: args[1]))!
let folder = URL(fileURLWithPath: args[2], isDirectory: true)
try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
for index in 0..<document.pageCount {
  let page = document.page(at: index)!
  let image = page.thumbnail(of: NSSize(width: 800, height: 600), for: .mediaBox)
  let bitmap = NSBitmapImageRep(data: image.tiffRepresentation!)!
  try bitmap.representation(using: .png, properties: [:])!.write(
    to: folder.appendingPathComponent("\(index).png"), options: .withoutOverwriting)
}
'''


def run(binary, args, *, data=None, success=True):
    result = subprocess.run([str(binary), *map(str, args)], input=data,
                            capture_output=True, timeout=75)
    if success and result.returncode:
        raise RuntimeError(result.stderr.decode(errors="replace"))
    return result


def fixture(path, *, catalog="", page="", title="First document"):
    """Generate a small valid PDF with distinct pages, five boxes and metadata."""
    objects = [f"<< /Type /Catalog /Pages 2 0 R {catalog} >>",
               "<< /Type /Pages /Kids [3 0 R 5 0 R 7 0 R] /Count 3 >>"]
    for number in range(1, 4):
        content = f"q 1 1 1 rg 0 0 400 300 re f {number / 4} 0.3 0.6 rg 32 32 {number * 60} 70 re f Q\n"
        objects += [f"<< /Type /Page /Parent 2 0 R /Resources << >> /MediaBox [0 0 400 300] /CropBox [10 10 390 290] /BleedBox [12 12 388 288] /TrimBox [14 14 386 286] /ArtBox [16 16 384 284] /Contents {4 + (number-1)*2} 0 R {page} >>",
                    f"<< /Length {len(content)} >>\nstream\n{content}endstream"]
    objects.append(f"<< /Title ({title}) /Author (Filewirl test) /Subject (Page preservation) /Keywords (alpha, beta) /Creator (Filewirl tests) /Producer (Fixture writer) /CreationDate (D:20261201000000Z) /ModDate (D:20261202000000Z) >>")
    raw = bytearray(b"%PDF-1.7\n%\xe2\xe3\xcf\xd3\n")
    offsets = [0]
    for index, body in enumerate(objects, 1):
        offsets.append(len(raw))
        raw.extend(f"{index} 0 obj\n{body}\nendobj\n".encode())
    start = len(raw)
    raw.extend(f"xref\n0 {len(offsets)}\n0000000000 65535 f \n".encode())
    for offset in offsets[1:]:
        raw.extend(f"{offset:010d} 00000 n \n".encode())
    raw.extend(f"trailer\n<< /Size {len(offsets)} /Root 1 0 R /Info 9 0 R >>\nstartxref\n{start}\n%%EOF\n".encode())
    path.write_bytes(raw)


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("bundle", type=Path)
    parser.add_argument("--worker-only", action="store_true", help="Skip Studio GUI smoke cases (for headless CI).")
    args = parser.parse_args()
    bundle = args.bundle.resolve()
    outer = bundle / "Contents/MacOS"
    studio = bundle / "Contents/Resources/Filewirl Studio.app"
    binary = studio / "Contents/MacOS/filewirl-studio"
    engine = outer / "filewirl-engine"
    validator = outer / "filewirl-pdf-check"
    if not all(p.is_file() for p in (binary, engine, validator)):
        raise SystemExit("Choose an assembled macOS desktop bundle with the optional PDF pack.")
    capabilities = json.loads(run(engine, ["capabilities"]).stdout)
    assert capabilities["pdf"]["installed"], capabilities
    with tempfile.TemporaryDirectory(prefix="filewirl-pdf-check-") as temporary:
        root = Path(temporary)
        swift = root / "Render.swift"
        swift.write_text(RENDERER)
        renderer = root / "render"
        run("xcrun", ["swiftc", "-swift-version", "6", "-warnings-as-errors", swift, "-o", renderer])
        for mode, options, order in [
            ("select", ["--pdf-mode", "select", "--pdf-pages", "3,1-2"], [2, 0, 1]),
            ("extract", ["--pdf-mode", "select", "--pdf-pages", "2"], [1]),
            ("rotate", ["--pdf-mode", "rotate", "--pdf-pages", "1", "--pdf-degrees", "90"], None),
            ("merge", ["--pdf-mode", "merge"], [0, 1, 2, 0, 1, 2]),
            ("cancel", ["--cancel-on-pdf"], None),
            ("close", ["--close-on-pdf"], None),
        ]:
            if args.worker_only and mode in ("cancel", "close"):
                continue
            work = root / mode
            work.mkdir()
            source = work / "@source.pdf"
            fixture(source)
            originals = {source: digest(source)}
            if mode == "merge":
                second = work / "second.pdf"
                fixture(second, title="Second document")
                originals[second] = digest(second)
                options += ["--also", str(second)]
            receipt = work / "receipt.json"
            # A colliding name must never be overwritten.
            collision = work / "@source-1.pdf"
            collision.write_bytes(b"Existing file: preserve these bytes.")
            originals[collision] = digest(collision)
            if args.worker_only:
                request = {"protocol": 1}
                if mode == "rotate":
                    request.update(operation="pdf_rotate", input=str(source), pages=[1], degrees=90)
                else:
                    order_input = None if mode == "merge" else [
                        {"input": 0, "page": n + 1} for n in order]
                    request.update(operation="pdf_assemble", inputs=[str(p) for p in originals if p != collision], pages=order_input)
                events = run(engine, ["worker"], data=json.dumps(request).encode()).stdout.splitlines()
                payload = json.loads(events[-1])
                assert payload["event"] == "completed", payload
            else:
                run(binary, ["--smoke", source, receipt, "--pdf", *options])
                payload = json.loads(receipt.read_text())
            assert all(digest(p) == sha for p, sha in originals.items())
            if mode in ("cancel", "close"):
                assert payload.get("cancelled") and "result" not in payload, payload
                assert set(work.iterdir()) == {*originals, receipt}
                print(f"Native PDF {mode}: no partial output; originals preserved.", flush=True)
                continue
            output = Path(payload["result"]["output"])
            assert output.is_file() and output not in originals, payload
            original_info = json.loads(run(validator, ["inspect", source]).stdout)
            info = json.loads(run(validator, ["inspect", output]).stdout)
            assert info["metadata"] == original_info["metadata"], (mode, info)
            expected_order = order if order is not None else [0, 1, 2]
            expected = [dict(original_info["pages"][i]) for i in expected_order]
            if mode == "rotate":
                expected[0]["rotation"] = 90
            assert info["pages"] == expected, (mode, info, expected)
            if order is not None:
                run(renderer, [source, work / "original"])
                run(renderer, [output, work / "output"])
                for index, reference in enumerate(order):
                    with Image.open(work / "original" / f"{reference}.png") as a, Image.open(work / "output" / f"{index}.png") as b:
                        assert a.size == b.size and a.convert("RGBA").tobytes() == b.convert("RGBA").tobytes()
            print(f"{'Worker' if args.worker_only else 'Native'} PDF {mode}: page order/rotation, five boxes, metadata and source preservation checked.", flush=True)
        # Relative rotations and cross-document selections must retain each
        # page's geometry and the first selected document's metadata.
        extra = root / "page-references"
        (extra / "first").mkdir(parents=True)
        (extra / "second").mkdir()
        first, second = extra / "first/first.pdf", extra / "second/second.pdf"
        fixture(first, page="/Rotate 90")
        fixture(second, title="Second document")
        originals = {path: digest(path) for path in (first, second)}

        def worker(request):
            events = run(engine, ["worker"], data=json.dumps({"protocol": 1, **request}).encode()).stdout.splitlines()
            done = json.loads(events[-1])
            assert done["event"] == "completed", done
            return Path(done["result"]["output"])

        before = json.loads(run(validator, ["inspect", first]).stdout)
        other = json.loads(run(validator, ["inspect", second]).stdout)
        rotated = worker({"operation": "pdf_rotate", "input": str(first), "pages": [1, 3], "degrees": 270})
        actual = json.loads(run(validator, ["inspect", rotated]).stdout)
        expected = [dict(page) for page in before["pages"]]
        expected[0]["rotation"] = expected[2]["rotation"] = 0
        assert actual["pages"] == expected and actual["metadata"] == before["metadata"]
        combined = worker({"operation": "pdf_assemble", "inputs": [str(first), str(second)],
                           "pages": [{"input": 1, "page": 2}, {"input": 0, "page": 3}, {"input": 1, "page": 2}]})
        actual = json.loads(run(validator, ["inspect", combined]).stdout)
        assert combined.parent == second.parent.resolve()
        assert actual["metadata"] == other["metadata"]
        assert actual["pages"] == [other["pages"][1], before["pages"][2], other["pages"][1]]
        assert all(digest(path) == sha for path, sha in originals.items())
        print("PDF relative rotation, cross-document order, duplicate pages and primary metadata checked.", flush=True)
        for name, catalog, page in [
            ("form", "/AcroForm << /Fields [] >>", ""),
            ("javascript", "/OpenAction << /S /JavaScript /JS (app.alert) >>", ""),
            ("tags", "/StructTreeRoot << /Type /StructTreeRoot /K [] >>", ""),
            ("layers", "/OCProperties << /OCGs [] /D << /Order [] >> >>", ""),
            ("output-intents", "/OutputIntents []", ""),
            ("articles", "/Threads []", ""),
            ("signature", "/Perms << /DocMDP << /Type /Sig /Filter /Adobe.PPKLite /SubFilter /adbe.pkcs7.detached /ByteRange [0 0 0 0] /Contents <> >> >>", ""),
            ("annotation", "", "/Annots [<< /Type /Annot /Subtype /Text /Rect [0 0 20 20] >>]"),
        ]:
            work = root / name
            work.mkdir()
            source = work / "unsupported.pdf"
            fixture(source, catalog=catalog, page=page)
            before = digest(source)
            request = {"protocol": 1, "operation": "pdf_assemble", "inputs": [str(source)], "pages": None}
            result = run(engine, ["worker"], data=json.dumps(request).encode(), success=False)
            assert result.returncode != 0, (name, result.stdout)
            events = [json.loads(line) for line in result.stdout.splitlines()]
            assert events[-1]["event"] == "failed", events
            assert events[-1]["error"] == "unsupported_pdf", events
            assert digest(source) == before and list(work.iterdir()) == [source]
            print(f"PDF {name}: rejected without output or source changes.", flush=True)


        work = root / "encrypted"
        work.mkdir()
        clear = work / "clear.pdf"
        fixture(clear)
        encrypted = work / "encrypted.pdf"
        qpdf = bundle / "Contents/Resources/Engines/qpdf/bin/qpdf"
        run(qpdf, ["--encrypt", "", "test-owner", "256", "--", clear, encrypted])
        request = {"protocol": 1, "operation": "pdf_assemble", "inputs": [str(encrypted)], "pages": None}
        before = {p: digest(p) for p in work.iterdir()}
        rejection = run(engine, ["worker"], data=json.dumps(request).encode(), success=False)
        assert rejection.returncode != 0
        assert json.loads(rejection.stdout.splitlines()[-1])["error"] == "unsupported_pdf"
        assert set(work.iterdir()) == set(before) and all(digest(p) == sha for p, sha in before.items())
        print("Encrypted PDF: rejected, including with an empty user password.", flush=True)

        # Hash validation must fail closed before altered pack code is executed.
        clone = root / "integrity/Contents"
        (clone / "MacOS").mkdir(parents=True)
        shutil.copy2(engine, clone / "MacOS/filewirl-engine")
        shutil.copy2(validator, clone / "MacOS/filewirl-pdf-check")
        shutil.copytree(bundle / "Contents/Resources/Engines", clone / "Resources/Engines")
        copied_engine = clone / "MacOS/filewirl-engine"
        assert json.loads(run(copied_engine, ["capabilities"]).stdout)["pdf"]["installed"]
        notice = clone / "Resources/Engines/qpdf/notices/qpdf-NOTICE.md"
        notice.write_bytes(notice.read_bytes() + b"\nChanged pack file.\n")
        assert not json.loads(run(copied_engine, ["capabilities"]).stdout)["pdf"]["installed"]
        print("PDF pack integrity: altered inventoried file disables the engine.", flush=True)


if __name__ == "__main__":
    main()
