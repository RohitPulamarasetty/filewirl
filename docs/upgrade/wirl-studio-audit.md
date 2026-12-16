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

## Checked, no change

- At most six positions, **More tools** last, only real actions drawn
  (`wirl_slots` and its unit tests; `check-wirl.mjs`).
- Suggestions depend on format, family, count and available encoders.
- Quick actions process directly. Studio opens only for actions that need
  settings, for More tools, and from a failed result.
- Hand-off keeps order and routes by tool (`hand_off_routes_by_tool_and_keeps_order`).
  The macOS wheel asks for resize, crop and compress settings in its own dialogs.

## Seen in the macOS code, not changed

Nobody ran the AppKit wheel for this audit, so these need confirming first.

- A Finder Service request made while Wirl is processing is ignored without a
  message (`present` returns when busy). The progress panel is the only sign.
- A locked PDF appears to end in an error alert, where the Windows and Linux
  wheel offers **Unlock…** in Studio.
- Several PDFs offer Merge but not Organise, unlike the shared rules.

## Verified

- `check-wirl.mjs` in Chromium and WebKit, including the waiting state and
  percentage progress, with the native side doubled.
- `cargo test` for the desktop host's Wirl and hand-off tests, including the new
  `a_selection_made_during_an_action_waits_for_it`.

## Not verified

- Any native window on any system: the reload after a running action, placement,
  focus, notifications, Explorer, Finder or file-manager entries.
- The ignored end-to-end test that runs every quick action through the worker.
- Swift code was neither built nor run.
