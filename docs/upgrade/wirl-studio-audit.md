# Wirl and Studio behaviour

Scope: `Wirl.svelte`, `wirl.ts`, `crates/core/src/wirl.rs`, the desktop host
(`workspace/wirl.rs`) and, by reading only, `apps/macos/Sources`. Background:
[execution matrix](../wirl-execution-matrix.md) and
[platforms](../wirl-platforms.md).

## Fixed

1. **A selection made while an action was running was lost.** The wheel showed
   the old files, offered actions that could only fail with "Studio is busy", and
   had no Cancel. It now shows that the last action is finishing, with Cancel and
   Hide, then reloads with the new files. Closing the wheel gives them up.
2. **A single video or audio encode reported "501 of 1000".** It now shows a
   percentage. A batch can no longer show one more than its total.

## Category handoff

More tools opens a matching Studio catalogue for a single file type. Mixed
selections open an **Opened files** workspace with named files, category
shortcuts and compatible tools. Selecting a tool keeps the files available,
including PDF tools that use the Documents workspace. Selected file paths stay
in the native host, and catalogue entries use filenames and detected formats.
The host preserves order within each file group and admits duplicate paths only
once. Unknown regular files remain available to general file utilities.

Studio opens a specific tool when a Wirl action or an explicit launch names it.
Opening a catalogue or selecting a tool does not process the files. File manager
open events on macOS and plain Studio launches on Windows and Linux follow the
same catalogue route.

## Added actions

Selections that offered little more than ZIP, now with Windows/Linux and macOS
matching:

| Selection | Actions |
| --- | --- |
| Subtitle files | To SRT, To VTT (direct), Shift timing (Studio), ZIP |
| Numbered parts (`.001`, …), two or more | Join parts (direct), ZIP |
| A PDF that cannot be read | Repair (direct) |
| One video with subtitle files | Add subtitles (Studio) |
| One text file | also QR codes and Barcodes (Studio) |
| macOS: ebooks | To PDF, Plain text |
| macOS: video with a recording; one audio or video file | Add audio; Trim (Studio) |
| macOS: pictures or PDFs mixed with other files | ZIP |

A first part such as `movie.mp4.001` is now treated as a part, not as a video.
Reading barcodes and QR codes from pictures has no wheel position: five better
actions come first. They are under More tools.

## Checked, no change

- At most six positions, **More tools** last, only real actions drawn
  (`wirl_slots` and its unit tests; `check-wirl.mjs`).
- Suggestions depend on format, family, count and available encoders.
- Quick actions process directly. Studio opens only for actions that need
  settings, for More tools, and from a failed result.
- The macOS wheel asks for resize, crop and compress settings in its own dialogs.

## macOS items, changed 17 December

The three items seen here (a request while busy was ignored, a locked PDF ended
in an alert, several PDFs had no Organise) are fixed; see U-E5 to U-E7 in
[engineering-audit.md](engineering-audit.md). Nobody has run the AppKit wheel by
hand.

## Verified

- `check-wirl.mjs` in Chromium and WebKit, including the waiting state and
  percentage progress, with the native side doubled.
- `cargo test` for the desktop host's Wirl and hand-off tests, including the new
  `a_selection_made_during_an_action_waits_for_it`.
- The end-to-end test that runs every offered quick action through the real
  worker, now including repair, subtitle conversion and joining parts.
- `scripts/test-macos.sh` with checks for the new macOS actions and the reset.

## Not verified

- Any native window on any system: the reload after a running action, placement,
  focus, notifications, Explorer, Finder or file-manager entries.
- The Swift app was compiled and its model tests run; its windows were not.
