# Media engine redistribution review (open-formats profile)

Technical review prepared 9 December 2026 for the owner's decision. It is not
legal advice and no lawyer has reviewed it. Facts come from the build script
(`scripts/build-media-engine.sh`), the licence files each build writes, and the
upstream licences. The extended profile is unchanged and stays internal.

## What is shipped

`filewirl-media` is a separate executable built from pinned sources with
`--disable-everything` and then only the items below. Filewirl starts it as a
child process; it is not linked into the app.

| Part | Version | Licence | Obligation that matters |
| --- | --- | --- | --- |
| FFmpeg | 8.1.4 | LGPL 2.1 or later (configure refuses a GPL or nonfree build) | Licence text, source offer, replaceable |
| LAME | 3.100 | LGPL 2 or later | Same |
| Opus | 1.5.2 | BSD, with Xiph/Broadcom patent licences | Keep notice |
| libvpx | 1.15.2 | BSD with the WebM patent grant (`PATENTS`) | Keep notice and grant |
| zlib | system or bundled by FFmpeg | zlib | Keep notice |

Codecs compiled in. Decode: VP8, VP9, MP3, FLAC, Vorbis, Opus, ALAC, PCM, MJPEG,
PNG, GIF and text subtitles. Encode: VP9, MP3, Opus, FLAC, ALAC, PCM, MJPEG,
PNG, GIF. Not present: H.264, HEVC, AAC, MPEG-2, MPEG-4, AC-3, ProRes, and any
platform hardware encoder. `scripts/check-media-engine.py` fails the build if
the finished program contradicts its profile, and the Desktop packages
workflow runs it for every platform.

## Copyright licence: what must be done for each release

1. Ship the licence texts the build writes under `licenses/`, plus
   `FFmpeg-configuration.txt`, which records the exact configure line.
2. Publish the corresponding source: the four pinned tarballs, their SHA-256
   values and the build script. CI already uploads these as a separate artifact;
   the release must carry them (or a link that stays valid for at least three
   years) beside the installers.
3. Keep the engine a separate, replaceable file. It already is: the release
   engine is `filewirl-media` beside the application and nothing on PATH is
   used. Say in the README that replacing that file with your own build of the
   same sources is supported. The `FILEWIRL_MEDIA_ENGINE` override exists in
   debug builds only.
4. List all four components in `THIRD_PARTY_NOTICES.md` (done in this change; the
   in-app licence view reads the same file).
5. Do not describe the engine as FFmpeg's own product. Filewirl's name and logo
   are separate from FFmpeg's.

None of these needs money or permission. All are checklist items.

## Patents: what is and is not settled

| Format | Position | Residual risk |
| --- | --- | --- |
| MP3 | Core patents expired; Fraunhofer and Technicolor ended licensing in 2017 | Low |
| Opus | Royalty-free; patent licences from Xiph.Org, Broadcom, Microsoft | Low; the grant ends for anyone who sues over Opus |
| VP8, VP9 | Google irrevocable royalty-free grant (`PATENTS`) | Low to moderate: third-party pool claims (Sisvel VP9 programme) exist and are not covered by Google's grant |
| FLAC, ALAC, PCM, GIF, PNG, MJPEG | Open, expired or Apache-licensed | Low |
| Vorbis | Royalty-free | Low |
| H.264, HEVC, AAC, MPEG-2/4, AC-3 | Licensed through pools | Not in the open profile, so not taken on |

Facts I could not establish from here and which no engineer can settle:

- Whether any VP9 pool claim would be asserted against a free, offline desktop
  tool from an individual. Nobody has done so to comparable projects that I
  know of, but absence of a claim is not clearance.
- Rules in every country where people will download Filewirl. GitHub releases
  are worldwide.

## Behaviour that follows from the profile

- An open build refuses H.264 MP4 files with a plain message. On macOS, Apple's
  converter still handles MP4, MOV and M4V; on Windows and Linux, MP4 sources
  with H.264 or AAC cannot be read. The website and README must say so; the
  README already lists WebM, MKV and open audio only.
- The packaged-app checks use VP9 and open audio only (`OPEN_PROFILE` in
  `scripts/test-installed-app.py`).

## Unresolved risks, in order

1. VP9 pool claims (above). Mitigation if you want zero exposure: ship the
   media tools disabled for video, keeping audio only. That is a build option,
   not a rewrite.
2. No legal review. The most proportionate step for a free project is to ship the
   open profile as a **preview**, state the formats plainly, and keep the
   source offer. Asking an open-source legal clinic (for example the Software
   Freedom Law Center, or your university if it offers one) is free for some
   projects.
3. Windows static link (the build now copies the MinGW runtime and zlib texts
   into `licenses/`; installers up to 0.4.1 lack them): `--extra-ldflags=-static` links the C runtime
   statically. That is normal for MinGW builds and not a licence problem, but
   record the compiler runtime licence in the notices when the first Windows
   installer is published.

## Recommendation

Publishing the open-formats profile as a pre-release is a reasonable, low-risk
position provided checklist items 1 to 5 are done in the release. Keep the
extended profile in internal builds only: do not upload extended installers to
a public release, and keep the workflow's draft-only behaviour for them.

Owner decision needed: accept the VP9 residual risk (default), or ship video
tools off in public builds.
