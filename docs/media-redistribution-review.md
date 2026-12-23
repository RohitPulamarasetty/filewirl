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
PNG, GIF. On Windows only, the build also contains FFmpeg's `h264_mf`,
`hevc_mf` and `aac_mf` encoders, which are thin wrappers that hand the work to Windows'
own Media Foundation encoders (see "Codecs the operating system provides"
below). Not present in any platform's engine: a decoder for H.264, HEVC, AAC,
MPEG-2, MPEG-4, AC-3 or ProRes, and an encoder of FFmpeg's own for H.264,
HEVC, AAC or MPEG-4. `scripts/check-media-engine.py` fails the build if the
finished program contradicts its profile, and the Desktop packages workflow
runs it for every platform.

## Codecs the operating system provides

H.264, HEVC and AAC reach Filewirl only through code that is already on the
computer. Nothing here is bundled, and every route reports itself as
unavailable when its codec is missing.

| Codec | macOS | Windows | Linux |
| --- | --- | --- | --- |
| H.264, HEVC: open | AVFoundation (`crates/core/src/avf.rs`): frames are decoded to uncompressed pictures and fed to the bundled engine; `avconvert` for a plain conversion | Media Foundation (`crates/core/src/mf.rs`): frames are decoded to uncompressed pictures and fed to the bundled engine. HEVC needs Microsoft's HEVC Video Extensions, or a device maker's equivalent, to be installed | An FFmpeg the person installed |
| H.264: save | VideoToolbox, through `avconvert` size presets | Media Foundation, through the bundled engine's `h264_mf` | An FFmpeg the person installed, with `libx264` or `libopenh264` |
| HEVC: save, in Convert video only | VideoToolbox presets | Media Foundation, through `hevc_mf`, when Windows or the graphics driver has an encoder that passes a short test; otherwise an installed FFmpeg | An FFmpeg the person installed, with `libx265` |
| ProRes: save, in Convert video only | VideoToolbox preset | An FFmpeg the person installed | An FFmpeg the person installed |
| HEIC pictures: open and save | ImageIO | Windows Imaging Component, with Microsoft's HEIF and HEVC extensions | The system's libheif with its HEVC plugins |
| AAC: open | Filewirl's own decoder (below); `afconvert` | Filewirl's own decoder; Media Foundation for HE-AAC and other streams it cannot read | Filewirl's own decoder; an installed FFmpeg for other streams |
| AAC: save | `afconvert` | Media Foundation, through `aac_mf` | An FFmpeg the person installed |

An FFmpeg the person installed is found by looking in `PATH` and a few fixed
folders, and is used only when the bundled engine cannot do the job (it
cannot open the source or cannot write the target). It is run as a separate
program with an empty environment, the same way the bundled engine is, and
asked what it supports before anything is promised. Filewirl does not download,
ship or update it, and a person who never installs one loses nothing.

What this review can and cannot say about these routes:

- They keep Filewirl from distributing H.264, HEVC or AAC code. The decoders
  and encoders belong to the operating system or to the FFmpeg the person
  installed; whoever supplied them is responsible for their patent licences.
- This review has not established that a third-party application calling
  Apple's or Microsoft's codecs through their public interfaces needs no
  licence of its own, or that it does. That depends on the operating-system
  vendor's terms and is not something an engineer can settle. Owner decision
  needed before 1.0, alongside the VP9 risk below.
- Windows' encoder wrappers sit in the bundled engine's `libavcodec` and are
  LGPL like the rest of it; the engine still carries no codec of its own for
  these formats. `--enable-mediafoundation` links no third-party library.
- Decoding uses Windows' decoders at their default settings: 10-bit and HDR
  video is converted to 8-bit without tone mapping, and the temporary copy
  Windows hands the engine is large (close to lossless JPEG pictures and 16-bit
  sound) and is deleted when the job ends.

### AAC in Filewirl's own sound decoder

Filewirl reads AAC sound with symphonia 0.6.1 (`symphonia-codec-aac`), a
pure-Rust decoder under MPL-2.0 for the low-complexity profile (AAC-LC), ported
from the NihAV project with its author's permission. It reads `.aac` and `.m4a`
files and the sound of MP4, MOV and M4V video on every platform, and it was
present in every release; earlier versions of this page said AAC was "not
taken on", which described the bundled FFmpeg engine only.

- Obligations from the licence: MPL-2.0 is a file-level licence. Filewirl uses
  symphonia unmodified, keeps its notice in the licence inventories and links
  to its source (see `THIRD_PARTY_NOTICES.md`). The licence's patent grant
  covers only what the code's own contributors hold; it is not a licence under
  anyone else's AAC patents.
- Whether decoding AAC in a free, offline tool needs a patent licence, and in
  which countries, has not been determined. AAC is licensed through a pool, and
  the status of individual patents changes with their expiry dates. Nothing in
  this repository claims AAC is free of patents. Owner decision needed: keep
  AAC decoding (the default, since removing it would drop M4A and AAC
  support everywhere and the project's rule is never to remove a format),
  or obtain advice.
- HE-AAC (spectral band replication) is not decoded by it; those files fall
  through to the operating-system routes above, and are refused with a
  message when none exists.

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
| H.264, HEVC, MPEG-2/4, AC-3 | Licensed through pools | No decoder or encoder of these is bundled. Used only through the operating system or an FFmpeg the person installed; see above |
| AAC | Licensed through a pool | Decoded by Filewirl's pure-Rust AAC-LC decoder (MPL-2.0 copyright licence only); encoded only by the operating system or an installed FFmpeg. Not settled; see above |

Facts I could not establish from here and which no engineer can settle:

- Whether any VP9 pool claim would be asserted against a free, offline desktop
  tool from an individual. Nobody has done so to comparable projects that I
  know of, but absence of a claim is not clearance.
- Rules in every country where people will download Filewirl. GitHub releases
  are worldwide.

## Behaviour that follows from the profile

- On Windows, H.264 and HEVC video open through Media Foundation when Windows
  has the decoder, and the engine saves MP4, MOV and M4V with Windows' H.264
  and AAC encoders. Where Windows lacks a decoder (HEVC without the extension),
  the tool says so and names the extension.
- On Linux, H.264, HEVC and AAC video need an FFmpeg the person installed; the
  tool names it in its refusal otherwise. WebM, MKV and GIF always work.
- On macOS, Convert video keeps using Apple's presets for MP4, MOV and M4V.
  Settings that only the engine applies (crop, rotate, frame rate, bitrate),
  splitting, joining and saving frames from H.264 or HEVC need an installed
  FFmpeg; without one the tool says so. Opening such files in the engine
  through AVFoundation is not built.
- The Settings page lists, per codec, which route opens it and which saves
  it on this computer (`media_codecs` in `crates/core`).
- The packaged-app checks use VP9 and open audio only (`OPEN_PROFILE` in
  `scripts/test-installed-app.py`).

## Unresolved risks, in order

1. VP9 pool claims (above). Mitigation if you want zero exposure: ship the
   media tools disabled for video, keeping audio only. That is a build option,
   not a rewrite.
2. No legal review. This includes the questions above on H.264, HEVC and AAC
   through the operating system, an installed FFmpeg and Filewirl's own AAC
   decoder. The most proportionate step for a free project is to ship the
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
