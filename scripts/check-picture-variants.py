#!/usr/bin/env python3
"""Convert valid but unusual pictures and compare the result with Pillow.

    check-picture-variants.py ENGINE [--work DIRECTORY] [--only TEXT] [--small]

Every picture is made here, so nothing private is needed. Each one is valid in
its format; a refusal is a failure. The result has to open elsewhere, have the
right size and show the same colours as Pillow and LittleCMS make of the source.
    pip install Pillow
"""
import argparse, concurrent.futures, io, pathlib, random, shutil, struct, subprocess, sys, tempfile, zlib
from PIL import Image, ImageCms, ImageDraw, ImageFilter, ImageSequence

Image.MAX_IMAGE_PIXELS = None
SRGB = ImageCms.ImageCmsProfile(ImageCms.createProfile("sRGB"))


def scene(width=240, height=160, mode="RGB"):
    """Smooth colour with a few hard edges, so both hue and place show."""
    small = Image.new("RGB", (12, 8))
    small.putdata([(20 + x * 19, 30 + y * 27, 220 - x * 8 - y * 10) for y in range(8) for x in range(12)])
    picture = small.resize((width, height), Image.Resampling.BICUBIC)
    draw = ImageDraw.Draw(picture)
    draw.rectangle([width // 10, height // 10, width // 3, height // 3], fill=(200, 40, 40))
    draw.rectangle([width // 2, height // 2, width * 4 // 5, height * 4 // 5], fill=(30, 140, 60))
    return picture.convert(mode)


def noisy(width, height):
    rng = random.Random(7)
    grain = Image.frombytes("L", (width // 2, height // 2), rng.randbytes((width // 2) * (height // 2)))
    grain = grain.resize((width, height)).convert("RGB")
    return Image.blend(scene(width, height), grain, 0.15)


def png_chunks(data):
    at = 8
    while at < len(data):
        size = struct.unpack(">I", data[at:at + 4])[0]
        yield data[at + 4:at + 8], data[at + 8:at + 8 + size]
        at += 12 + size


def png(chunks):
    out = b"\x89PNG\r\n\x1a\n"
    for kind, body in chunks:
        out += struct.pack(">I", len(body)) + kind + body + struct.pack(">I", zlib.crc32(kind + body))
    return out


def saved(picture, kind, **options):
    out = io.BytesIO()
    # A copy: saving keeps its options on the picture, which other threads share.
    picture.copy().save(out, kind, **options)
    return out.getvalue()


def with_chunks(data, *extra):
    chunks = list(png_chunks(data))
    return png([chunks[0], *extra, *chunks[1:]])


# ICC profiles, written by hand so no system file is needed ------------------
def tag_xyz(x, y, z):
    return b"XYZ \0\0\0\0" + struct.pack(">3i", *(round(v * 65536) for v in (x, y, z)))


def tag_gamma(value):
    return b"curv\0\0\0\0" + struct.pack(">IH", 1, round(value * 256)) + b"\0\0"


def tag_text(text):
    raw = text.encode() + b"\0"
    return b"desc\0\0\0\0" + struct.pack(">I", len(raw)) + raw + b"\0" * 79


def icc(space, tags, pcs=b"XYZ ", kind=b"mntr"):
    tags = {b"desc": tag_text("test"), b"cprt": b"text\0\0\0\0none\0", b"wtpt": tag_xyz(0.9642, 1, 0.8249), **tags}
    at, table, body = 128 + 4 + 12 * len(tags), b"", b""
    for name, data in tags.items():
        data += b"\0" * (-len(data) % 4)
        table += name + struct.pack(">II", at + len(body), len(data))
        body += data
    size = at + len(body)
    head = struct.pack(">I4sI4s4s4s", size, b"lcms", 0x02400000, kind, space, pcs) + b"\0" * 12 + b"acsp"
    head += b"\0" * (68 - len(head)) + struct.pack(">3i", 63190, 65536, 54061)
    return head + b"\0" * (128 - len(head)) + struct.pack(">I", len(tags)) + table + body


ADOBE = {b"rXYZ": tag_xyz(.60974, .31111, .01947), b"gXYZ": tag_xyz(.20528, .62567, .06087),
         b"bXYZ": tag_xyz(.14919, .06322, .74457), b"rTRC": tag_gamma(2.2), b"gTRC": tag_gamma(2.2), b"bTRC": tag_gamma(2.2)}

PRO_PHOTO = {b"rXYZ": tag_xyz(.7977, .2880, 0), b"gXYZ": tag_xyz(.1352, .7119, .0001), b"bXYZ": tag_xyz(.0313, .0001, .8249),
             b"rTRC": tag_gamma(1.8), b"gTRC": tag_gamma(1.8), b"bTRC": tag_gamma(1.8)}


def lut_rgb():
    """A scanner profile: colours through a table (mft2, Lab) and no matrix."""
    # Wider colours than the screen's, so a skipped conversion shows.
    grid, wide = 9, ImageCms.ImageCmsProfile(io.BytesIO(icc(b"RGB ", ADOBE)))
    points = Image.new("RGB", (grid ** 3, 1))
    points.putdata([(r * 255 // 8, g * 255 // 8, b * 255 // 8) for r in range(grid) for g in range(grid) for b in range(grid)])
    lab = ImageCms.applyTransform(points, ImageCms.buildTransform(wide, ImageCms.createProfile("LAB"), "RGB", "LAB"))
    table = b""
    # The raw bytes hold a and b as signed numbers, whatever Pillow's version.
    for l, a, b in struct.iter_unpack(">Bbb", lab.tobytes()):
        table += struct.pack(">3H", l * 65280 // 255, (a + 128) * 256, (b + 128) * 256)
    ramp = struct.pack(">2H", 0, 65535)
    body = b"mft2\0\0\0\0" + bytes([3, 3, grid, 0]) + struct.pack(">9i", 65536, 0, 0, 0, 65536, 0, 0, 0, 65536)
    body += struct.pack(">2H", 2, 2) + ramp * 3 + table + ramp * 3
    return icc(b"RGB ", {b"A2B0": body}, pcs=b"Lab ", kind=b"scnr")


# A real print profile, where the system has one.
PRINT = pathlib.Path("/System/Library/ColorSync/Profiles/Generic CMYK Profile.icc")
GREY = icc(b"GRAY", {b"kTRC": tag_gamma(2.2)})


def exif(orientation):
    data = Image.Exif()
    data[274] = orientation
    return data.tobytes()


def tiff16(picture):
    """Pillow writes no 16-bit RGB TIFF."""
    w, h = picture.size
    raw = b"".join(struct.pack("<H", v * 257) for v in picture.tobytes())
    entries = [(256, 3, 1, w), (257, 3, 1, h), (258, 3, 3, 8), (259, 3, 1, 1), (262, 3, 1, 2), (273, 4, 1, 14),
               (277, 3, 1, 3), (278, 3, 1, h), (279, 4, 1, len(raw))]
    ifd = struct.pack("<H", len(entries)) + b"".join(struct.pack("<HHII", *e) for e in entries) + b"\0\0\0\0"
    return b"II*\0" + struct.pack("<I", 14 + len(raw)) + struct.pack("<3H", 16, 16, 16) + raw + ifd


def tiff(size, samples, kind, data, bits=8, extra=None, order="<", big=False, sample_format=1, planes=1, tile=None):
    """Any uncompressed TIFF. `data` is a list of strips, or of tiles."""
    w, h = size
    short, long, word = order + "H", order + "I", order + ("Q" if big else "I")
    tags = [(256, 4, [w]), (257, 4, [h]), (258, 3, [bits] * samples), (259, 3, [1]), (262, 3, [kind]), (277, 3, [samples]), (284, 3, [planes]), (339, 3, [sample_format] * samples)]
    if extra is not None:
        tags.append((338, 3, [extra]))
    start, places = 16 if big else 8, []
    for part in data:
        places.append(start)
        start += len(part)
    start += start % 2
    if tile:
        tags += [(322, 3, [tile]), (323, 3, [tile]), (324, 4, places), (325, 4, [len(d) for d in data])]
    else:
        tags += [(273, 4, places), (278, 4, [h]), (279, 4, [len(d) for d in data])]
    tags.sort()
    room, entry, after = (8, 20, b"") if big else (4, 12, b"")
    end = start + (8 if big else 2) + entry * len(tags) + room
    body = struct.pack(order + ("Q" if big else "H"), len(tags))
    for tag, type_, values in tags:
        packed = b"".join(struct.pack(short if type_ == 3 else long, v) for v in values)
        if len(packed) > room:
            place, after = end + len(after), after + packed + b"\0" * (len(packed) % 2)
            packed = struct.pack(word, place)
        body += struct.pack(short, tag) + struct.pack(short, type_) + struct.pack(word, len(values)) + packed.ljust(room, b"\0")
    mark = b"II" if order == "<" else b"MM"
    head = mark + (struct.pack(order + "HHHQ", 43, 8, 0, start) if big else struct.pack(order + "HI", 42, start))
    pixels = b"".join(data)
    return head + pixels + b"\0" * (len(pixels) % 2) + body + b"\0" * room + after


def samples(picture, to=lambda v: bytes([v])):
    return b"".join(map(to, picture.tobytes()))


def with_extra(picture, extra):
    """Whole pixels with one more channel at the end."""
    flat, more, n = picture.tobytes(), extra.tobytes(), len(picture.getbands())
    return b"".join(flat[i * n:(i + 1) * n] + more[i:i + 1] for i in range(len(more)))


def interlaced(picture):
    """Pillow writes no Adam7 PNG."""
    w, h = picture.size
    n, data, raw = len(picture.getbands()), picture.tobytes(), b""
    for x0, y0, dx, dy in ((0, 0, 8, 8), (4, 0, 8, 8), (0, 4, 4, 8), (2, 0, 4, 4), (0, 2, 2, 4), (1, 0, 2, 2), (0, 1, 1, 2)):
        for y in range(y0, h, dy):
            raw += b"\0" + b"".join(data[(y * w + x) * n:(y * w + x + 1) * n] for x in range(x0, w, dx))
    return png([(b"IHDR", struct.pack(">2I5B", w, h, 8, {1: 0, 3: 2, 4: 6}[n], 0, 0, 1)), (b"IDAT", zlib.compress(raw)), (b"IEND", b"")])


def low_grey(picture, bits):
    w, h = picture.size
    data, raw = picture.tobytes(), b""
    for y in range(h):
        line = 0
        for x in range(w):
            line = line << bits | data[y * w + x] >> (8 - bits)
        used = w * bits
        raw += b"\0" + (line << (-used % 8)).to_bytes((used + 7) // 8, "big")
    return png([(b"IHDR", struct.pack(">2I5B", w, h, bits, 0, 0, 0, 0)), (b"IDAT", zlib.compress(raw)), (b"IEND", b"")])


def bmp(picture, kind):
    """BMPs from Windows, cameras and games that Pillow reads and doesn't write."""
    w, h = picture.size
    data = picture.convert("RGB").tobytes()
    pixel = lambda x, y: data[(y * w + x) * 3:(y * w + x) * 3 + 3]
    rows, height, bits, packing, masks, colours = range(h - 1, -1, -1), h, 24, 0, b"", b""
    if kind == "top-down":
        rows, height = range(h), -h
    if kind in ("565", "555"):
        bits = 16
        packing, masks = (3, struct.pack("<3I", 0xf800, 0x7e0, 0x1f)) if kind == "565" else (0, b"")
        green = 6 if kind == "565" else 5
        make = lambda p: struct.pack("<H", p[0] >> 3 << (5 + green) | p[1] >> (8 - green) << 5 | p[2] >> 3)
        body = b"".join((b"".join(make(pixel(x, y)) for x in range(w))).ljust((w * 2 + 3) // 4 * 4, b"\0") for y in rows)
    elif kind == "rle8":
        small = picture.convert("RGB").quantize(200)
        table, index = small.getpalette()[:600], small.tobytes()
        colours = b"".join(bytes((table[i + 2], table[i + 1], table[i], 0)) for i in range(0, len(table), 3)).ljust(1024, b"\0")
        bits, packing, body = 8, 1, b""
        for y in rows:
            line, x = index[y * w:(y + 1) * w], 0
            while x < w:
                run = 1
                while x + run < w and run < 255 and line[x + run] == line[x]:
                    run += 1
                body, x = body + bytes((run, line[x])), x + run
            body += b"\0\0"
        body += b"\0\1"
    else:
        body = b"".join((b"".join(pixel(x, y)[::-1] for x in range(w))).ljust((w * 3 + 3) // 4 * 4, b"\0") for y in rows)
    start = 54 + len(masks) + len(colours)
    return b"BM" + struct.pack("<IHHI", start + len(body), 0, 0, start) + struct.pack("<IiiHHIIiiII", 40, w, height, 1, bits, packing, len(body), 2835, 2835, 0, 0) + masks + colours + body


def png16(picture):
    w, h = picture.size
    data, row = picture.tobytes(), w * 3
    raw = b"".join(b"\0" + b"".join(bytes((v, v)) for v in data[y * row:(y + 1) * row]) for y in range(h))
    return png([(b"IHDR", struct.pack(">2I5B", w, h, 16, 2, 0, 0, 0)), (b"IDAT", zlib.compress(raw)), (b"IEND", b"")])


def gif(frames, size, background=False):
    pictures = []
    for i in range(frames):
        picture = scene(*size) if not pictures or background else pictures[0].copy()
        ImageDraw.Draw(picture).ellipse([i * 3 % size[0], 20, i * 3 % size[0] + 30, 50], fill=(250, 220, 20))
        pictures.append(picture)
    return saved(pictures[0], "GIF", save_all=True, append_images=pictures[1:], duration=40, loop=0)


def svg(shapes=10, depth=0, extra=""):
    body = "".join(f'<rect x="{i % 240}" y="{i // 240 % 160}" width="9" height="9" fill="#{i * 7919 % 0xffffff:06x}"/>' for i in range(shapes))
    return ('<svg xmlns="http://www.w3.org/2000/svg" width="240" height="160">' + extra + "<g>" * depth + body + "</g>" * depth + "</svg>").encode()


def variants():
    """name, extension, how to make it, and how it is compared: colour, or size only."""
    rgb, alpha = scene(), scene().convert("RGBA")
    alpha.putalpha(Image.linear_gradient("L").resize(alpha.size))
    adobe, table = icc(b"RGB ", ADOBE), lut_rgb()
    p3 = icc(b"RGB ", {**ADOBE, b"rXYZ": tag_xyz(.51512, .2412, -.00105), b"gXYZ": tag_xyz(.29198, .69225, .04189), b"bXYZ": tag_xyz(.1571, .06657, .78407)})
    yield "jpeg", "jpg", lambda: saved(rgb, "JPEG", quality=95), "colour"
    yield "jpeg-3mb-photo", "jpg", lambda: saved(noisy(4000, 3000), "JPEG", quality=80), "colour"
    yield "jpeg-108mp", "jpg", lambda: saved(scene(12000, 9000), "JPEG", quality=80), "size"
    yield "jpeg-200mp", "jpg", lambda: saved(scene(16320, 12240), "JPEG", quality=60), "size"
    yield "jpeg-panorama", "jpg", lambda: saved(scene(40000, 2500), "JPEG", quality=70), "size"
    yield "jpeg-progressive", "jpg", lambda: saved(rgb, "JPEG", quality=95, progressive=True), "colour"
    yield "jpeg-420", "jpg", lambda: saved(rgb, "JPEG", quality=95, subsampling=2), "colour"
    yield "jpeg-444", "jpg", lambda: saved(rgb, "JPEG", quality=95, subsampling=0), "colour"
    yield "jpeg-grey", "jpg", lambda: saved(scene(mode="L"), "JPEG", quality=95), "colour"
    yield "jpeg-grey-profile", "jpg", lambda: saved(scene(mode="L"), "JPEG", quality=95, icc_profile=GREY), "colour"
    yield "jpeg-cmyk", "jpg", lambda: saved(scene(mode="CMYK"), "JPEG", quality=95), "loose"
    if PRINT.exists():
        ink = PRINT.read_bytes()
        yield "jpeg-cmyk-profile", "jpg", lambda: saved(scene(mode="CMYK"), "JPEG", quality=95, icc_profile=ink), "colour"
        yield "tiff-cmyk-profile", "tif", lambda: saved(scene(mode="CMYK"), "TIFF", icc_profile=ink), "colour"
    yield "jpeg-adobe-rgb", "jpg", lambda: saved(rgb, "JPEG", quality=95, icc_profile=adobe), "colour"
    yield "jpeg-display-p3", "jpg", lambda: saved(rgb, "JPEG", quality=95, icc_profile=p3), "colour"
    yield "jpeg-table-profile", "jpg", lambda: saved(rgb, "JPEG", quality=95, icc_profile=table), "colour"
    yield "jpeg-broken-profile", "jpg", lambda: saved(rgb, "JPEG", quality=95, icc_profile=b"not a profile" * 20), "plain"
    yield "jpeg-named-png", "png", lambda: saved(rgb, "JPEG", quality=95), "colour"
    yield "webp-named-jpg", "jpg", lambda: saved(rgb, "WEBP", quality=95), "colour"
    for turn in range(2, 9):
        yield f"jpeg-orientation-{turn}", "jpg", lambda turn=turn: saved(rgb, "JPEG", quality=95, exif=exif(turn)), "colour"
    yield "jpeg-trailing-data", "jpg", lambda: saved(rgb, "JPEG", quality=95) + b"phone data" * 50, "colour"
    yield "png-rgba", "png", lambda: saved(alpha, "PNG"), "alpha"
    yield "png-palette", "png", lambda: saved(rgb.quantize(64), "PNG"), "colour"
    yield "png-palette-clear", "png", lambda: saved(rgb.quantize(64), "PNG", transparency=0), "alpha"
    yield "png-1bit", "png", lambda: saved(scene(mode="1"), "PNG"), "colour"
    yield "png-grey-alpha", "png", lambda: saved(alpha.convert("LA"), "PNG"), "alpha"
    yield "png-grey-profile", "png", lambda: saved(scene(mode="L"), "PNG", icc_profile=GREY), "colour"
    yield "png-16bit", "png", lambda: png16(rgb), "colour"
    yield "png-table-profile", "png", lambda: saved(rgb, "PNG", icc_profile=table), "colour"
    yield "png-gamma-only", "png", lambda: with_chunks(saved(rgb, "PNG"), (b"gAMA", struct.pack(">I", 45454))), "plain"
    yield "png-gamma-1", "png", lambda: with_chunks(saved(rgb, "PNG"), (b"gAMA", struct.pack(">I", 100000))), "size"
    yield "png-other-primaries", "png", lambda: with_chunks(saved(rgb, "PNG"), (b"gAMA", struct.pack(">I", 45455)), (b"cHRM", struct.pack(">8I", 31270, 32900, 64000, 33000, 30000, 60000, 15000, 5999))), "plain"
    yield "png-cicp-srgb", "png", lambda: with_chunks(saved(rgb, "PNG"), (b"cICP", bytes([1, 13, 0, 1]))), "plain"
    yield "png-cicp-p3", "png", lambda: with_chunks(saved(rgb, "PNG"), (b"cICP", bytes([12, 13, 0, 1]))), "size"
    yield "png-cicp-hdr", "png", lambda: with_chunks(saved(rgb, "PNG"), (b"cICP", bytes([9, 16, 0, 1]))), "size"
    yield "png-animated", "png", lambda: saved(rgb, "PNG", save_all=True, append_images=[rgb.transpose(Image.Transpose.FLIP_LEFT_RIGHT)], duration=80), "colour"
    yield "png-tall-screenshot", "png", lambda: saved(scene(1200, 32000), "PNG"), "size"
    yield "png-1px", "png", lambda: saved(Image.new("RGB", (1, 1), (10, 200, 30)), "PNG"), "colour"
    yield "webp-lossy", "webp", lambda: saved(rgb, "WEBP", quality=95), "colour"
    yield "webp-alpha", "webp", lambda: saved(alpha, "WEBP", lossless=True), "alpha"
    yield "webp-animated", "webp", lambda: saved(rgb, "WEBP", lossless=True, save_all=True, append_images=[rgb.transpose(Image.Transpose.FLIP_LEFT_RIGHT)], duration=80), "colour"
    yield "avif", "avif", lambda: saved(rgb, "AVIF", quality=95), "colour"
    yield "avif-alpha", "avif", lambda: saved(alpha, "AVIF", quality=95), "alpha"
    yield "jp2", "jp2", lambda: saved(rgb, "JPEG2000"), "colour"
    yield "bmp", "bmp", lambda: saved(rgb, "BMP"), "colour"
    yield "bmp-palette", "bmp", lambda: saved(rgb.quantize(64), "BMP"), "colour"
    yield "gif", "gif", lambda: saved(rgb.quantize(128), "GIF"), "colour"
    yield "gif-short", "gif", lambda: gif(12, (240, 160)), "colour"
    yield "gif-250-frames", "gif", lambda: gif(250, (240, 160)), "colour"
    yield "gif-3mb-recording", "gif", lambda: gif(120, (1280, 720)), "colour"
    yield "ico", "ico", lambda: saved(rgb.resize((64, 64)), "ICO", sizes=[(64, 64)]), "size"
    yield "tiff", "tiff", lambda: saved(rgb, "TIFF"), "colour"
    for packing in ("tiff_lzw", "tiff_deflate", "packbits", "jpeg"):
        yield f"tiff-{packing.removeprefix('tiff_')}", "tiff", lambda packing=packing: saved(rgb, "TIFF", compression=packing), "colour"
    yield "tiff-fax", "tif", lambda: saved(scene(mode="1"), "TIFF", compression="group4"), "colour"
    yield "tiff-grey", "tif", lambda: saved(scene(mode="L"), "TIFF"), "colour"
    yield "tiff-grey-profile", "tif", lambda: saved(scene(mode="L"), "TIFF", icc_profile=GREY), "colour"
    yield "tiff-cmyk", "tif", lambda: saved(scene(mode="CMYK"), "TIFF"), "loose"
    yield "tiff-lab", "tif", lambda: saved(ImageCms.applyTransform(rgb, ImageCms.buildTransform(SRGB, ImageCms.createProfile("LAB"), "RGB", "LAB")), "TIFF"), "size"
    yield "tiff-palette", "tif", lambda: saved(rgb.quantize(64), "TIFF"), "colour"
    yield "tiff-16bit", "tif", lambda: tiff16(rgb), "rgb16"
    yield "tiff-pages", "tif", lambda: saved(rgb, "TIFF", save_all=True, append_images=[scene(100, 90)]), "colour"
    size, inks, clear = rgb.size, scene(mode="CMYK"), alpha.getchannel("A")
    white, twice = Image.new("L", size, 255), lambda v: struct.pack("<H", v * 257)
    seen = lambda picture: png_of(over_white(picture.convert("RGB"), clear))
    yield "tiff-big", "tif", lambda: saved(rgb, "TIFF", big_tiff=True, compression="tiff_lzw"), "colour"
    yield "tiff-big-profile", "tif", lambda: saved(rgb, "TIFF", big_tiff=True, icc_profile=adobe), "colour"
    yield "tiff-big-palette", "tif", lambda: saved(rgb.quantize(64), "TIFF", big_tiff=True), "colour"
    yield "tiff-big-endian", "tif", lambda: tiff(size, 3, 2, [rgb.tobytes()], order=">", big=True), ("rgb", png_of(rgb))
    yield "tiff-mac-order", "tif", lambda: tiff(size, 3, 2, [rgb.tobytes()], order=">"), "colour"
    yield "tiff-planar", "tif", lambda: tiff(size, 3, 2, [c.tobytes() for c in rgb.split()], planes=2), ("rgb", png_of(rgb))
    yield "tiff-tiles", "tif", lambda: tiff(size, 3, 2, [rgb.crop((x, y, x + 64, y + 64)).tobytes() for y in range(0, size[1], 64) for x in range(0, size[0], 64)], tile=64), ("rgb", png_of(rgb))
    yield "tiff-float", "tif", lambda: tiff(size, 3, 2, [samples(rgb, lambda v: struct.pack("<f", v / 255))], bits=32, sample_format=3), "size"
    yield "tiff-grey-16bit", "tif", lambda: tiff(size, 1, 1, [samples(scene(mode="L"), twice)], bits=16), ("rgb", png_of(scene(mode="L")))
    yield "tiff-white-is-zero", "tif", lambda: tiff(size, 1, 0, [samples(scene(mode="L"), lambda v: bytes([255 - v]))]), ("rgb", png_of(scene(mode="L")))
    yield "tiff-alpha", "tif", lambda: saved(alpha, "TIFF"), "alpha"
    yield "tiff-alpha-multiplied", "tif", lambda: tiff(size, 4, 2, [alpha.convert("RGBa").tobytes()], extra=1), ("alpha", seen(rgb))
    yield "tiff-cmyk-alpha", "tif", lambda: tiff(size, 5, 5, [with_extra(inks, clear)], extra=2), ("loose", seen(inks))
    yield "tiff-cmyk-alpha-16bit", "tif", lambda: tiff(size, 5, 5, [b"".join(twice(v) for v in with_extra(inks, clear))], bits=16, extra=2), ("loose", seen(inks))
    yield "tiff-cmyk-spot-ink", "tif", lambda: tiff(size, 5, 5, [with_extra(inks, clear)], extra=0), ("loose", png_of(inks.convert("RGB")))
    yield "tiff-cmyk-planar", "tif", lambda: tiff(size, 4, 5, [c.tobytes() for c in inks.split()], planes=2), ("loose", png_of(inks.convert("RGB")))
    yield "png-interlaced", "png", lambda: interlaced(rgb), "colour"
    yield "png-interlaced-alpha", "png", lambda: interlaced(alpha), "alpha"
    for bits in (1, 2, 4):
        yield f"png-grey-{bits}bit", "png", lambda bits=bits: low_grey(scene(mode="L"), bits), "loose"
    yield "png-palette-16", "png", lambda: saved(rgb.quantize(16), "PNG", bits=4), "colour"
    yield "png-pro-photo", "png", lambda: saved(rgb, "PNG", icc_profile=icc(b"RGB ", PRO_PHOTO)), "colour"
    yield "jpeg-pro-photo", "jpg", lambda: saved(rgb, "JPEG", quality=95, icc_profile=icc(b"RGB ", PRO_PHOTO)), "colour"
    yield "webp-adobe-rgb", "webp", lambda: saved(rgb, "WEBP", lossless=True, icc_profile=adobe), "colour"
    yield "avif-p3", "avif", lambda: saved(rgb, "AVIF", quality=95, icc_profile=p3), "colour"
    for kind in ("top-down", "565", "555", "rle8"):
        yield f"bmp-{kind}", "bmp", lambda kind=kind: bmp(rgb, kind), "colour"
    yield "gif-interlaced", "gif", lambda: saved(rgb.quantize(200), "GIF", interlace=1), "colour"
    yield "gif-clear", "gif", lambda: saved(alpha.convert("P"), "GIF", transparency=0), "loose"
    yield "jp2-alpha", "jp2", lambda: saved(alpha, "JPEG2000"), "alpha"
    yield "jp2-grey", "jp2", lambda: saved(scene(mode="L"), "JPEG2000"), "colour"
    yield "ico-old-kind", "ico", lambda: saved(alpha.resize((48, 48)), "ICO", bitmap_format="bmp", sizes=[(48, 48)]), "alpha"
    yield "tiff-adobe-rgb", "tif", lambda: saved(rgb, "TIFF", icc_profile=adobe), "colour"
    yield "svg", "svg", lambda: svg(), "size"
    yield "svg-30000-shapes", "svg", lambda: svg(30000), "size"
    yield "svg-3mb", "svg", lambda: svg(45000), "size"
    yield "svg-40-groups", "svg", lambda: svg(10, 40), "size"
    yield "svg-doctype", "svg", lambda: b'<?xml version="1.0"?><!DOCTYPE svg PUBLIC "-//W3C//DTD SVG 1.1//EN" "http://www.w3.org/Graphics/SVG/1.1/DTD/svg11.dtd">' + svg(), "size"
    yield "svg-style", "svg", lambda: svg(3, 0, "<style>rect{stroke:#000}</style>"), "size"


def png_of(picture):
    return saved(picture, "PNG")


def over_white(picture, clear):
    picture = picture.copy()
    picture.putalpha(clear)
    return picture


def flat(picture):
    if picture.mode in ("RGBA", "LA", "PA") or "transparency" in picture.info:
        picture = picture.convert("RGBA")
        base = Image.new("RGBA", picture.size, (255, 255, 255, 255))
        base.alpha_composite(picture)
        picture = base
    return picture.convert("RGB")


def shown(source, managed=True):
    """The first picture as a screen shows it: upright, in sRGB."""
    picture = Image.open(source)
    picture.load()
    profile, turn = picture.info.get("icc_profile"), picture.getexif().get(274, 1)
    if picture.mode in ("P", "1"):
        picture = picture.convert("RGBA" if "transparency" in picture.info else "RGB")
    if profile and managed:
        space = "L" if picture.mode in ("L", "LA") else "CMYK" if picture.mode == "CMYK" else "RGB"
        kept = picture.getchannel("A") if picture.mode in ("RGBA", "LA") else None
        picture = ImageCms.profileToProfile(picture.convert(space), ImageCms.ImageCmsProfile(io.BytesIO(profile)), SRGB, renderingIntent=1, outputMode="RGB")
        if kept:
            picture.putalpha(kept)
    steps = {2: [0], 3: [3], 4: [1], 5: [5], 6: [4], 7: [6], 8: [2]}.get(turn, [])
    for step in steps:
        picture = picture.transpose(Image.Transpose(step))
    return picture


def difference(a, b):
    a, b = (flat(p).resize((60, 40), Image.Resampling.BOX).tobytes() for p in (a, b))
    return sum(abs(x - y) for x, y in zip(a, b)) / len(a)


LARGE = ("jpeg-3mb", "jpeg-108", "jpeg-200", "jpeg-pano", "png-tall", "gif-3mb")


def check(engine, work, name, extension, make, how):
    source = work / f"{name}.{extension}"
    data = make()
    source.write_bytes(data)
    said = subprocess.run([engine, "inspect", str(source)], capture_output=True, text=True, encoding="utf-8")
    problems = [] if said.returncode == 0 else ["inspect: " + (said.stdout + said.stderr).strip()[:170]]
    for to in ("png", "jpg", "webp", "avif"):
        if name.startswith(LARGE[1:5]) and to in ("webp", "avif"):
            continue  # slow, and WebP itself ends at 16,383 pixels
        out = work / f"out-{name}-{to}"
        shutil.rmtree(out, ignore_errors=True)
        out.mkdir()
        # As the wheel does it, which has no settings to correct.
        ran = subprocess.run([engine, "convert", str(source), "--to", to, "--output-dir", str(out), "--colour-policy", "srgb"], capture_output=True, text=True, encoding="utf-8")
        files = [f for f in out.iterdir() if not f.name.startswith(".")]
        if ran.returncode or len(files) != 1:
            problems.append(f"{to}: {(ran.stdout + ran.stderr).strip()[:170]}")
            continue
        made = shown(files[0])
        if how == "size":
            continue
        # Kinds Pillow can't read come with the picture they stand for.
        kind, truth = how if isinstance(how, tuple) else (how, data)
        want = scene() if how == "rgb16" else shown(io.BytesIO(truth), how != "plain")
        if made.size != want.size:
            problems.append(f"{to}: {made.size} instead of {want.size}")
        elif (off := difference(made, want)) > {"loose": 30, "alpha": 4}.get(kind, 3):
            problems.append(f"{to}: colours are off by {off:.1f} of 255")
    return name, len(data), problems


def main():
    cli = argparse.ArgumentParser()
    cli.add_argument("engine")
    cli.add_argument("--work", type=pathlib.Path)
    cli.add_argument("--only", default="")
    cli.add_argument("--jobs", type=int, default=4)
    cli.add_argument("--small", action="store_true", help="leave out the pictures that need gigabytes")
    args = cli.parse_args()
    work = args.work or pathlib.Path(tempfile.mkdtemp(prefix="filewirl-pictures-"))
    work.mkdir(parents=True, exist_ok=True)
    chosen = [v for v in variants() if args.only in v[0]]
    heavy = [v for v in chosen if v[0].startswith(LARGE)]
    if args.small:
        chosen = [v for v in chosen if v not in heavy]
        heavy = []
    results = []
    # Large ones one at a time: each may need gigabytes.
    for some, workers in (([v for v in chosen if v not in heavy], args.jobs), (heavy, 1)):
        with concurrent.futures.ThreadPoolExecutor(workers) as pool:
            for name, size, problems in pool.map(lambda v: check(args.engine, work, *v), some):
                results.append(not problems)
                print(("FAIL " if problems else "ok   ") + f"{name} ({size / 1e6:.2f} MB)", *problems, sep="\n       ", flush=True)
    passed, failed = results.count(True), results.count(False)
    print(f"{passed} of {passed + failed} pictures passed")
    return bool(failed)


if __name__ == "__main__":
    sys.exit(main())
