
import pathlib, subprocess, sys, tempfile
text = open("scripts/check-video-colours.py").read()
sys.argv = ["x", "none", "--only", "nothing"]
exec(text[:text.index("def check(item)")])
MEDIA = sys.argv[0] and str(pathlib.Path("e/filewirl-media").resolve())
d = pathlib.Path(tempfile.mkdtemp())
src = d / "s.webm"; film(src, "libvpx-vp9", (1280, 720), "bt709")
direct = d / "direct.mp4"; film(direct, "libx264", (1280, 720), "bt709")
def lab(p="bt709", t="bt709"): return f":in_primaries={p}:out_primaries={p}:in_transfer={t}:out_transfer={t}"
S = "scale=out_color_matrix=bt709:out_range="
W = ["-movflags", "+write_colr"]
V = {"h264-direct": None,
  "now": (S + "pc" + lab() + ",format=yuvj420p", W, "mjpeg"),
  "nolabel": (S + "pc,format=yuvj420p", [], "mjpeg"),
  "label-no-colr": (S + "pc" + lab() + ",format=yuvj420p", ["-movflags", "-write_colr"], "mjpeg"),
  "srgb-curve": (S + "pc" + lab(t="iec61966-2-1") + ",format=yuvj420p", W, "mjpeg"),
  "601": ("scale=out_color_matrix=bt601:out_range=pc:in_primaries=smpte170m:out_primaries=smpte170m:in_transfer=smpte170m:out_transfer=smpte170m,format=yuvj420p", W, "mjpeg"),
  "tv": (S + "tv" + lab() + ",format=yuv420p,scale=in_range=pc:out_range=pc,format=yuvj420p", W, "mjpeg"),
  "raw-uyvy": (S + "tv" + lab() + ",format=uyvy422", W, "rawvideo"),
  "png": ("format=rgb24", [], "png"),
}
for name, v in V.items():
    movie = direct if v is None else d / f"{name}.mov"
    if v:
        r = subprocess.run([MEDIA, "-v", "error", "-y", "-i", str(src), "-vf", v[0], "-c:v", v[2], *(["-q:v", "3"] if v[2] == "mjpeg" else []), "-f", "mov", *v[1], str(movie)], capture_output=True, text=True)
        if r.returncode: print("==", name, "not made", r.stderr[-150:]); continue
    print("==", name)
    for preset in ["PresetAppleProRes422LPCM", "Preset1920x1080", "PresetHEVC1920x1080"]:
        out = d / "o.mov"; out.unlink(missing_ok=True)
        r = subprocess.run(["avconvert", "--source", movie, "--preset", preset, "--output", out, "--replace"], capture_output=True, text=True)
        try:
            kind, found = patches(out)
            with av.open(str(out)) as c: f = next(c.decode(video=0)); cc = c.streams.video[0].codec_context
        except Exception as e: print("  ", preset, "failed", str(e)[:60], r.stderr[-120:]); continue
        print("  ", preset, kind, "primaries", int(cc.color_primaries), "curve", int(cc.color_trc), "off %.0f" % distance(found), [[round(float(c)) for c in found[i]] for i in (0, 3, 7, 8, 9)])
