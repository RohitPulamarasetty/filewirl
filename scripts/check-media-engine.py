#!/usr/bin/env python3
"""Check what a built media engine can really do against its profile.

Usage: scripts/check-media-engine.py ENGINE open|extended
"""
import subprocess
import sys

# rawvideo is uncompressed pictures: the Windows bridge pipes decoded frames in.
OPEN_DECODERS = set(
    "rawvideo vp8 vp9 mjpeg png gif mp3 flac vorbis opus alac pcm_s16le pcm_s24le "
    "pcm_s32le pcm_f32le pcm_s16be pcm_s24be pcm_u8 srt subrip webvtt ssa ass".split()
)
OPEN_ENCODERS = set(
    "wrapped_avframe libmp3lame libopus libvpx-vp9 alac flac mjpeg png gif "
    "pcm_s16le pcm_s24le pcm_s16be pcm_s24be srt subrip webvtt".split()
)


# Thin wrappers around the operating system's own encoders (Windows Media
# Foundation). They carry no codec: the encoder is Windows'.
SYSTEM_WRAPPER_ENCODERS = {"h264_mf", "hevc_mf", "aac_mf"}


def ask(engine, option):
    return subprocess.run(
        [engine, "-hide_banner", option], capture_output=True, text=True, check=True
    ).stdout


def codecs(engine, option):
    """Names in the table that follows the dashed line."""
    table = ask(engine, option).split("------", 1)[1]
    return {line.split()[1] for line in table.splitlines() if len(line.split()) > 1}


def main(engine, profile):
    problems = []
    build = ask(engine, "-buildconf")
    for flag in ("--enable-gpl", "--enable-nonfree", "--enable-version3"):
        if flag in build:
            problems.append(f"built with {flag}")
    if "--disable-network" not in build:
        problems.append("network support was not disabled")
    protocols = {
        line.strip()
        for line in ask(engine, "-protocols").splitlines()
        if line.startswith("  ")
    }
    if protocols - {"file", "pipe"}:
        problems.append(f"protocols: {sorted(protocols - {'file', 'pipe'})}")
    if profile == "open":
        encoders = OPEN_ENCODERS
        if "--enable-mediafoundation" in build:
            encoders = encoders | SYSTEM_WRAPPER_ENCODERS
        for option, allowed in (("-decoders", OPEN_DECODERS), ("-encoders", encoders)):
            extra = codecs(engine, option) - allowed
            if extra:
                problems.append(f"{option[1:]} outside the open profile: {sorted(extra)}")
    if problems:
        sys.exit("Media engine check failed:\n  " + "\n  ".join(problems))
    print(f"Media engine matches the {profile} profile.")


if __name__ == "__main__":
    if len(sys.argv) != 3 or sys.argv[2] not in ("open", "extended"):
        sys.exit(__doc__)
    main(sys.argv[1], sys.argv[2])
