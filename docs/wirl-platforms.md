# Native Wirl integration

## macOS implementation

Wirl runs in the AppKit menu-bar host without opening Studio. Settings offers
Off (the default), Hold Shift and Automatic. Existing Shift preferences migrate.
Studio Settings can open the installed host’s native preferences directly. The
fixed `filewirl://settings` link opens preferences only: it accepts no file paths,
query settings or commands. The host explicitly registers URL Apple events before
launch finishes, queues early requests and reuses an already open preferences
window. Direct UI checks cover cold-start and repeat opening on the running host.
Automatic and Hold Shift remain experimental pending physical file-manager,
protected-folder, assistive-technology and multiple-display acceptance.

An opt-in `NSEvent` global mouse observer starts temporary 30 Hz polling only
while the primary button is held. A new drag-pasteboard generation containing
one or more local file URLs is required; old drag contents and non-file URLs cannot
activate Wirl. Automatic mode does not require Shift. Hold Shift cancels when
its modifier is released. Disabling observation removes its monitor and timer.
The observer does not intercept events, monitor keystrokes or read the general
clipboard. Files are inspected asynchronously by the real worker before actions
appear. Unsupported inputs produce no advertised operations.

The nonactivating panel accepts AppKit file-URL drops. Its native drop payload
must match the preflight selection, and the pointer must move away from the
invocation position before a segment can accept the drop. Releasing outside
cancels preflight and dismisses the wheel. Screen placement uses AppKit logical
coordinates and the display containing the pointer, including negative origins.
Fade transitions respect Reduce Motion. Processing writes validated separate
copies through the same worker as Studio.

Quick actions come from the inspected selection. Eligibility rules decide what
is safe (formats, alpha, colour profiles, count, PDF or image); a separate
ranking orders the eligible actions by relevance for that selection, pinned
favourites and how often each action was chosen, all stored only in local
preferences. The wheel shows up to six positions, all real: up to five actions, then
**File details** when there are fewer than five, and **More tools…** last. It
divides the whole ring between them and never draws an empty position. More tools… (absent when the bundle has no Studio) hands the selection to
Studio as an open-documents event, the same route as Finder’s Open With, so
Studio admits the files like a drop and suggests every compatible tool. HEIC
and AVIF photos rank JPEG first; several images rank Make PDF and Compress;
graphics rank lossless PNG and WebP; several PDFs offer Merge, one PDF offers
Compress and To images. Images mixed with PDFs go to Studio.

Documents, presentations, spreadsheets, data files, archives, audio and video
get quick actions too. Each non-picture file is first recognised by the
worker's `file_inspect`, and an action is offered only when its engine tool
reads every file in the selection: documents offer To PDF, To Word, Plain text
and (for several) Merge; presentations To PDF and an outline; workbooks To CSV
and To PDF; CSV To Excel, To JSON and Combine; JSON, YAML, TOML and XML Format
and conversions; archives Extract and To ZIP; audio To M4A, To WAV and Join;
video Audio only and To MP4. Any recognised selection can be zipped, and a
mix of kinds offers ZIP plus Studio. These run the engine tool with its
default settings; passwords and detailed options stay in Studio. **Other format…**
opens a menu of every writable format plus the quality preset. Right-clicking
a segment pins or unpins it; a dot marks pinned actions. The hub shows what the
hovered action will do.

### Conversion quality

Conversion never changes dimensions. Wirl’s preset (Settings → Wirl conversion
quality) applies per file: **Balanced** (default) encodes photos that were
already lossy (JPEG, HEIC, AVIF, JPEG 2000) as lossy WebP at quality 82 and
keeps graphics lossless; **High quality** uses 92; **Smaller files** uses 72
(JPEG 75) for every source; **Lossless where supported** keeps WebP lossless and
uses the highest JPEG/AVIF/HEIC quality. Earlier builds always wrote lossless
WebP, which stores a JPEG’s decoded pixels exactly: an 885 KB photo could become
a 4.8 MB WebP. Compression to a byte limit remains a separate action.

### Status notifications

One status panel appears at the top right of the display under the pointer.
It shows progress (with “n of m” for batches), then the output name, format,
dimensions and original → new size, including how much larger a file became.
Success and “Stopped” leave after five seconds; hovering pauses the timer and
the close button dismisses at once. Failures and partial failures stay until
dismissed and offer Details (and Open in Studio). A success that arrives while
another is visible joins it (“3 files are ready”). Open and Show in Finder act
on the verified outputs; dismissing never touches files. VoiceOver hears an
announcement for each result. The panel follows light/dark appearance through
system materials and fades without sliding when Reduce Motion is on.

### Setup and permissions

Setup appears on first launch and from the menu (Wirl Setup…) or Settings.
It asks only for what this design needs:

- **Files & Folders** (Desktop, Documents, Downloads): needed to save results
  beside originals there. Grant Access reads each folder once so macOS shows
  its own consent prompt; afterwards the same read reports the answer without a
  prompt, and a folder that was never asked about is never probed.
- **Login item** (optional): `SMAppService`, with Login Items approval when
  macOS requires it.
- **Finder Quick Action** (optional): the Services entry, with a link to
  Keyboard settings for a shortcut.

Global *mouse* monitoring and reading the drag pasteboard need no permission,
so Wirl does not request Accessibility, Input Monitoring, Automation, Screen
Recording or Full Disk Access. Statuses refresh whenever Filewirl becomes
active again (for example after returning from System Settings) and with
Check Again. Set Up Later leaves optional items off. Studio works with nothing
allowed. Physical consent-prompt acceptance on a clean account remains open.

Apple documents global event observation separately from destination drag data:
[mouse monitoring](https://developer.apple.com/documentation/appkit/nsevent/addglobalmonitorforevents(matching:handler:)),
[registering a destination](https://developer.apple.com/documentation/appkit/nsview/registerfordraggedtypes(_:)),
[the actual drop pasteboard](https://developer.apple.com/documentation/appkit/nsdragginginfo/draggingpasteboard).
The generation check is a Filewirl heuristic, not an OS guarantee of receiving
every drag-start event. File promises, virtual/cloud-only items without local
URLs, drags begun before observation starts, and private application drag
formats are not supported by automatic detection. The chooser and Finder
Service remain available when gesture observation is unavailable. Configuring
an OS keyboard shortcut for the Finder Service provides a keyboard alternative.

## Windows and Linux

Wirl is a small frameless window in the Studio app. It opens only when asked:
there are no global input hooks or drag observers. Studio works without it.

Closing the Studio window leaves Filewirl in the tray, from the same process:
click the icon (Windows) or choose Open Filewirl to return, and Quit Filewirl
to end it. Opening the app again shows the running window. Quitting while a job
runs cancels it cleanly. On Linux the tray is used only when the desktop runs a
status notifier host and the indicator library loads; otherwise closing the
window quits, after any job that is writing files has finished. The Linux and
Windows tray has not yet been exercised on a real desktop.

### Positions

Up to six positions, clockwise from the top. Five depend on the files' format,
family and count and on the encoders this computer has; the last is always
**More tools**, which opens Studio with the same files in the same order. The
wheel shows only real actions and divides the whole ring between them: with
two actions each takes half, with one it is a full ring. Number keys follow
the visible order. Nothing is drawn for a position with nothing to offer. Quick actions write
new copies beside the originals with safe defaults through the same worker as
Studio; actions that need settings (resize, crop, compress to a size, split,
organise, rotate pages, trim) open that Studio tool with the files loaded. The
rules are in `crates/core/src/wirl.rs`. The macOS host still has its own Swift
rules.

Keys: arrows move, 1 to 6 choose, Enter activates, Esc closes. A running
action continues if the window is closed, and can be cancelled. The window
follows Studio's light or dark choice and reduced motion. It is centred on the
cursor and kept inside that monitor's work area at its scale; under Wayland the
compositor decides the position. Wirl runs are not added to History.

### Entry points

`filewirl-studio --wirl <files>` shows Wirl. `--open [<tool>] <files>` (or bare
paths) opens Studio. `--` ends the options. A second launch hands its files to
the running app; launches within 0.4 seconds of each other are combined.

| System | Entry | Added by | Removed by |
| --- | --- | --- | --- |
| Windows | Explorer context menu (under “Show more options” on Windows 11) | NSIS installer, current user | Uninstaller |
| Windows | Send to ▸ Filewirl quick actions | NSIS installer | Uninstaller |
| Linux deb/rpm | Dolphin service menu; launcher “Quick actions” action | Package | Package manager |
| Linux, including AppImage | Nautilus script and Dolphin menu for one account; AppImage also gets a launcher entry | Studio Settings ▸ Wirl and startup | The same switch |

Explorer starts one process per selected file from the context menu and offers
it for at most 100 files; the arrival order there is not guaranteed. Send to
passes every file to one process and is bounded by the Windows command-line
length. Moving an AppImage breaks its entries until the switch is turned off
and on. No `IExplorerCommand` extension or Nautilus Python extension is shipped.

### Notifications

Processing completed, batch completed, failed and update available, each
switchable in Settings, shown only while no Filewirl window is in front and
never containing file names. One per run; each release is announced once.

On macOS these come from Studio through UserNotifications. macOS asks for
permission the first time one would be shown, or when a switch is turned on, and
Settings says when they are refused in System Settings. They need the packaged
app. The menu-bar Wirl keeps its own status panel and posts no notification.

### Not verified

None of this has been run on Windows or Linux. Unit tests (action rules,
argument parsing, hand-off, window placement, Linux entry files), the browser
contract check `scripts/check-wirl.mjs` and an ignored test that runs the quick
actions through the real worker passed on macOS only. Still open on real
desktops: the transparent window, focus and placement, mixed-DPI monitors,
single-instance forwarding, the installer hooks, package desktop entries,
Nautilus and Dolphin menus, notifications and screen readers. The packaging
workflow has new checks for the installed entries that have not run yet.

## macOS hand-off to a tool

Wirl opens Studio with an open-documents event. The host first writes
`handoff.json` to Studio's data folder with the selected tool or a catalogue
request. Studio consumes the note when the files arrive and ignores notes over
30 seconds old. The note contains no file paths. More tools opens the matching
category or the grouped workspace for mixed selections.

## Evidence boundaries

Swift checks exercise observation lifecycle, fresh generations, modifier modes,
URL admission, cancellation, selection actions and geometry. The macOS runtime
suite separately exercises UI-to-worker processing. Synthetic events and unit
tests do not establish physical Finder dragging, every monitor arrangement or
OS permission consent. Those acceptance items remain open.
