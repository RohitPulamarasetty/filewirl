"""Helpers for the independent media audit (scripts/audit-media.py).

Everything that reads or judges a file here uses PyAV (FFmpeg's own libraries,
installed separately in a virtual environment), never Filewirl's code. Test
media is generated here too, from a fixed seed, so a run can be repeated.

Needs: pip install av numpy scikit-image
"""
import json
import math
import subprocess
from fractions import Fraction
from pathlib import Path

import av
import numpy as np

# ---------------------------------------------------------------- signals


def audio_signal(rate, channels, seconds, seed=7):
    """Float32 array (channels, samples): tones, a chirp and a little noise.

    Channels differ, so a swapped or merged channel shows up as an error.
    """
    n = int(rate * seconds)
    t = np.arange(n) / rate
    rng = np.random.RandomState(seed)
    out = []
    for c in range(channels):
        f0 = 330.0 * (c + 1)
        tone = 0.25 * np.sin(2 * math.pi * f0 * t) + 0.15 * np.sin(2 * math.pi * f0 * 2.7 * t)
        chirp = 0.2 * np.sin(2 * math.pi * (200 + 1500 * t / seconds) * t)
        noise = 0.03 * rng.randn(n)
        # Slow amplitude change so fades and gain are visible.
        env = 0.6 + 0.4 * np.sin(2 * math.pi * 0.5 * t)
        out.append(((tone + chirp) * env + noise).astype(np.float32))
    return np.clip(np.stack(out), -0.95, 0.95)


def video_frame(i, w, h, fps=30):
    """One picture: a drifting gradient, a moving block and a bit of texture."""
    y, x = np.mgrid[0:h, 0:w]
    r = (x * 255 // w + i * 3) % 256
    g = (y * 255 // h + i * 2) % 256
    b = ((x + y) * 255 // (w + h) + 128) % 256
    img = np.stack([r, g, b], axis=-1).astype(np.uint8)
    bx = (i * 7) % (w - 80)
    img[h // 3 : h // 3 + 60, bx : bx + 80] = (240, 30, 30)
    # Fixed texture so a lossy encoder has real detail to lose.
    tex = np.random.RandomState(3).randint(-12, 12, size=(h, w, 1))
    return np.clip(img.astype(np.int16) + tex, 0, 255).astype(np.uint8)


# ---------------------------------------------------------------- writing

_LAYOUT = {1: "mono", 2: "stereo"}


def _audio_stream(container, codec, rate, channels, bitrate=None):
    stream = container.add_stream(codec, rate=rate)
    stream.layout = _LAYOUT[channels]
    if bitrate:
        stream.bit_rate = bitrate
    if codec == "vorbis":
        # FFmpeg's own Vorbis encoder is marked experimental.
        stream.codec_context.options = {"strict": "-2"}
    return stream


def _encode_audio(container, stream, signal, rate):
    ctx = stream.codec_context
    fmt = ctx.format.name if ctx.format else "s16"
    resampler = av.AudioResampler(format=fmt, layout=stream.layout.name, rate=rate)
    frame_size = ctx.frame_size or 1024
    pcm = np.clip(signal, -1, 1)
    chunk = frame_size
    pts = 0
    for start in range(0, pcm.shape[1], chunk):
        block = pcm[:, start : start + chunk]
        frame = av.AudioFrame.from_ndarray(block.astype(np.float32), format="fltp", layout=stream.layout.name)
        frame.sample_rate = rate
        frame.pts = pts
        pts += block.shape[1]
        for out in resampler.resample(frame):
            for packet in stream.encode(out):
                container.mux(packet)
    for out in resampler.resample(None):
        for packet in stream.encode(out):
            container.mux(packet)
    for packet in stream.encode(None):
        container.mux(packet)


def write_audio(path, signal, rate, codec, container_format=None, bitrate=None):
    with av.open(str(path), "w", format=container_format) as c:
        s = _audio_stream(c, codec, rate, signal.shape[0], bitrate)
        _encode_audio(c, s, signal, rate)


def write_av(path, codec_v, codec_a, w, h, fps, seconds, container_format=None,
             rate=44100, channels=2, v_opts=None, a_bitrate=None, pix_fmt="yuv420p"):
    """A short picture-and-sound file. codec_a None: picture only."""
    sig = audio_signal(rate, channels, seconds) if codec_a else None
    with av.open(str(path), "w", format=container_format) as c:
        v = c.add_stream(codec_v, rate=Fraction(fps).limit_denominator(1000))
        v.width, v.height, v.pix_fmt = w, h, pix_fmt
        if v_opts:
            v.options = v_opts
        if codec_v == "libx265":
            # Apple's players need the hvc1 sample entry, not hev1.
            v.codec_context.codec_tag = "hvc1"
        a = _audio_stream(c, codec_a, rate, channels, a_bitrate) if codec_a else None
        for i in range(int(seconds * fps)):
            frame = av.VideoFrame.from_ndarray(video_frame(i, w, h), format="rgb24").reformat(format=pix_fmt)
            frame.pts = i
            frame.time_base = Fraction(1, int(fps))
            for p in v.encode(frame):
                c.mux(p)
        for p in v.encode(None):
            c.mux(p)
        if a:
            _encode_audio(c, a, sig, rate)


# ---------------------------------------------------------------- reading


def probe(path):
    """What an independent reader finds: streams, codecs, sizes, duration."""
    info = {"file": str(path), "bytes": Path(path).stat().st_size, "streams": []}
    with av.open(str(path)) as c:
        info["container"] = c.format.name
        info["duration"] = c.duration / 1e6 if c.duration else None
        for s in c.streams:
            d = {"type": s.type, "codec": s.codec_context.name}
            if s.type == "video":
                d.update(width=s.codec_context.width, height=s.codec_context.height,
                         fps=float(s.average_rate) if s.average_rate else None,
                         frames=s.frames or None, pix_fmt=s.codec_context.pix_fmt,
                         bit_rate=s.codec_context.bit_rate or None)
                # Orientation stored as a display matrix, as phones write it.
                rot = s.metadata.get("rotate") if s.metadata else None
                if rot:
                    d["rotate"] = rot
            elif s.type == "audio":
                d.update(rate=s.codec_context.rate, channels=s.codec_context.channels,
                         bit_rate=s.codec_context.bit_rate or None)
            if s.duration is not None and s.time_base:
                d["duration"] = float(s.duration * s.time_base)
            info["streams"].append(d)
    return info


def decode_audio(path, rate=None):
    """Whole first audio stream as float32 (channels, samples), and its rate."""
    chunks = []
    with av.open(str(path)) as c:
        s = next(s for s in c.streams if s.type == "audio")
        r = rate or s.codec_context.rate
        layout = _LAYOUT.get(s.codec_context.channels, "stereo")
        rs = av.AudioResampler(format="fltp", layout=layout, rate=r)
        for frame in c.decode(s):
            for out in rs.resample(frame):
                chunks.append(out.to_ndarray())
        for out in rs.resample(None):
            chunks.append(out.to_ndarray())
    return (np.concatenate(chunks, axis=1) if chunks else np.zeros((1, 0), np.float32)), r


def snr_db(ref, test, max_lag=4096):
    """Signal-to-error ratio of `test` against `ref`, after the best delay.

    Lossy codecs and unremoved encoder delay shift the signal; the lag is
    searched (first channel, by cross-correlation) within +-max_lag samples.
    Channels are compared one to one, so a swap shows as a poor ratio.
    """
    n = min(ref.shape[1], test.shape[1])
    if n < 1000 or ref.shape[0] != test.shape[0]:
        return float("nan")
    a = ref[0, :n].astype(np.float64)
    b = test[0, :n].astype(np.float64)
    size = 1 << (2 * n - 1).bit_length()
    # corr[k] = sum_i b[i + k] * a[i]; the peak sits at the delay of test.
    corr = np.fft.irfft(np.fft.rfft(b, size) * np.conj(np.fft.rfft(a, size)), size)
    lags = list(range(-max_lag, max_lag + 1))
    lag = max(lags, key=lambda k: corr[k % size])
    if lag >= 0:
        r, t = ref[:, : n - lag], test[:, lag:n]
    else:
        r, t = ref[:, -lag:n], test[:, : n + lag]
    m = min(r.shape[1], t.shape[1])
    r, t = r[:, :m].astype(np.float64), t[:, :m].astype(np.float64)
    err = np.sum((r - t) ** 2)
    if err == 0:
        return 200.0
    return float(10 * math.log10(np.sum(r**2) / err))


def rms_db(x):
    v = float(np.sqrt(np.mean(np.square(x.astype(np.float64)))))
    return 20 * math.log10(v) if v > 0 else -200.0


def decode_video(path, max_frames=None, size=None):
    """List of RGB uint8 frames (h, w, 3) from the first video stream."""
    out = []
    with av.open(str(path)) as c:
        s = next(s for s in c.streams if s.type == "video")
        s.thread_type = "AUTO"
        for frame in c.decode(s):
            if size:
                frame = frame.reformat(width=size[0], height=size[1], format="rgb24", interpolation="BICUBIC")
            out.append(frame.to_ndarray(format="rgb24"))
            if max_frames and len(out) >= max_frames:
                break
    return out


def psnr(a, b):
    mse = np.mean((a.astype(np.float64) - b.astype(np.float64)) ** 2)
    return 100.0 if mse == 0 else float(10 * math.log10(255.0**2 / mse))


def ssim(a, b):
    from skimage.metrics import structural_similarity

    return float(structural_similarity(a, b, channel_axis=2, data_range=255))


def video_quality(ref_frames, test_frames, every=5):
    """Mean PSNR and SSIM over matched frames (same size), sampled."""
    n = min(len(ref_frames), len(test_frames))
    idx = list(range(0, n, every))
    ps = [psnr(ref_frames[i], test_frames[i]) for i in idx]
    ss = [ssim(ref_frames[i], test_frames[i]) for i in idx]
    return {"psnr": round(float(np.mean(ps)), 2), "ssim": round(float(np.mean(ss)), 4),
            "frames_compared": len(idx)}


def run(cmd, env=None, timeout=900):
    p = subprocess.run(cmd, capture_output=True, text=True, timeout=timeout, env=env)
    return p.returncode, p.stdout, p.stderr


def jdump(obj, path):
    Path(path).write_text(json.dumps(obj, indent=1, default=str))
