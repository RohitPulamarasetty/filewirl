# Modern format fixtures

Small images used by `tests/modern.rs`.

- `source.png` is a 24 × 16 RGBA gradient. Its top half is opaque; its bottom half has alpha 128.
- `apple-alpha.avif`, `alpha.jp2` and `gps.heic` were encoded from it by macOS ImageIO (`sips`). Apple writes AVIF transparency with the HEVC auxiliary-image name.
- `gps.avif` and `gps.heic` carry EXIF with camera make, orientation 6 and GPS coordinates.
  - The pixels are stored unrotated and `irot` is 0. Under HEIF rules, readers ignore the EXIF orientation.
- `tiny.jxl` is the 42-byte, 240 × 135 sample codestream from the jxl-oxide documentation (MIT OR Apache-2.0).
