# Application settings

Scope: Studio's Settings page, the desktop host behind it and the macOS menu-bar
host's Settings. Tool settings are in [settings-ux-audit.md](settings-ux-audit.md).

## Existing settings, traced to what they change

| Setting | Kept in | Takes effect through | Checked by |
| --- | --- | --- | --- |
| Theme | page storage `filewirl-theme` | `appearance.js` (Studio and the Windows/Linux wheel), `setTheme` for the window | code; `allow-set-theme` granted |
| Interface size | `filewirl-interface-scale` | webview zoom, CSS zoom in a browser | code; `allow-set-webview-zoom` granted |
| Sidebar and panel widths | `filewirl-sidebar`, `filewirl-*-width` | layout | browser checks |
| Performance | `performance.json` | workers for image batches and the edit-preview size; resource saver also trims decoration | host and browser tests |
| Notifications | `notifications.json` | `notify::finished` after image, PDF, file-tool and Wirl jobs; update notice | host tests |
| History on/off and period | `history.json` | recording and pruning | host tests |
| Updates | `filewirl-update-mode` | daily check, download, install on quit | `check-updates-ui.mjs`, host tests |
| File-manager menu (Linux) | the menu files | `integrate.rs` | host tests |
| macOS quality, theme, drag mode, login | app preferences, login items | conversion options, `NSApp.appearance`, the drag monitor | Swift tests; windows not run |

Performance mode does not change PDF, document or media jobs, which run one
worker at a time.

## Added

- **Default output folder** (Settings, Output). Studio tools start with it
  selected; "Beside originals" removes it. The path stays in the host
  (`output.json`); the page holds a name and a token. A folder that has gone is
  named and files go beside the originals. Wirl quick actions, on every system,
  still save beside the originals.
- **Clear temporary files** (Advanced). Removes Filewirl's own entries in the
  system temporary folder once they are an hour old. Staging folders beside
  your files, left by a crash, are not searched for.
- **Diagnostics** (Advanced). Copies version, system, processing mode, interface
  size and encoders. No file names or paths. Nothing is sent.
- **Reset settings** (Advanced; macOS Settings has "Reset to Defaults").
  History, favourite and recent tools, saved signatures, login item and files
  are not touched.

## Deliberately not added

- Existing-file handling: a taken name always gets a number. Overwriting is
  against the project's rules.
- A global output-name pattern or compression default: both depend on the tool,
  which already offers them.
- A concurrency number: the three performance modes cover it.
- Import and export of preferences: a handful of choices that take seconds to set.

## Upgrade from 0.7.0

Page storage keys, `performance.json`, `history.json` and `notifications.json`
keep their names and fields; macOS preference keys are unchanged. `output.json`
is new and optional. Checked by comparing sources with the `v0.7.0` tag, not by
installing one version over the other.

## Verified

- `cargo test` for the desktop host, including the new folder and clean-up tests
  and the command permission test.
- `npm run check`, `npm run build`, and the `scripts/check-*.mjs` browser checks
  in Chromium with IPC doubles. `check-performance-ui.mjs` now drives the new
  rows, including reset and the reload after it.

## Not verified

- The native folder chooser, clipboard, reload after reset and notifications in
  a packaged app on any system.
- Keyboard and screen-reader use in the native windows.
