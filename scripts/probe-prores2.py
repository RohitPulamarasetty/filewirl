import pathlib, subprocess, sys, tempfile
text = open("scripts/check-video-colours.py").read()
sys.argv = ["x", "none", "--only", "nothing"]
exec(text[:text.index("def check(item)")])
import shutil; MEDIA = shutil.which("ffmpeg")
d = pathlib.Path(tempfile.mkdtemp())
src = d / "s.webm"; film(src, "libvpx-vp9", (1280, 720), "bt709")
full = d / "full-direct.mp4"; film(full, "libx264", (1280, 720), "bt709", True)
L = ":in_primaries=bt709:out_primaries=bt709:in_transfer=bt709:out_transfer=bt709"
P = "scale=out_color_matrix=bt709:out_range=pc" + L + ",format=yuvj420p"
def go(name, movie, presets=("PresetAppleProRes422LPCM", "Preset1920x1080", "PresetHEVC1920x1080")):
    print("==", name)
    for preset in presets:
        out = d / "o.mov"; out.unlink(missing_ok=True)
        r = subprocess.run(["avconvert", "--source", movie, "--preset", preset, "--output", out, "--replace"], capture_output=True, text=True)
        try: kind, found = patches(out)
        except Exception as e: print("  ", preset, "failed", str(e)[:60], r.stderr[-120:]); continue
        print("  ", preset, kind, "off %.0f" % distance(found), [[round(float(c)) for c in found[i]] for i in (0, 3, 7, 8, 9)])
go("full-direct", full)
for name, chain in {
  "now": P,
  "rgb-scaled": "scale=out_range=pc,format=gbrp,lutrgb=r=val*219/255:g=val*219/255:b=val*219/255," + P,
  "mixer": "format=gbrp,colorchannelmixer=rr=0.8588:gg=0.8588:bb=0.8588," + P,
  "levels": "format=gbrp,colorlevels=romax=0.8588:gomax=0.8588:bomax=0.8588," + P,
  "tv": "scale=out_color_matrix=bt709:out_range=tv" + L + ",format=yuv420p,scale=in_range=pc:out_range=pc,format=yuvj420p",
  "lutyuv": P + ",lutyuv=y=val*219/255:u=128+(val-128)*219/255:v=128+(val-128)*219/255",
}.items():
    m = d / f"{name}.mov"
    r = subprocess.run([MEDIA, "-v", "error", "-y", "-i", str(src), "-vf", chain, "-c:v", "mjpeg", "-q:v", "3", "-f", "mov", "-movflags", "+write_colr", str(m)], capture_output=True, text=True)
    if r.returncode: print("==", name, "not made", r.stderr.strip()[-120:]); continue
    go(name, m, ("PresetAppleProRes422LPCM", "Preset1920x1080"))
