# Changelog

All notable changes are recorded here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and versions follow [Semantic Versioning](https://semver.org/) once Filewirl leaves preview.

## [Unreleased]

### Added
- Wirl for Windows and Linux (not yet run on either): a six-position radial window opened from file-manager menus, hand-off to Studio tools, and optional notifications.
- Repository hygiene: security policy, code of conduct, issue and pull request templates, this changelog, and a [branch review](docs/branch-review.md).
- [Development guide](docs/development.md), moved out of the contributing page.
- In-app updates for the Windows installer and the Linux AppImage, with download progress; deb and rpm installs are only told about new versions. See [updates](docs/updates.md).
- Named quality choices (with an exact Custom value) for JPEG, WebP, AVIF and HEIC, Low, Standard and High resolution for PDF to images, and common resize sizes.
- Studio previews the start of text, data and checksum files, before and after processing.
- Archives: browse contents with sizes, extract only what you tick, and check an archive for damage.
- Video: split into equal parts, join videos, and change the aspect ratio by cropping or adding bars.
- Audio: split into parts, change speed without changing pitch, shorten silences, and edit tags in copies.
- GIFs: resize, change speed, limit frame rate and reduce colours.

### Changed
- README rewritten as a short product page.
- Technical settings sit under one Advanced section per tool; image and PDF tools gain Reset, and settings no longer carry from one file or PDF tool to another.

### Fixed
- Converting to XLSX no longer fails for long file names containing emoji.
- Linux: short videos stay near the chosen bitrate.
- Windows: Cancel stops the media engine and cleans up, no console windows open, and "show in folder" passes Explorer an ordinary path.

## [0.1.0-preview.2] - 2026-12-03

macOS developer preview (Apple silicon and Intel, not notarized). See the [release](https://github.com/RohitPulamarasetty/filewirl/releases/tag/v0.1.0-preview.2).

## [0.1.0-preview.1] - 2026-12-03

First macOS developer preview. See the [release](https://github.com/RohitPulamarasetty/filewirl/releases/tag/v0.1.0-preview.1).

[Unreleased]: https://github.com/RohitPulamarasetty/filewirl/compare/v0.1.0-preview.2...HEAD
[0.1.0-preview.2]: https://github.com/RohitPulamarasetty/filewirl/releases/tag/v0.1.0-preview.2
[0.1.0-preview.1]: https://github.com/RohitPulamarasetty/filewirl/releases/tag/v0.1.0-preview.1
