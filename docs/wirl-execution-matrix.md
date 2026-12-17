# Wirl execution matrix

What Wirl does for each kind of selection and action, and where each claim is
checked. "Contract" means a scripted browser check with the native side doubled
(`scripts/check-wirl.mjs`); "Rust" means a unit test run with `cargo test`; "CI"
means a workflow on a real runner; "Not verified" means nobody has run it. This
audit ran on macOS only, so Windows and Linux columns are never "verified here".

## Ring shape and positions

| Behaviour | Where it lives | Checked by |
| --- | --- | --- |
| One curved-sector ring (a single band cut into wedges, not separate buttons) | `Wirl.svelte` `wedge`; AppKit `draw` in `apps/macos/Sources/Wirl.swift` | Contract (one `.ring` SVG, wedge per position); screenshots for 1, 2, 3, 5, 6 positions |
| Normally five actions then **More tools**, never more than six positions | `wirl_slots` (`crates/core/src/wirl.rs`) | Rust: `six_positions_...`, `never_more_than_five_actions_and_always_a_studio_route` |
| Wedges share the whole ring when there are fewer actions; none is drawn empty | `items` filter, `span = 360 / n` | Contract: rings of 1, 2, 3, 5 and 6 positions, label at the wedge's middle angle |
| A lone action keeps a visible label | `anchor` (fixed in this audit; it was under the hub) | Contract: labels clear the hub and are not covered |
| Number keys follow the visible order; arrows wrap; Enter and Space activate; Escape closes | `keys`, `step` | Contract |
| Labels fit their wedge; long file names clamp in the hub | CSS | Contract (label width) and screenshot |
| Reduced motion removes entry animation; motion on takes about 490 ms to settle | CSS `@media (prefers-reduced-motion)` | Contract (`animationName` is `none`); measured in the page with Web Animations |
| Forced colours | CSS `@media (forced-colors)` | Not verified |

## Recommendations (`crates/core/src/wirl.rs`)

| Selection | Offered, in order | Rust test |
| --- | --- | --- |
| One photo (JPEG) | Compress, WebP, Resize, Make PDF, Rotate, More tools | `recommendations_rank_by_file_type_and_count` |
| Several photos | Make PDF, Compress, Combine, ... | same |
| HEIC/HEIF | JPEG first | `format_and_count_choose_the_actions` |
| One PDF | Compress, To images, Split, Organise, Rotate, More tools | same |
| Several PDFs | Merge, Organise, More tools | same |
| Damaged PDF | Repair, More tools | `subtitles_parts_and_damaged_pdfs_have_real_actions` |
| Subtitle files | To SRT/VTT, Shift timing, ZIP, More tools | same |
| Numbered parts | Join parts, ZIP, More tools | same |
| Locked PDF | Unlock, then Studio | `locked_pdfs_and_huge_selections_go_to_studio` |
| SVG | PNG, WebP, JPEG, Make PDF, More tools | `format_and_count_choose_the_actions` |
| Images mixed with PDFs, documents mixed with audio, unknown formats | ZIP and More tools only | `recommendations_rank_by_file_type_and_count` |
| More files than the limit | More tools only | `locked_pdfs_and_huge_selections_go_to_studio` |
| Missing encoders | Actions that need them disappear | `missing_encoders_remove_actions` |
| Every engine action names a registered tool that reads the files and writes the format | | `every_engine_action_names_a_registered_tool_...` |

The macOS host ranks with its own Swift rules (`WirlAction.forSelection`), which
add "File details" when fewer than five actions exist. Those Swift checks were
not run in this audit.

## Placement

| Behaviour | Checked by |
| --- | --- |
| Windows/Linux: centred on the cursor, kept inside that monitor's work area at its scale, including negative origins | Rust: `the_wheel_stays_on_the_cursor_monitor_at_any_scale`, and (new) `the_wheel_never_leaves_the_work_area` over 6 work areas, 6 scales and cursors on, past and outside every edge (taskbar offsets, monitors left/above/right) |
| Cursor between monitors is pulled to the nearest edge | Rust, new |
| Area smaller than the wheel shrinks the wheel | Rust |
| macOS: AppKit logical coordinates, display under the pointer, `WirlGeometry.frame` | Swift, not run here |
| Real multi-monitor and mixed-DPI desktops; Wayland (compositor places it) | Not verified |

## Direct execution and hand-off

| Path | Behaviour | Checked by |
| --- | --- | --- |
| Quick action (WebP, JPEG, PDF, ZIP, ...) | Runs through the same worker as Studio, writes new copies beside the originals, never changes inputs; progress "n of m"; Cancel; Hide leaves it running; Show in folder; failure shows the first message | Contract: progress, Cancel, Hide, result, partial failure with Open in Studio, **cancelled run reads Stopped**, **a rejected run returns the ring with the reason and focus on the failed action**. Rust: `quick_actions_write_beside_originals_only_for_runnable_positions`. Ignored Rust test `every_offered_quick_action_runs_in_the_worker` runs every action through the real engine (needs `FILEWIRL_TEST_ENGINE`; not run in this audit) |
| Action that needs settings (Compress, Resize, Crop, Split, Organise, Rotate pages, Trim) | Opens that Studio tool with the files loaded | Contract: slot 2 calls `wirl_open_studio` with the slot; Rust `route` keeps order and classes (`hand_off_routes_by_tool_and_keeps_order`) |
| More tools | Opens Studio with the same files in the same order | Contract (Studio `accept_handoff` keeps order; PDFs select the PDF tool; Settings still work); Rust `handoff::tests` for parsing, merging within 0.4 s, Unicode, spaces |
| Studio already running vs closed | A second launch is forwarded to the running app; a closed Studio is started and given the files; with no Studio and no running job the app exits after the wheel closes | `to_studio`, `dismiss` need a live `AppHandle`: not unit-tested. The cold-start and tray paths are Not verified on any OS in this audit |
| Settings values | Studio tool settings are not carried; the files and the tool are | Contract (files and tool) |
| Failure to read the files | The wheel says "Files not read", shows the reason and still offers More tools | Contract, new |

## Per platform

| | Verified here (macOS, browser contract) | CI-only | Not verified |
| --- | --- | --- | --- |
| macOS | The page and rules above, in Chromium | Packaged-app install and worker smoke checks | The native AppKit wheel, Shift-drag and automatic modes, Finder Service, status panel, multi-display placement, VoiceOver, Studio hand-off between two installed apps |
| Windows | Nothing was run | Screenshots of Studio and Wirl windows | Transparent frameless window, Explorer and Send to entries, tray, single-instance forwarding, DPI, Narrator |
| Linux | Nothing was run | Screenshots of Studio and Wirl windows; package entry checks | Nautilus and Dolphin menus, launcher actions, tray and status notifier, Wayland placement, Orca |
