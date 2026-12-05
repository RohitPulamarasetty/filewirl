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

Quick actions come from the inspected selection (formats, alpha, colour
profiles, count) and are capped at seven. When the bundle includes Studio, the
last slot is always **More tools…**: it hands the selection to Studio as an
open-documents event, the same route as Finder’s Open With, so Studio admits
the files like a drop and suggests every compatible tool. Unit tests cover the
action list; delivery to a running and to a closed Studio uses the existing
open-documents handler.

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

## Evidence boundaries

Swift checks exercise observation lifecycle, fresh generations, modifier modes,
URL admission, cancellation, selection actions and geometry. The macOS runtime
suite separately exercises UI-to-worker processing. Synthetic events and unit
tests do not establish physical Finder dragging, every monitor arrangement or
OS permission consent. Those acceptance items remain open.
