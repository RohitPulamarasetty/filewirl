#!/usr/bin/env python3
"""Independent audit of Filewirl's audio and video formats, codecs and settings.

Generates test media with PyAV, runs the real `filewirl tool ...` command on
it, and judges every output with PyAV (an FFmpeg build that is not Filewirl's
engine). Nothing here uses Filewirl's own readers.

Usage (the engine must sit beside the filewirl binary, as in a release):
    scripts/audit-media.py --filewirl DIR/filewirl --work DIR [--ffmpeg-dir DIR2] SECTION...
Sections: audio-decode audio-encode audio-settings audio-resample audio-tools
          video-decode video-encode video-settings video-tools
--ffmpeg-dir puts a folder on the PATH Filewirl sees, to test the route that
uses an FFmpeg installed on the computer.
Results go to WORK/results-<section>.json.
"""
import argparse
import json
import os
import shutil
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from media_audit_lib import (  # noqa: E402
    audio_signal, decode_audio, decode_video, jdump, probe, psnr, rms_db, run, snr_db,
    video_quality, write_audio, write_av,
)

import numpy as np  # noqa: E402

RATE = 44100
SECONDS = 5.0
RESULTS = {}
CTX = {}


def log(section, row):
    RESULTS.setdefault(section, []).append(row)
    print(section, json.dumps(row, default=str), flush=True)


class Filewirl:
    def __init__(self, binary, work, ffmpeg_dir=None):
        self.bin = str(binary)
        self.work = Path(work)
        self.path = "/usr/bin:/bin" + (f":{ffmpeg_dir}" if ffmpeg_dir else "")
        self.n = 0

    def tool(self, tool, inputs, to=None, options=None):
        self.n += 1
        out = self.work / "out" / f"{self.n:04d}-{tool}"
        shutil.rmtree(out, ignore_errors=True)
        out.mkdir(parents=True)
        cmd = [self.bin, "tool", tool, *map(str, inputs), "--output-dir", str(out),
               "--options", json.dumps(options or {})]
        if to:
            cmd += ["--to", to]
        env = {"PATH": self.path, "HOME": str(self.work / "home"), "TMPDIR": str(self.work / "tmp")}
        (self.work / "home").mkdir(exist_ok=True)
        (self.work / "tmp").mkdir(exist_ok=True)
        import time
        t0 = time.time()
        rc, so, se = run(cmd, env)
        res = {"ok": False, "seconds": round(time.time() - t0, 1), "outputs": [], "notices": [], "error": None}
        for line in reversed((so + "\n" + se).splitlines()):
            line = line.strip()
            if line.startswith("{"):
                try:
                    j = json.loads(line)
                except ValueError:
                    continue
                if j.get("event") == "completed":
                    r = j["result"]
                    res.update(ok=True, outputs=[o["path"] for o in r["outputs"]],
                               notices=r.get("notices", []))
                else:
                    res["error"] = f'{j.get("error")}: {j.get("message")}'
                break
        if not res["ok"] and not res["error"]:
            res["error"] = f"exit {rc}: {(so + se)[-300:]}"
        return res


def tidy(x):
    return round(x, 2) if isinstance(x, float) else x


# ---------------------------------------------------------------- audio sources


def audio_sources(work):
    s = Path(work) / "src"
    s.mkdir(parents=True, exist_ok=True)
    sig = audio_signal(RATE, 2, SECONDS)
    sig48 = audio_signal(48000, 2, SECONDS)
    CTX["sig"], CTX["sig48"] = sig, sig48
    spec = [
        # name, codec, container, rate, bitrate
        ("wav16.wav", "pcm_s16le", "wav", RATE, None),
        ("wav24.wav", "pcm_s24le", "wav", RATE, None),
        ("flac.flac", "flac", "flac", RATE, None),
        ("mp3.mp3", "libmp3lame", "mp3", RATE, 192000),
        ("vorbis-ffmpegenc.ogg", "vorbis", "ogg", RATE, 160000),
        ("opus.opus", "libopus", "opus", 48000, 128000),
        ("aac.m4a", "aac", "ipod", RATE, 192000),
        ("alac.m4a", "alac", "ipod", RATE, None),
        ("aac.aac", "aac", "adts", RATE, 192000),
        ("pcm.aiff", "pcm_s16be", "aiff", RATE, None),
        ("pcm.caf", "pcm_s16le", "caf", RATE, None),
    ]
    out = {}
    # Ogg Vorbis from the reference encoder (libvorbis, through libsndfile).
    import soundfile
    soundfile.write(str(s / "vorbis.ogg"), sig.T, RATE, format="OGG", subtype="VORBIS")
    out["vorbis.ogg"] = s / "vorbis.ogg"
    for name, codec, fmt, rate, br in spec:
        try:
            write_audio(s / name, sig48 if rate == 48000 else sig, rate, codec, fmt, br)
            out[name] = s / name
        except Exception as e:  # a generator that cannot make this file
            log("generator", {"file": name, "error": str(e)[:120]})
    return out


def audio_decode(fw, work):
    """Each readable audio format into WAV; compared with PyAV's own decode."""
    srcs = audio_sources(work)
    video_srcs = av_sources(work, small=True)
    for name, path in {**srcs, **{k: v for k, v in video_srcs.items() if k not in ("v_nosound.mp4",)}}.items():
        if name.startswith("v_") and path.suffix[1:] not in ("mp4", "mov", "m4v", "mkv", "webm"):
            continue
        ref, rate = decode_audio(path)
        info = probe(path)
        res = fw.tool("audio-convert", [path], "wav")
        row = {"source": name, "source_codec": [s["codec"] for s in info["streams"] if s["type"] == "audio"],
               "ok": res["ok"], "error": res["error"], "route_seconds": res["seconds"]}
        if res["ok"]:
            o = probe(res["outputs"][0])
            a = next(s for s in o["streams"] if s["type"] == "audio")
            test, _ = decode_audio(res["outputs"][0], rate=rate)
            row.update(out_codec=a["codec"], out_rate=a["rate"], out_channels=a["channels"],
                       duration_src=tidy(info["duration"]), duration_out=tidy(o["duration"]),
                       snr_vs_pyav_decode_db=tidy(snr_db(ref, test)),
                       snr_vs_original_db=None if name.startswith("v_") else tidy(snr_db(CTX["sig48"] if rate == 48000 else CTX["sig"], test)))
        log("audio-decode", row)


def audio_encode(fw, work):
    """16-bit WAV into every audio output; each output decoded by PyAV."""
    srcs = audio_sources(work)
    wav = srcs["wav16.wav"]
    ref, _ = decode_audio(wav)
    for to in ["wav", "flac", "mp3", "opus", "m4a", "alac", "aac", "aiff", "caf"]:
        res = fw.tool("audio-convert", [wav], to)
        row = {"target": to, "ok": res["ok"], "error": res["error"]}
        if res["ok"]:
            f = res["outputs"][0]
            o = probe(f)
            a = next(s for s in o["streams"] if s["type"] == "audio")
            test, _ = decode_audio(f, rate=RATE)
            br = o["bytes"] * 8 / o["duration"] / 1000
            row.update(file=Path(f).name, container=o["container"], codec=a["codec"], rate=a["rate"],
                       channels=a["channels"], duration=tidy(o["duration"]), kbps_measured=tidy(br),
                       streams=len(o["streams"]), snr_db=tidy(snr_db(ref, test)), notices=res["notices"])
        log("audio-encode", row)


# ---------------------------------------------------------------- audio settings


def settings_row(label, setting, res, ref=None, **extra):
    row = {"setting": label, "value": setting, "ok": res["ok"], "error": res["error"]}
    if res["ok"]:
        f = res["outputs"][0]
        o = probe(f)
        a = next((s for s in o["streams"] if s["type"] == "audio"), {})
        row.update(codec=a.get("codec"), rate=a.get("rate"), channels=a.get("channels"),
                   duration=tidy(o["duration"]), kbps=tidy(o["bytes"] * 8 / o["duration"] / 1000) if o["duration"] else None,
                   bytes=o["bytes"], notices=res["notices"])
    row.update(extra)
    return row


def audio_settings(fw, work):
    srcs = audio_sources(work)
    wav, flac = srcs["wav16.wav"], srcs["flac.flac"]
    ref, _ = decode_audio(wav)
    for to, rates in (("mp3", [64, 128, 192, 320]), ("opus", [32, 64, 128, 256]), ("m4a", [32, 64, 128, 192, 256])):
        for b in rates:
            res = fw.tool("audio-convert", [wav], to, {"bitrate": b})
            extra = {}
            if res["ok"]:
                t, _ = decode_audio(res["outputs"][0], rate=RATE)
                extra["snr_db"] = tidy(snr_db(ref, t))
            log("audio-settings", settings_row(f"bitrate:{to}", b, res, **extra))
    for sr in (8000, 22050, 48000, 96000):
        res = fw.tool("audio-convert", [wav], "wav", {"sample_rate": sr})
        extra = {}
        if res["ok"]:
            t, _ = decode_audio(res["outputs"][0], rate=sr)
            r2, _ = decode_audio(wav, rate=sr)
            extra["snr_vs_resampled_db"] = tidy(snr_db(r2[:, :], t))
        log("audio-settings", settings_row("sample_rate", sr, res, **extra))
    for sr in (22050, 48000, 96000):
        res = fw.tool("audio-convert", [wav], "m4a", {"sample_rate": sr})
        log("audio-settings", settings_row("sample_rate:m4a", sr, res))
    for ch in (1, 2):
        res = fw.tool("audio-convert", [wav], "wav", {"channels": ch})
        log("audio-settings", settings_row("channels", ch, res))
    mono = Path(work) / "src" / "mono.wav"
    write_audio(mono, audio_signal(RATE, 1, 3), RATE, "pcm_s16le", "wav")
    res = fw.tool("audio-convert", [mono], "wav", {"channels": 2})
    log("audio-settings", settings_row("channels(mono source)", 2, res))
    for start, end in ((1.0, 3.0), (2.0, None), (None, 1.5), (4.9, 9.0), (6.0, None)):
        res = fw.tool("audio-convert", [wav], "wav", {k: v for k, v in (("start", start), ("end", end)) if v is not None})
        extra = {}
        if res["ok"]:
            t, r = decode_audio(res["outputs"][0])
            s0 = int((start or 0) * RATE)
            e0 = int((end or SECONDS) * RATE)
            extra["snr_vs_expected_slice_db"] = tidy(snr_db(ref[:, s0:e0], t)) if e0 - s0 > 1000 else None
        log("audio-settings", settings_row("trim", f"{start}-{end}", res, **extra))
    base = rms_db(ref)
    for g in (-12.0, 6.0):
        res = fw.tool("audio-convert", [wav], "wav", {"gain_db": g})
        extra = {}
        if res["ok"]:
            t, _ = decode_audio(res["outputs"][0])
            extra["rms_change_db"] = tidy(rms_db(t) - base)
        log("audio-settings", settings_row("gain_db", g, res, **extra))
    res = fw.tool("audio-convert", [wav], "wav", {"normalize": True})
    extra = {}
    if res["ok"]:
        t, _ = decode_audio(res["outputs"][0])
        extra["peak_dbfs"] = tidy(20 * np.log10(np.abs(t).max()))
        extra["source_peak_dbfs"] = tidy(20 * np.log10(np.abs(ref).max()))
    log("audio-settings", settings_row("normalize", True, res, **extra))
    res = fw.tool("audio-convert", [wav], "wav", {"fade_in": 1.0, "fade_out": 1.0})
    extra = {}
    if res["ok"]:
        t, _ = decode_audio(res["outputs"][0])
        n = RATE // 10
        extra["first_0.1s_rms_vs_source_db"] = tidy(rms_db(t[:, :n]) - rms_db(ref[:, :n]))
        extra["mid_rms_vs_source_db"] = tidy(rms_db(t[:, 2 * RATE:3 * RATE]) - rms_db(ref[:, 2 * RATE:3 * RATE]))
        extra["last_0.1s_rms_vs_source_db"] = tidy(rms_db(t[:, -n:]) - rms_db(ref[:, -n:]))
    log("audio-settings", settings_row("fade", "1s in, 1s out", res, **extra))
    for sp in (0.5, 2.0, 3.0):
        res = fw.tool("audio-convert", [wav], "wav", {"speed": sp})
        log("audio-settings", settings_row("speed", sp, res, expected_duration=tidy(SECONDS / sp)))
    # Silence: 1 s tone, 2 s silence, 1 s tone
    gap = Path(work) / "src" / "gap.wav"
    sg = audio_signal(RATE, 2, 4.0)
    sg[:, RATE:3 * RATE] = 0
    write_audio(gap, sg, RATE, "pcm_s16le", "wav")
    res = fw.tool("audio-convert", [gap], "wav", {"remove_silence": True, "silence_seconds": 0.5, "silence_db": -50})
    log("audio-settings", settings_row("remove_silence", "2 s gap in 4 s", res))
    # 24-bit kept?
    res = fw.tool("audio-convert", [srcs["wav24.wav"]], "wav")
    o = probe(res["outputs"][0]) if res["ok"] else None
    log("audio-settings", settings_row("bit depth kept", "24-bit wav", res,
                                       bytes_per_second=tidy(o["bytes"] / o["duration"]) if o else None))
    for bad in ({"bitrate": 5}, {"sample_rate": 5}, {"speed": 9}, {"gain_db": 99}, {"channels": 5}, {"start": -1}, {"start": 3, "end": 1}):
        res = fw.tool("audio-convert", [wav], "mp3" if "bitrate" in bad else "wav", bad)
        log("audio-settings", {"setting": "invalid value", "value": bad, "ok": res["ok"], "error": res["error"]})


def audio_resample(fw, work):
    """Sample-rate change judged on pure tones: fitted amplitude and what is left over."""
    for f in (440, 1000, 8000, 15000):
        for out in (22050, 48000, 96000, 8000):
            if f >= out / 2 * 0.9:
                continue
            t = np.arange(int(RATE * 3)) / RATE
            tone = (0.5 * np.sin(2 * np.pi * f * t)).astype(np.float32)
            src = Path(work) / "src" / f"tone{f}.wav"
            write_audio(src, np.stack([tone, tone]), RATE, "pcm_s16le", "wav")
            res = fw.tool("audio-convert", [src], "wav", {"sample_rate": out})
            row = {"tone_hz": f, "to_rate": out, "ok": res["ok"], "error": res["error"]}
            if res["ok"]:
                y, _ = decode_audio(res["outputs"][0])
                y = y[0].astype(np.float64)
                n = np.arange(len(y))
                core = slice(2000, len(y) - 2000)
                basis = np.stack([np.sin(2 * np.pi * f * n / out), np.cos(2 * np.pi * f * n / out)], 1)[core]
                c = np.linalg.lstsq(basis, y[core], rcond=None)[0]
                fit = basis @ c
                row.update(amplitude=round(float(np.hypot(*c)), 4),
                           residual_db=tidy(float(10 * np.log10(np.mean((y[core] - fit) ** 2) / np.mean(fit**2)))),
                           seconds=tidy(len(y) / out))
            log("audio-resample", row)


def audio_tools(fw, work):
    srcs = audio_sources(work)
    a, b = srcs["wav16.wav"], srcs["flac.flac"]
    res = fw.tool("audio-merge", [a, b], "wav")
    row = {"tool": "audio-merge", "ok": res["ok"], "error": res["error"]}
    if res["ok"]:
        o = probe(res["outputs"][0])
        row.update(duration=tidy(o["duration"]), expected=2 * SECONDS)
    log("audio-tools", row)
    res = fw.tool("audio-merge", [a, srcs["mp3.mp3"]], "mp3", {"bitrate": 128})
    row = {"tool": "audio-merge wav+mp3 -> mp3@128", "ok": res["ok"], "error": res["error"]}
    if res["ok"]:
        o = probe(res["outputs"][0])
        row.update(duration=tidy(o["duration"]), codec=o["streams"][0]["codec"],
                   kbps=tidy(o["bytes"] * 8 / o["duration"] / 1000))
    log("audio-tools", row)
    res = fw.tool("audio-split", [a], "wav", {"segment": 2.0})
    row = {"tool": "audio-split", "ok": res["ok"], "error": res["error"]}
    if res["ok"]:
        parts = sorted(Path(res["outputs"][0]).glob("*"))
        row.update(parts=len(parts), durations=[tidy(probe(p)["duration"]) for p in parts])
    log("audio-tools", row)
    for name in ("mp3.mp3", "aac.m4a", "flac.flac", "vorbis.ogg", "opus.opus"):
        res = fw.tool("audio-tags", [srcs[name]], None, {"tags": {"title": "Audit title", "artist": "Audit artist"}})
        row = {"tool": "audio-tags", "source": name, "ok": res["ok"], "error": res["error"]}
        if res["ok"]:
            import av
            with av.open(res["outputs"][0]) as c:
                meta = dict(c.metadata)
                for st in c.streams:
                    meta.update(st.metadata)
                row["tags_read_by_pyav"] = {k.lower(): v for k, v in meta.items() if k.lower() in ("title", "artist")}
            row["audio_unchanged_snr_db"] = tidy(snr_db(decode_audio(srcs[name])[0], decode_audio(res["outputs"][0])[0]))
        log("audio-tools", row)


# ---------------------------------------------------------------- video sources


def av_sources(work, small=False):
    """Pictures with sound in each container and codec Filewirl says it reads."""
    w, h = (640, 360) if small else (1280, 720)
    d = Path(work) / ("src-small" if small else "src-large")
    d.mkdir(parents=True, exist_ok=True)
    secs, fps = (3, 30) if small else (3, 30)
    spec = [
        # name, video codec, audio codec, container, video options
        ("v_h264.mp4", "libx264", "aac", "mp4", {"crf": "18", "preset": "fast"}),
        ("v_hevc.mp4", "libx265", "aac", "mp4", {"crf": "20", "preset": "fast", "x265-params": "log-level=none"}),
        ("v_h264.mov", "libx264", "aac", "mov", {"crf": "18", "preset": "fast"}),
        ("v_h264.m4v", "libx264", "aac", "ipod", {"crf": "18", "preset": "fast"}),
        ("v_h264.3gp", "libx264", "aac", "3gp", {"crf": "18", "preset": "fast"}),
        ("v_mpeg4.mp4", "mpeg4", "aac", "mp4", {"qmin": "3", "qmax": "3"}),
        ("v_prores.mov", "prores_ks", "pcm_s16le", "mov", {}),
        ("v_vp9.webm", "libvpx-vp9", "libopus", "webm", {"crf": "24", "b": "0", "deadline": "realtime", "cpu-used": "8"}),
        ("v_vp8.webm", "libvpx", "libopus", "webm", {"crf": "10", "b": "2M", "deadline": "realtime", "cpu-used": "8"}),
        ("v_vp9.mkv", "libvpx-vp9", "libopus", "matroska", {"crf": "24", "b": "0", "deadline": "realtime", "cpu-used": "8"}),
        ("v_h264.mkv", "libx264", "aac", "matroska", {"crf": "18", "preset": "fast"}),
        ("v_mjpeg.avi", "mjpeg", "libmp3lame", "avi", {}),
        ("v_mpeg4.avi", "mpeg4", "libmp3lame", "avi", {"qmin": "3", "qmax": "3"}),
        ("v_vp9.mp4", "libvpx-vp9", "libopus", "mp4", {"crf": "24", "b": "0", "deadline": "realtime", "cpu-used": "8"}),
        ("v_nosound.mp4", "libx264", None, "mp4", {"crf": "18", "preset": "fast"}),
    ]
    out = {}
    for name, cv, ca, fmt, opts in spec:
        path = d / name
        if not path.exists():
            try:
                pix = {"prores_ks": "yuv422p10le", "mjpeg": "yuvj420p"}.get(cv, "yuv420p")
                rate = 48000 if ca == "libopus" else RATE
                write_av(path, cv, ca, w, h, fps, secs, fmt, rate=rate, v_opts=opts, pix_fmt=pix)
            except Exception as e:
                log("generator", {"file": name, "error": str(e)[:150]})
                continue
        out[name] = path
    return out


def pick_frames(frames_ref, test, tol=1):
    """Match each test picture to the nearest-looking reference one within tol."""
    best = []
    for i, t in enumerate(test):
        cands = [psnr(frames_ref[j], t) for j in range(max(0, i - tol), min(len(frames_ref), i + tol + 1))]
        best.append(max(cands))
    return best


def video_decode(fw, work):
    srcs = av_sources(work, small=True)
    for name, path in srcs.items():
        info = probe(path)
        v = next(s for s in info["streams"] if s["type"] == "video")
        a = next((s for s in info["streams"] if s["type"] == "audio"), {})
        base = {"source": name, "video": v["codec"], "audio": a.get("codec"),
                "size": f'{v["width"]}x{v["height"]}', "duration": tidy(info["duration"])}
        ref = decode_video(path)
        # Route A: lossless pictures, one in ten (an exact decoder gives the source's own pixels).
        res = fw.tool("video-frames", [path], "png", {"fps": 3})
        row = {**base, "route": "video-frames png (lossless sink)", "ok": res["ok"], "error": res["error"]}
        if res["ok"]:
            import av
            files = sorted(Path(res["outputs"][0]).glob("*.png"))
            imgs = []
            for f in files:
                with av.open(str(f)) as c:
                    imgs.append(next(c.decode(video=0)).to_ndarray(format="rgb24"))
            # The fps filter picks frames near each tick; match within +-5 source frames.
            best = []
            for k, im in enumerate(imgs):
                lo, hi = max(0, k * 10 - 5), min(len(ref), k * 10 + 6)
                best.append(max(psnr(ref[j], im) for j in range(lo, hi)) if hi > lo else 0)
            row.update(frames=len(imgs), min_psnr_db=tidy(min(best)), mean_psnr_db=tidy(float(np.mean(best))))
        log("video-decode", row)
        # Route B: through Convert video to MP4 (Apple's converter on a Mac) at the best preset.
        if path.suffix[1:] in ("mp4", "mov", "m4v", "3gp") and v["codec"] in ("h264", "hevc", "mpeg4", "prores"):
            res = fw.tool("video-convert", [path], "mp4", {"preset": "best"})
            row = {**base, "route": "video-convert mp4 preset best", "ok": res["ok"], "error": res["error"]}
            if res["ok"]:
                o = probe(res["outputs"][0])
                ov = next(s for s in o["streams"] if s["type"] == "video")
                oa = next((s for s in o["streams"] if s["type"] == "audio"), {})
                test = decode_video(res["outputs"][0], size=None)
                row.update(out_video=ov["codec"], out_audio=oa.get("codec"), out_size=f'{ov["width"]}x{ov["height"]}',
                           out_duration=tidy(o["duration"]), kbps=tidy(o["bytes"] * 8 / o["duration"] / 1000),
                           source_kbps=tidy(info["bytes"] * 8 / info["duration"] / 1000), **video_quality(ref, test) if len(test[0]) == len(ref[0]) else {})
            log("video-decode", row)


def video_encode(fw, work):
    large = av_sources(work, small=False)
    vp9, h264 = large["v_vp9.webm"], large["v_h264.mp4"]
    ref_vp9 = decode_video(vp9)
    ref_h264 = decode_video(h264)
    cases = [
        ("webm from VP9 source", vp9, "webm", {}, ref_vp9),
        ("mkv from VP9 source", vp9, "mkv", {}, ref_vp9),
        ("gif from VP9 source", vp9, "gif", {}, ref_vp9),
        ("mp4 from VP9 source", vp9, "mp4", {}, ref_vp9),
        ("mov from VP9 source", vp9, "mov", {}, ref_vp9),
        ("m4v from VP9 source", vp9, "m4v", {}, ref_vp9),
        ("mp4 from H.264 source", h264, "mp4", {}, ref_h264),
        ("mov from H.264 source", large["v_h264.mov"], "mov", {}, ref_h264),
        ("m4v from H.264 source", large["v_h264.m4v"], "m4v", {}, ref_h264),
        ("mkv from H.264 source", h264, "mkv", {}, ref_h264),
        ("webm from H.264 source", h264, "webm", {}, ref_h264),
        ("mp4 hevc-1080p preset (H.264 source)", h264, "mp4", {"preset": "hevc-1080p"}, ref_h264),
        ("mov prores preset (H.264 source)", large["v_h264.mov"], "mov", {"preset": "prores"}, ref_h264),
        ("mp4 from HEVC source", large["v_hevc.mp4"], "mp4", {}, ref_h264),
    ]
    for label, src, to, opts, ref in cases:
        res = fw.tool("video-convert", [src], to, opts)
        row = {"case": label, "ok": res["ok"], "error": res["error"], "seconds": res["seconds"]}
        if res["ok"]:
            f = res["outputs"][0]
            o = probe(f)
            ov = next(s for s in o["streams"] if s["type"] == "video")
            oa = next((s for s in o["streams"] if s["type"] == "audio"), {})
            q = {}
            test = decode_video(f)
            if test and test[0].shape == ref[0].shape:
                q = video_quality(ref, test)
            row.update(container=o["container"], video=ov["codec"], audio=oa.get("codec"), size=f'{ov["width"]}x{ov["height"]}',
                       fps=tidy(ov.get("fps") or 0), duration=tidy(o["duration"]), streams=len(o["streams"]),
                       kbps=tidy(o["bytes"] * 8 / o["duration"] / 1000), bytes=o["bytes"], notices=res["notices"], **q)
        log("video-encode", row)


def video_settings(fw, work):
    large = av_sources(work, small=False)
    vp9 = large["v_vp9.webm"]
    ref = decode_video(vp9)
    sound = decode_audio(vp9, rate=48000)[0]

    def go(label, value, src, to, opts, ref_frames=None, xform=None, window=None):
        res = fw.tool("video-convert", [src], to, opts)
        row = {"setting": label, "value": value, "to": to, "ok": res["ok"], "error": res["error"]}
        if res["ok"]:
            f = res["outputs"][0]
            o = probe(f)
            ov = next(s for s in o["streams"] if s["type"] == "video")
            streams = [s["type"] for s in o["streams"]]
            row.update(video=ov["codec"], size=f'{ov["width"]}x{ov["height"]}', fps=tidy(ov.get("fps") or 0),
                       duration=tidy(o["duration"]), streams=streams, bytes=o["bytes"],
                       kbps=tidy(o["bytes"] * 8 / o["duration"] / 1000), notices=res["notices"])
            test = decode_video(f)
            rf = ref_frames if ref_frames is not None else ref
            if window:
                rf = rf[window[0]:window[1]]
            if xform:
                rf = [xform(f) for f in rf]
                row["compared_with"] = "reference with the change applied by numpy"
            if test and test[0].shape == rf[0].shape:
                row.update(video_quality(rf, test))
            row["frames"] = len(test)
        log("video-settings", row)
        return res

    for q in ("smaller", "balanced", "high"):
        go("quality", q, vp9, "webm", {"quality": q})
    for b in (300, 1000, 3000, 8000):
        go("video_bitrate", b, vp9, "webm", {"video_bitrate": b})
    for p in ("small", "480p", "540p", "720p", "1080p", "2160p", "best", "medium"):
        go("preset", p, vp9, "webm", {"preset": p})
    for fps in (5, 15, 24, 60):
        go("fps", fps, vp9, "webm", {"fps": fps})
    go("crop", "top 20 right 40 bottom 60 left 80", vp9, "webm", {"crop": [20, 40, 60, 80]},
       xform=lambda f: f[20:-60, 80:-40])
    for r, k in ((90, -1), (180, 2), (270, 1)):
        go("rotate", r, vp9, "webm", {"rotate": r}, xform=lambda f, k=k: np.ascontiguousarray(np.rot90(f, k)))
    go("flip", "horizontal", vp9, "webm", {"flip": "horizontal"}, xform=lambda f: np.ascontiguousarray(f[:, ::-1]))
    go("flip", "vertical", vp9, "webm", {"flip": "vertical"}, xform=lambda f: np.ascontiguousarray(f[::-1]))
    for asp in ("1:1", "9:16", "21:9"):
        for fit in ("crop", "pad"):
            xf = None
            if asp == "1:1" and fit == "crop":
                xf = lambda f: f[:, 280:1000]
            go("aspect", f"{asp} {fit}", vp9, "webm", {"aspect": asp, "fit": fit}, xform=xf)
    go("trim", "1.0-2.0", vp9, "webm", {"start": 1.0, "end": 2.0}, window=(30, 60))
    go("trim", "start 2.5", vp9, "webm", {"start": 2.5}, window=(75, 90))
    go("trim", "start past end (9)", vp9, "webm", {"start": 9})
    go("mute", True, vp9, "webm", {"mute": True})
    go("mp4 settings: quality", "smaller", large["v_h264.mp4"], "mp4", {"quality": "smaller"}, ref_frames=decode_video(large["v_h264.mp4"]))
    for p in ("480p", "720p", "1080p", "small", "medium", "best"):
        go("mp4 preset", p, large["v_h264.mp4"], "mp4", {"preset": p}, ref_frames=decode_video(large["v_h264.mp4"]))
    go("mp4 trim", "1.0-2.0", large["v_h264.mp4"], "mp4", {"start": 1.0, "end": 2.0}, ref_frames=decode_video(large["v_h264.mp4"]), window=(30, 60))
    for bad in ({"start": -1.0}, {"start": 2.0, "end": 1.0}):
        go("invalid trim", bad, large["v_h264.mp4"], "mp4", bad)
    go("mp4 fps", 15, large["v_h264.mp4"], "mp4", {"fps": 15}, ref_frames=decode_video(large["v_h264.mp4"]))
    go("mp4 video_bitrate", 1000, large["v_h264.mp4"], "mp4", {"video_bitrate": 1000}, ref_frames=decode_video(large["v_h264.mp4"]))
    go("mp4 mute", True, large["v_h264.mp4"], "mp4", {"mute": True}, ref_frames=decode_video(large["v_h264.mp4"]))
    go("mp4 crop", [20, 40, 60, 80], large["v_h264.mp4"], "mp4", {"crop": [20, 40, 60, 80]}, ref_frames=decode_video(large["v_h264.mp4"]))
    go("mp4 rotate", 90, large["v_h264.mp4"], "mp4", {"rotate": 90}, ref_frames=decode_video(large["v_h264.mp4"]))
    for bad in ({"fps": 0}, {"fps": 500}, {"rotate": 45}, {"flip": "diagonal"}, {"crop": [1, 2]}, {"preset": "8k"}, {"quality": "ultra"},
                {"video_bitrate": 5}, {"aspect": "7:3"}, {"start": -1.0}):
        go("invalid value", bad, vp9, "webm", bad)


def video_tools(fw, work):
    large = av_sources(work, small=False)
    vp9 = large["v_vp9.webm"]
    res = fw.tool("video-split", [vp9], "webm", {"segment": 1.0})
    row = {"tool": "video-split webm 1 s parts", "ok": res["ok"], "error": res["error"]}
    if res["ok"]:
        parts = sorted(Path(res["outputs"][0]).glob("*"))
        row.update(parts=len(parts), durations=[tidy(probe(p)["duration"]) for p in parts],
                   codecs=sorted({s["codec"] for p in parts for s in probe(p)["streams"]}))
    log("video-tools", row)
    for to in ("mp4",):
        res = fw.tool("video-split", [large["v_h264.mp4"]], to, {"segment": 1.0})
        log("video-tools", {"tool": f"video-split h264 mp4 -> {to}", "ok": res["ok"], "error": res["error"]})
    res = fw.tool("video-merge", [vp9, large["v_vp9.mkv"]], "webm", {})
    row = {"tool": "video-merge two VP9", "ok": res["ok"], "error": res["error"]}
    if res["ok"]:
        o = probe(res["outputs"][0])
        row.update(duration=tidy(o["duration"]), expected=6.0, streams=[s["codec"] for s in o["streams"]])
    log("video-tools", row)
    res = fw.tool("video-merge", [large["v_h264.mp4"], large["v_h264.mov"]], "mp4", {})
    log("video-tools", {"tool": "video-merge two H.264 mp4", "ok": res["ok"], "error": res["error"]})
    for to, opts in (("jpg", {}), ("png", {}), ("png", {"fps": 2}), ("jpg", {"start": 1.0})):
        res = fw.tool("video-frames", [vp9], to, opts)
        row = {"tool": f"video-frames {to}", "options": opts, "ok": res["ok"], "error": res["error"]}
        if res["ok"]:
            p = Path(res["outputs"][0])
            files = sorted(p.glob("*")) if p.is_dir() else [p]
            row.update(files=len(files), size=probe(files[0])["streams"][0].get("width"))
        log("video-tools", row)
    for to in ("wav", "flac", "mp3", "opus", "m4a", "alac", "aac", "aiff", "caf"):
        for src in ("v_vp9.webm", "v_h264.mp4"):
            res = fw.tool("video-audio", [large[src]], to, {})
            row = {"tool": "video-audio", "source": src, "to": to, "ok": res["ok"], "error": res["error"]}
            if res["ok"]:
                o = probe(res["outputs"][0])
                a = next(s for s in o["streams"] if s["type"] == "audio")
                row.update(codec=a["codec"], duration=tidy(o["duration"]), rate=a["rate"], channels=a["channels"])
            log("video-tools", row)
    for src in ("v_h264.mp4", "v_h264.mov", "v_h264.m4v", "v_h264.3gp", "v_vp9.webm", "v_vp9.mkv", "v_h264.mkv", "v_mjpeg.avi"):
        res = fw.tool("video-mute", [large[src]], None, {})
        row = {"tool": "video-mute", "source": src, "ok": res["ok"], "error": res["error"]}
        if res["ok"]:
            o = probe(res["outputs"][0])
            row.update(streams=[s["codec"] for s in o["streams"]], duration=tidy(o["duration"]))
            a, b = decode_video(large[src], 10), decode_video(res["outputs"][0], 10)
            row["picture_psnr_db"] = tidy(float(np.mean([psnr(x, y) for x, y in zip(a, b)])))
        log("video-tools", row)
    # Animated GIF edit: make one from the VP9 source through Filewirl, then edit it.
    g = fw.tool("video-convert", [vp9], "gif", {"preset": "480p", "fps": 10})
    if g["ok"]:
        gif = g["outputs"][0]
        info = probe(gif)
        log("video-tools", {"tool": "gif made by video-convert", "streams": info["streams"][0]})
        for opts in ({"size": 320}, {"speed": 2.0}, {"fps": 5}, {"colors": 16}):
            res = fw.tool("video-gif-edit", [gif], "gif", opts)
            row = {"tool": "video-gif-edit", "options": opts, "ok": res["ok"], "error": res["error"]}
            if res["ok"]:
                o = probe(res["outputs"][0])
                row.update(size=f'{o["streams"][0]["width"]}x{o["streams"][0]["height"]}', duration=tidy(o["duration"]),
                           source_duration=tidy(info["duration"]), bytes=o["bytes"], source_bytes=info["bytes"],
                           fps=tidy(o["streams"][0].get("fps") or 0))
            log("video-tools", row)


SECTIONS = {
    "audio-decode": audio_decode, "audio-encode": audio_encode, "audio-settings": audio_settings,
    "audio-tools": audio_tools, "audio-resample": audio_resample, "video-decode": video_decode, "video-encode": video_encode,
    "video-settings": video_settings, "video-tools": video_tools,
}


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--filewirl", required=True)
    ap.add_argument("--work", required=True)
    ap.add_argument("--ffmpeg-dir")
    ap.add_argument("--tag", default="")
    ap.add_argument("sections", nargs="+", choices=list(SECTIONS))
    a = ap.parse_args()
    work = Path(a.work)
    work.mkdir(parents=True, exist_ok=True)
    fw = Filewirl(a.filewirl, work, a.ffmpeg_dir)
    for s in a.sections:
        SECTIONS[s](fw, work)
        jdump(RESULTS.get(s, []), work / f"results-{s}{a.tag}.json")


if __name__ == "__main__":
    main()
