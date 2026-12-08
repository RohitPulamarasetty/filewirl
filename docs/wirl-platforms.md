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
preferences. The wheel always has six positions: up to five actions, then
**File details** and empty, inert positions where a selection has fewer. The
sixth is **More tools…** (disabled when the bundle has no Studio): it hands the selection to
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

## Windows

The processing core has platform-specific filesystem support, but the Wirl host
has not been implemented or runtime-tested. Windows OLE
[RegisterDragDrop](https://learn.microsoft.com/en-us/windows/win32/api/ole2/nf-ole2-registerdragdrop)
registers a destination window. It does not by itself provide a desktop-wide
file-drag-start event. A Windows implementation needs a native destination,
per-monitor DPI handling, tray and keyboard invocation, plus validated shell
integration for automatic invocation. A mouse hook alone must not be presented
as proof that the current drag contains files. No Windows Wirl support or
installer is claimed.

Planned setup on Windows: no elevation and no global hooks by default. Setup
offers the Explorer context-menu entry (per-user registration), start at login
(per-user Run key or Startup task), the tray icon, and a hotkey that opens a
drop surface. Controlled Folder Access may block saving into protected
folders; setup explains how to allow Filewirl there instead of disabling it.

## Linux

No native Wirl host or installer is verified. Under the standard
[Wayland data-device protocol](https://wayland.freedesktop.org/docs/html/apa.html#protocol-spec-wl_data_device),
a destination receives drag offers when the drag enters one of its surfaces.
There is no portable global file-drag-start notification for another client's
drag. A supported alternative needs explicit invocation of a real drop surface
and a compositor-supported shortcut or desktop integration. Automatic behaviour
would require separately supported compositor integration. X11 and individual
file-manager extensions need independent implementations and runtime acceptance;
they must not be described as universal Linux support.

Planned setup on Linux: XDG autostart for login start, a tray icon through
StatusNotifierItem where the desktop supports it, a desktop-file action for
file managers that honour it, and a compositor or desktop shortcut that opens
the drop surface. Flatpak builds request file access through the document
portal rather than broad filesystem permissions.

## Evidence boundaries

Swift checks exercise observation lifecycle, fresh generations, modifier modes,
URL admission, cancellation, selection actions and geometry. The macOS runtime
suite separately exercises UI-to-worker processing. Synthetic events and unit
tests do not establish physical Finder dragging, every monitor arrangement or
OS permission consent. Those acceptance items remain open.
