import AppKit

var checks = 0
@MainActor
func check(_ condition: @autoclosure () -> Bool, _ message: String) {
  precondition(condition(), message)
  checks += 1
}
// test-macos.sh names the run so it can remove the empty preference files
// macOS leaves behind after a suite's domain is removed.
let testRun = ProcessInfo.processInfo.environment["FILEWIRL_TEST_RUN"] ?? UUID().uuidString
let suite = "filewirl-appearance-tests-" + testRun
let defaults = UserDefaults(suiteName: suite)!
defer { defaults.removePersistentDomain(forName: suite) }
check(FilewirlTheme.stored(in: defaults) == .system, "First launch follows system appearance")
check(FilewirlTheme.system.appearance == nil, "System must inherit live AppKit appearance")
check(FilewirlTheme.light.appearance?.name == .aqua, "Light resolves to Aqua")
check(FilewirlTheme.dark.appearance?.name == .darkAqua, "Dark resolves to Dark Aqua")
for legacy in [false, true] {
  defaults.set(legacy, forKey: "darkAppearance")
  check(
    FilewirlTheme.stored(in: defaults) == (legacy ? .dark : .light),
    "Preserve explicit legacy appearance choices")
}
for theme in FilewirlTheme.allCases {
  defaults.set(theme.rawValue, forKey: "appearance")
  check(FilewirlTheme.stored(in: defaults) == theme, "Saved theme overrides legacy setting")
}
defaults.set("unknown", forKey: "appearance")
check(FilewirlTheme.stored(in: defaults) == .system, "Invalid appearance safely follows macOS")

let screens = [
  NSRect(x: 0, y: 0, width: 1440, height: 850),
  NSRect(x: -1920, y: 120, width: 1920, height: 1080),
  NSRect(x: 0, y: -600, width: 800, height: 600),
  NSRect(x: 0, y: 0, width: 320, height: 240),
]
for screen in screens {
  for point in [
    NSPoint(x: screen.minX, y: screen.minY), NSPoint(x: screen.maxX, y: screen.maxY),
    NSPoint(x: screen.midX, y: screen.midY),
  ] {
    let frame = WirlGeometry.frame(at: point, inside: screen)
    check(screen.contains(frame), "Wirl must remain inside each display's usable coordinates")
    check(frame.width == frame.height, "Wirl stays circular on small displays")
  }
}
for count in 1...7 {
  for index in 0..<count {
    let angle = CGFloat(index) * 2 * .pi / CGFloat(count)
    let point = NSPoint(x: sin(angle) * 150, y: cos(angle) * 150)
    check(
      WirlGeometry.sector(at: point, center: .zero, count: count, inner: 78, outer: 215) == index,
      "Each action center hits its own sector")
  }
}
for point in [NSPoint.zero, NSPoint(x: 77, y: 0), NSPoint(x: 216, y: 0)] {
  check(
    WirlGeometry.sector(at: point, center: .zero, count: 6, inner: 78, outer: 215) == nil,
    "Cancel hub and outside must not trigger actions")
}
func info(_ format: String, alpha: Bool = false, icc: Bool = false, editable: Bool = false)
  -> ImageInfo
{
  ImageInfo(
    format: format, width: 100, height: 100, bytes: 1000, hasAlpha: alpha, hasIccProfile: icc,
    colourEditable: !icc || editable)
}
func titles(_ infos: [ImageInfo]) -> [String] { WirlAction.eligible(infos).map(\.title) }
check(titles([]).isEmpty, "No actions without an inspected selection")
check(WirlAction.forSelection([], studio: true).isEmpty, "No Studio action without a selection")
check(
  WirlAction.forSelection([info("png"), info("jpeg")], studio: true).last?.title == "More tools…",
  "With Studio bundled, the last slot opens the selection in Studio")
check(
  WirlAction.forSelection([info("png"), info("jpeg")], studio: true).count <= 7,
  "More tools keeps the wheel at seven actions")
check(
  WirlAction.forSelection([info("svg")], studio: true).map(\.title).prefix(2) == ["PNG", "WebP"],
  "Artwork ranks lossless destinations first")
check(
  WirlAction.forSelection([info("png"), info("jpeg")]).prefix(2).map(\.title) == ["Make PDF", "Compress…"],
  "Several photos rank Make PDF and Compress first")
check(titles([info("png"), info("jpeg")]).contains("Combine"), "Several images can be combined")
check(!titles([info("png")]).contains("Combine"), "One image cannot be combined")
check(
  !titles([info("png"), info("png", icc: true)]).contains("Combine"),
  "Profiled images are not combined without colour management")
check(titles([info("svg"), info("png")]).contains("Combine"), "SVG artwork can be combined")
check(!titles([info("webp")]).contains("WebP"), "Hide redundant lossless format conversion")
check(
  !titles([info("png", alpha: true, icc: true)]).contains("JPEG"),
  "Profiled alpha must not be flattened without colour management")
check(
  !titles([info("png", icc: true)]).contains("Resize…"),
  "Profiled resizing requires a colour managed engine")
check(
  !titles([info("jpeg")]).contains("Metadata"),
  "Do not advertise lossless metadata removal through JPEG reencoding")
check(
  titles([info("png"), info("webp")]).contains("PNG"), "Mixed selection exposes common conversion")
check(
  !titles([info("png"), info("png", alpha: true, icc: true)]).contains("Compress…"),
  "One unsupported file disables a lossy batch action")
check(
  titles([info("svg")]) == ["JPEG", "WebP", "PNG", "Make PDF", "Other format…"],
  "SVG offers only actual raster destinations")
check(!titles([info("png"), info("svg")]).contains("Rotate 90°"), "A mixed SVG batch cannot request SVG output")
let process = ActiveProcess()
process.cancel()
do {
  try process.install(Process())
  fatalError("Cancellation before startup must prevent a child launch")
} catch is CancellationError { checks += 1 }

check(titles([info("png")]).contains("Crop…"), "Wirl exposes cropping for supported images")
check(
  titles([info("png", icc: true)]).contains("Crop…"),
  "Pixel cropping preserves profiled colour samples")
check(
  titles([info("jpeg"), info("png"), info("webp")]).contains("Crop…"),
  "Mixed batches retain crop access")
check(
  cropRegion(["2", "3", "10", "7"], width: 20, height: 10)?["height"] == 7,
  "Crop accepts the exact lower edge")
for fields in [
  ["-1", "0", "1", "1"], ["0", "0", "0", "1"], ["20", "0", "1", "1"], ["0", "9", "1", "2"],
  ["0", "0", "99999999999999999999999999", "1"], ["x", "0", "1", "1"],
] {
  check(cropRegion(fields, width: 20, height: 10) == nil, "Invalid crop coordinates are rejected")
}

// These providers test observation ownership without registering OS hooks.
var installed = 0
var removed = 0
var dragReads = 0
let monitor = DragMonitor(
  install: { _ in
    installed += 1
    return UUID()
  },
  remove: { _ in removed += 1 },
  changeCount: {
    dragReads += 1
    return 42
  })
check(
  installed == 0 && dragReads == 0, "Construction must not observe input or access the drag board")
check(monitor.setEnabled(false), "The disabled preference can be applied")
check(installed == 0 && dragReads == 0, "Disabled gestures must not register observation")
check(monitor.setEnabled(true) && monitor.enabled, "Explicit opt-in installs observation")
check(installed == 1 && dragReads == 1, "Start owns one observer and one baseline read")
check(monitor.setEnabled(true) && installed == 1, "Repeated enable must not duplicate observers")
check(monitor.setEnabled(false) && !monitor.enabled, "Disable stops observation")
check(
  removed == 1 && dragReads == 1, "Disable releases the observer without reading the drag board")
check(monitor.setEnabled(false) && removed == 1, "Repeated disable must not remove twice")
check(monitor.setEnabled(true) && installed == 2, "Re-enable creates a fresh observer")
monitor.setEnabled(false)
check(removed == 2, "Re-enabled observation is also released")
for mode in WirlDragMode.allCases {
  for pressed in [false, true] {
    for shifted in [false, true] {
      check(mode.acceptsDrag(mousePressed: pressed, shiftPressed: shifted)
        == (pressed && (mode == .automatic || (mode == .shift && shifted))),
        "Preflight and observation use the same modifier and mouse-release policy")
    }
  }
}
// A fresh drag-board generation is required even in automatic mode.
check(WirlDragMode.stored(in: defaults) == .off, "Drag observation is opt-in")
defaults.set(true, forKey: "shiftGesture")
check(WirlDragMode.stored(in: defaults) == .shift, "Migrate the existing Shift preference")
defaults.set("automatic", forKey: "wirlDragMode")
check(WirlDragMode.stored(in: defaults) == .automatic, "Persist automatic mode")
defaults.set("invalid", forKey: "wirlDragMode")
check(WirlDragMode.stored(in: defaults) == .off, "Unknown modes must not install observation")
var generation = 10
var held = true
var shift = false
var payload = [URL(fileURLWithPath: "/tmp/filewirl-gesture.png")]
var fileReads = 0
var gestures = 0
var endings: [Bool] = []
let automatic = DragMonitor(install: { _ in UUID() }, remove: { _ in },
  changeCount: { generation }, readFiles: { fileReads += 1; return payload },
  mousePressed: { held }, shiftPressed: { shift })
automatic.onGesture = { _ in gestures += 1 }
automatic.onEnd = { endings.append($0) }
check(automatic.setMode(.automatic), "Automatic mode installs a native observer")
automatic.event(.leftMouseDown)
automatic.poll()
check(gestures == 0 && fileReads == 0, "Old drag-board contents never trigger Wirl")
generation += 1
automatic.poll()
automatic.poll()
check(gestures == 1 && fileReads == 1, "Automatic mode activates once without Shift")
held = false
automatic.poll()
check(endings == [true], "Mouse release ends the active gesture")
held = true
automatic.event(.leftMouseDown)
automatic.poll()
check(gestures == 1, "A second drag cannot reuse the previous payload")
generation += 1
payload = [URL(string: "https://example.invalid/image.png")!]
automatic.poll()
check(gestures == 1, "Non-file drags are rejected")
payload = []
automatic.poll()
check(gestures == 1, "Empty selections do not launch preflight")
automatic.setMode(.shift)
automatic.event(.leftMouseDown)
generation += 1
payload = [URL(fileURLWithPath: "/tmp/filewirl.png")]
automatic.poll()
check(gestures == 1, "Shift mode waits for the modifier")
shift = true
automatic.poll()
check(gestures == 2, "Shift mode activates on fresh file data with Shift")
shift = false
automatic.poll()
check(endings == [true, false], "Releasing Shift cancels the gesture")
automatic.setMode(.automatic)
automatic.event(.leftMouseDown)
generation += 1
automatic.poll()
check(gestures == 3, "Switching modes begins a new observed session")
automatic.setMode(.off)
check(endings == [true, false, false] && !automatic.enabled,
  "Turning Wirl off cancels the active gesture and stops observing")
let unavailable = DragMonitor(
  install: { _ in nil }, remove: { _ in fatalError("No observer to remove") }, changeCount: { 0 })
check(
  !unavailable.setEnabled(true) && !unavailable.enabled,
  "Failed registration must not claim the gesture is enabled")
check(
  resizeOptions(mode: 0, width: "1200", height: "", percent: "", allowUpscale: false)?["width"]
    as? Int == 1200, "Fit width remains available")
check(
  resizeOptions(mode: 0, width: "1200", height: "800", percent: "", allowUpscale: false)?["height"]
    as? Int == 800, "Fit accepts two bounds")
check(
  resizeOptions(mode: 1, width: "1200", height: "800", percent: "", allowUpscale: false)?[
    "keep_aspect"] as? Bool == false, "Exact size explicitly disables proportions")
check(
  resizeOptions(mode: 2, width: "", height: "", percent: "50", allowUpscale: false)?[
    "resize_percent"] as? Int == 50, "Percentage is serialized")
check(
  resizeOptions(mode: 2, width: "", height: "", percent: "200", allowUpscale: true)?[
    "allow_upscale"] as? Bool == true, "Enlargement is explicit")
for (mode, w, h, p) in [
  (1, "10", "", ""), (0, "0", "10", ""), (0, "16385", "", ""), (2, "", "", "0"), (2, "", "", "200"),
  (2, "", "", "50.5"), (9, "1", "1", "1"),
] {
  check(
    resizeOptions(mode: mode, width: w, height: h, percent: p, allowUpscale: false) == nil,
    "Invalid native resize settings are rejected")
}

check(
  titles([info("png", icc: true, editable: true)]).contains("Resize…"),
  "Supported RGB profiles expose managed resizing")
check(
  titles([info("png", alpha: true, icc: true, editable: true)]).contains("JPEG"),
  "Supported profiled alpha exposes managed JPEG backgrounds")

check(!titles([info("gif")]).contains("Resize…"), "GIF gestures do not silently quantize resized alpha")
check(
  titles([info("gif")]) == ["JPEG", "WebP", "PNG", "Make PDF", "Other format…", "Compress…"],
  "Static GIF quick actions expose tested conversion and target-size routes")
check(!titles([info("ico")]).contains("Rotate 90°"), "ICO gestures do not silently discard other representations through same-format edits")
check(
  WirlAction.eligible([info("ico")]).filter({ if case .convert = $0.kind { true } else { false } })
    .allSatisfy({ $0.detail.contains("largest image") }),
  "ICO conversion gestures state their representation policy")

for mode in [0,1] {
  let setting = compressionOptions(mode: mode, kilobytes: "9.001", maximum: "80", minimum: "35", downscale: true)
  check(setting?.format == (mode == 0 ? "jpeg" : "webp"), "Compression output follows the native format choice")
  check(setting?.options["target_bytes"] as? Int == 9001, "Native KB is converted to exact bytes")
  check(setting?.options["allow_downscale"] as? Bool == true, "Downscaling is explicit")
}
for size in ["0", "nan", "inf", "0.0001", "134217.729"] {
  check(compressionOptions(mode: 1, kilobytes: size, maximum: "80", minimum: "40", downscale: false) == nil, "Invalid native size cannot reach the worker")
}
check(compressionOptions(mode: 1, kilobytes: "0.001", maximum: "1", minimum: "1", downscale: false)?.options["target_bytes"] as? Int == 1, "One-byte targets are valid requests, even if no image can fit")
check(compressionOptions(mode: 1, kilobytes: "1", maximum: "40", minimum: "80", downscale: false) == nil, "Impossible native quality ranges are rejected")
let offered = compressionOptions(mode: 0, kilobytes: compressionDefaults.kilobytes, maximum: compressionDefaults.maximum, minimum: compressionDefaults.minimum, downscale: compressionDefaults.downscale)?.options
check(offered?["target_bytes"] as? Int == 1_000_000 && offered?["allow_downscale"] as? Bool == true, "The size limit offered first fits a phone photo")
for link in ["filewirl://settings", "filewirl://settings/"] {
  check(isWirlSettingsLink(URL(string:link)!), "Only a fixed preferences link opens native settings")
}
for link in ["https://settings", "filewirl://convert", "filewirl://settings/files", "filewirl://settings?mode=automatic", "filewirl://settings#dark", "filewirl://user@settings", "filewirl://settings:123"] {
  check(!isWirlSettingsLink(URL(string:link)!), "A settings link cannot carry file paths or mutations")
}

for count in 1...7 {
  for number in 1...count {
    check(WirlGeometry.shortcutIndex(String(number), count: count) == number - 1,
      "Wirl number shortcuts map to the visible operation order")
  }
  for value in ["0", "8", "9", "10", "-1", "x", "", " "] {
    check(WirlGeometry.shortcutIndex(value, count: count) == nil,
      "Unavailable number shortcuts cannot activate an operation")
  }
}


// Adaptive ranking, favourites and the wheel's size limit.
for selection in [[info("png")], [info("jpeg")], [info("heif")], [info("png"), info("jpeg"), info("webp")]] {
  let actions = WirlAction.forSelection(selection, studio: true)
  check(actions.count <= WirlAction.wheelSlots, "The wheel shows a limited number of actions")
  check(actions.last?.title == "More tools…", "More tools always closes the wheel")
  check(Set(actions.map(\.id)).count == actions.count, "No action appears twice")
}
check(
  WirlAction.forSelection([info("heif")]).first?.title == "JPEG",
  "iPhone photos rank JPEG first")
check(
  WirlAction.forSelection([info("png")]).map(\.title) != WirlAction.forSelection([info("jpeg")]).map(\.title),
  "Different file types get different quick actions")
let pinned = WirlPreferences(favourites: ["rotate"])
check(
  WirlAction.forSelection([info("jpeg")], preferences: pinned).first?.id == "rotate",
  "A favourite moves to the first slot")
let used = WirlPreferences(usage: ["crop": 15])
check(
  WirlAction.forSelection([info("png")], preferences: used).prefix(3).contains(where: { $0.id == "crop" }),
  "Frequently used actions rise")
check(
  WirlAction.forSelection([], pdfs: [PdfInfo(pages: 3, bytes: 10), PdfInfo(pages: 2, bytes: 10)])
    .map(\.title) == ["Merge"],
  "Several PDFs offer Merge, never a merged 'compress'")
check(
  WirlAction.forSelection([], pdfs: [PdfInfo(pages: 3, bytes: 10)], studio: true).map(\.title)
    == ["Compress", "Sign…", "To images", "Split…", "Organise…", "More tools…"],
  "One PDF offers compression, page images, page tools in Studio and Studio itself")
check(
  WirlAction.forSelection([info("png")], pdfs: [PdfInfo(pages: 1, bytes: 1)]).map(\.title) == ["ZIP"],
  "Mixed images and PDFs can only be archived")

// Documents, sheets, data, archives and media get their own quick actions.
func file(_ family: String, _ format: String) -> FileInfo { FileInfo(family: family, format: format, bytes: 10) }
func offered(_ files: [FileInfo], mediaEngine: Bool = true) -> [String] {
  WirlAction.forSelection([], files: files, studio: true, mediaEngine: mediaEngine, openEngine: true).map(\.id)
}
let screenRecording = FileInfo(family: "video", format: "mov", bytes: 10, silent: true)
check(offered([file("video", "mov")]).first == "video.audio", "A video with sound offers it first")
check(!offered([screenRecording]).contains("video.audio"), "A video without sound is not offered its sound")
check(!offered([screenRecording, file("video", "mov")]).contains("video.audio"), "One silent video would stop the whole action")
let movingGIF = FileInfo(family: "image", format: "gif", bytes: 10, animated: true)
check(offered([movingGIF]) == ["gif.edit", "gif.frames", "files.zip", "studio"], "A moving GIF opens in its own tools")
check(offered([movingGIF], mediaEngine: false) == ["gif.frames", "files.zip", "studio"], "Editing a GIF needs the media engine")
check(offered([movingGIF, movingGIF]) == ["files.zip", "studio"], "Several moving pictures can be archived")
func fileTitles(_ files: [FileInfo], studio: Bool = false) -> [String] {
  WirlAction.forSelection([], files: files, studio: studio).map(\.title)
}
check(fileTitles([file("document", "docx")]).first == "To PDF", "A Word document offers PDF first")
check(!fileTitles([file("document", "docx")]).contains("To Word"), "No same-format Word conversion")
check(fileTitles([file("document", "md"), file("document", "docx")]).prefix(2) == ["To PDF", "Merge"], "Several documents merge into one PDF")
check(fileTitles([file("presentation", "pptx")], studio: true).last == "More tools…", "Slides keep Studio last")
check(fileTitles([file("spreadsheet", "xlsx")]).first == "To CSV", "Workbooks offer CSV")
let table = file("spreadsheet", "csv")  // the family the engine reports
check(fileTitles([table]) == ["To Excel", "To JSON", "To PDF", "ZIP"], "A CSV is not converted to CSV")
check(fileTitles([table, table]).contains("Combine"), "Several CSV files combine")
check(!fileTitles([table, file("spreadsheet", "xlsx")]).contains("To CSV"), "Nor one beside a workbook")
check(fileTitles([file("data", "json")]).first == "Format" && !fileTitles([file("data", "json")]).contains("To JSON"), "JSON formats without a same-format conversion")
check(fileTitles([file("archive", "7z")]).prefix(2) == ["Extract", "To ZIP"], "A 7z archive extracts first")
check(!fileTitles([file("archive", "zip")]).contains("ZIP") && !fileTitles([file("archive", "zip")]).contains("To ZIP"), "A ZIP is never zipped again")
check(fileTitles([file("archive", "gz")]) == ["Extract"], "A single .gz only extracts")
check(fileTitles([file("audio", "flac"), file("audio", "wav")]).contains("Join"), "Several tracks join")
check(fileTitles([file("audio", "m4a")]).first == "To WAV", "M4A is not converted to itself")
check(fileTitles([file("video", "mov")]).first == "Audio only", "Video offers its soundtrack first")
check(!fileTitles([file("video", "mkv")]).contains("To MP4"), "MKV isn't offered a conversion the engine can't read")
func engineTitles(_ format: String) -> [String] {
  WirlAction.forSelection([], files: [file("video", format)], mediaEngine: true).map(\.title)
}
for format in ["mkv", "webm", "avi"] {
  check(engineTitles(format).contains("To MP4") && engineTitles(format).contains("Thumbnail"), "The media engine converts \(format) and saves a frame")
}
check(!engineTitles("webm").contains("To WebM") && engineTitles("mp4").contains("To WebM"), "No same-format WebM conversion")
check(!engineTitles("avi").contains("Audio only"), "AVI soundtracks aren't offered")
check(!fileTitles([file("video", "mov")]).contains("Thumbnail"), "Frames need the media engine")
func openTitles(_ format: String) -> [String] {
  WirlAction.forSelection([], files: [file("video", format)], mediaEngine: true, openEngine: true).map(\.title)
}
check(!openTitles("mkv").contains("To MP4") && openTitles("mkv").contains("Thumbnail"), "An open engine reads MKV but can't write MP4")
check(openTitles("mov").contains("To MP4"), "Apple's converter still writes MP4 beside an open engine")
check(!openTitles("mp4").contains("Thumbnail") && !openTitles("mp4").contains("To GIF"), "An open engine can't read H.264 MP4")
check(fileTitles([file("document", "docx"), file("audio", "mp3")]) == ["ZIP"], "Mixed kinds can still be zipped")
check(fileTitles([file("other", "bin")]) == ["ZIP"], "Unknown files can only be archived")
check(WirlAction.forSelection([info("png")], files: [file("document", "docx")]).map(\.title) == ["ZIP"], "Pictures mixed with documents can only be archived")
check(
  WirlAction.forSelection([], pdfs: [PdfInfo(pages: 0, bytes: 10, damaged: true)], studio: true).map(\.title)
    == ["Repair", "More tools…"], "A damaged PDF offers repair and nothing that needs its pages")
check(fileTitles([file("other", "srt")], studio: true) == ["To VTT", "Shift timing…", "ZIP", "More tools…"], "Subtitle files convert and shift")
check(fileTitles([file("other", "part"), file("other", "part")]).first == "Join parts", "Numbered parts join")
check(fileTitles([file("other", "part")]) == ["ZIP"], "One part cannot be joined")
check(WirlAction.isNumberedPart("001") && !WirlAction.isNumberedPart("1") && !WirlAction.isNumberedPart("7z"), "Part extensions")
check(fileTitles([file("document", "epub")]).first == "To PDF", "Ebooks convert to PDF")
check(fileTitles([file("document", "txt")], studio: true).contains("QR codes…"), "Text offers codes")
check(fileTitles([file("audio", "wav")], studio: true).contains("Trim…"), "One track can be trimmed")
check(
  WirlAction.forSelection([], files: [file("video", "mp4"), file("other", "srt")], studio: true, mediaEngine: true)
    .first?.title == "Add subtitles…", "A video and its subtitles go together")
check(
  WirlAction.forSelection([], files: [file("video", "mp4"), file("audio", "mp3")], studio: true, mediaEngine: true)
    .first?.title == "Add audio…", "A video can take a recording's sound")
let resetDefaults = UserDefaults(suiteName: "filewirl-quality-tests-\(ProcessInfo.processInfo.environment["FILEWIRL_TEST_RUN"] ?? "local")")!
resetDefaults.set("high", forKey: "wirlQuality")
resetDefaults.set("dark", forKey: "appearance")
resetDefaults.set(["convert.webp"], forKey: "wirlFavourites")
resetDefaults.set("automatic", forKey: "wirlDragMode")
WirlPreferences.reset(in: resetDefaults)
check(
  WirlQuality.stored(in: resetDefaults) == .balanced && FilewirlTheme.stored(in: resetDefaults) == .system
    && WirlPreferences.stored(in: resetDefaults).favourites.isEmpty && WirlDragMode.stored(in: resetDefaults) == .off,
  "Reset returns the Wirl preferences to their defaults")
for files in [[file("document", "epub")], [file("spreadsheet", "numbers")], [file("data", "xml")]] {
  for action in WirlAction.forSelection([], files: files) {
    if case .fileTool(let tool, _) = action.kind, tool != "archive-create" {
      check(files.allSatisfy { WirlAction.reads[tool]?.contains($0.format) == true }, "\(action.title) accepts \(files[0].format)")
    }
  }
}

// The wheel always has six positions, More tools last, and invents nothing.
let selections: [[WirlAction]] = [
  WirlAction.forSelection([info("png"), info("jpeg")], studio: true),
  WirlAction.forSelection([], pdfs: [PdfInfo(pages: 3, bytes: 10)], studio: true),
  WirlAction.forSelection([], files: [file("archive", "gz")], studio: true),
  WirlAction.forSelection([info("png")], pdfs: [PdfInfo(pages: 1, bytes: 1)], studio: true),
]
for actions in selections {
  let slots = WirlAction.wheel(actions, studio: true)
  check(slots.count >= 2 && slots.count <= 6, "Between two and six positions")
  check(slots.last?.title == "More tools…", "More tools is last")
  check(slots.filter { $0.id == "studio" }.count == 1, "Studio appears once")
  let real = actions.filter { $0.id != "studio" }
  check(slots.prefix(real.count).map(\.id) == real.map(\.id), "Ranked actions keep their order")
}
let sparse = WirlAction.wheel(selections[1], studio: true)
check(sparse.map(\.title) == ["Compress", "Sign…", "To images", "Split…", "Organise…", "More tools…"], "Page tools open in Studio")
let merge = WirlAction.wheel(
  WirlAction.forSelection([], pdfs: [PdfInfo(pages: 3, bytes: 10), PdfInfo(pages: 2, bytes: 10)], studio: true), studio: true)
check(merge.map(\.title) == ["Merge", "Organise…", "File details", "More tools…"], "One detail view, then More tools, no empty positions")
let alone = WirlAction.wheel(WirlAction.forSelection([], files: [file("archive", "gz")]), studio: false)
check(!alone.isEmpty && !alone.contains { $0.id == "studio" }, "Without Studio there is no More tools position")

// Encoding presets: photos never become lossless WebP by default.
check(
  WirlQuality.balanced.options(to: "webp", source: "jpeg")["webp_compression"] as? String == "lossy",
  "A JPEG converts to lossy WebP by default")
check(
  (WirlQuality.balanced.options(to: "webp", source: "jpeg")["quality"] as? Int) == 82,
  "Balanced WebP quality is 82")
check(WirlQuality.balanced.options(to: "webp", source: "png").isEmpty, "PNG graphics stay lossless")
check(WirlQuality.lossless.options(to: "webp", source: "jpeg").isEmpty, "Lossless preset is lossless")
check(
  WirlQuality.smaller.options(to: "webp", source: "png")["webp_compression"] as? String == "lossy",
  "Smaller files encodes graphics lossily too")
check(
  (WirlQuality.high.options(to: "jpeg", source: "png")["quality"] as? Int) == 92,
  "High quality JPEG")
check(WirlQuality.balanced.options(to: "png", source: "jpeg").isEmpty, "PNG has no quality")
let qualitySuite = "filewirl-quality-tests-" + testRun
let qualityDefaults = UserDefaults(suiteName: qualitySuite)!
check(WirlQuality.stored(in: qualityDefaults) == .balanced, "Balanced is the default preset")
qualityDefaults.set("bogus", forKey: "wirlQuality")
check(WirlQuality.stored(in: qualityDefaults) == .balanced, "Unknown presets fall back to Balanced")
qualityDefaults.removePersistentDomain(forName: qualitySuite)

// Completion notifications.
func converted(_ input: UInt64, _ output: UInt64, _ name: String = "a.webp") -> ConvertedFile {
  ConvertedFile(input: "/x/a.jpg", output: "/x/" + name, inputBytes: input, outputBytes: output, width: 40, height: 30)
}
var outcome = FeedbackOutcome(results: [converted(885_000, 600_000)])
check(outcome.kind == .success && outcome.autoDismisses, "Success leaves on its own")
check(outcome.sizeLine?.contains("WEBP") == true, "The format is shown")
check(outcome.sizeLine?.contains("32% smaller") == true, "Size reduction is reported")
check(outcome.detail == "a.webp", "The output name is shown")
let grown = FeedbackOutcome(results: [converted(885_000, 4_800_000)])
check(grown.sizeLine?.contains("5.4× larger") == true && grown.grewNoticeably, "Growth is reported honestly")
let failed = FeedbackOutcome(failures: ["a.png: broken"])
check(failed.kind == .failure && !failed.autoDismisses, "Errors stay until dismissed")
let partial = FeedbackOutcome(results: [converted(1, 1)], failures: ["b: bad"])
check(partial.kind == .partial && !partial.autoDismisses, "Partial failures stay until dismissed")
var noticed = converted(100, 50)
noticed.notices = ["2 links were skipped."]
let leftOut = FeedbackOutcome(results: [noticed])
check(leftOut.kind == .success && !leftOut.autoDismisses, "A result with something left out stays on screen")
check(leftOut.report == "2 links were skipped.", "What was left out can be read")
let many = FeedbackOutcome(failures: (1...40).map { "file-\($0): broken" })
check(many.report.split(separator: "\n").count == 40, "Every failure is listed")
check(FeedbackOutcome(cancelled: true).kind == .cancelled, "Cancellation is its own state")
check(
  FeedbackOutcome(results: [converted(1, 1)], cancelled: true).kind == .cancelled,
  "Stopping after some files reports cancellation and keeps the finished files")
outcome.absorb(FeedbackOutcome(results: [converted(100, 50, "b.webp")]))
check(outcome.title == "2 files are ready" && outcome.detail == "a.webp, b.webp", "Successes group")
check(FeedbackOutcome.change(from: 100, to: 100) == "same size", "Equal sizes")
let area = NSRect(x: -1920, y: 0, width: 1920, height: 1080)
let placed = FeedbackGeometry.frame(size: NSSize(width: 360, height: 110), in: area)
check(area.contains(placed) && placed.maxX == area.maxX - 14, "Notification sits inside the pointer's display")
let tiny = FeedbackGeometry.frame(size: NSSize(width: 360, height: 110), in: NSRect(x: 0, y: 0, width: 300, height: 90))
check(tiny.width <= 272 && tiny.height <= 62, "Notification shrinks on tiny displays")
let taller = FeedbackGeometry.resized(placed, toHeight: 126)
check(taller.maxY == placed.maxY && taller.height == 126, "A taller result grows down from the same top edge")
check(taller.minX == placed.minX && taller.width == placed.width, "A new height leaves the card where it is")
check(FeedbackGeometry.resized(taller, toHeight: 110) == placed, "The card returns to its first frame")
// A job that ends while its card still slides in: the card grows to the result.
@MainActor
func runLoop(for seconds: TimeInterval) { RunLoop.main.run(until: Date().addingTimeInterval(seconds)) }
for wait in [0.0, 0.05, 0.15] {
  let card = FeedbackPanel()
  card.processing(file: "a.docx", stage: "Converting…") {}
  runLoop(for: wait)
  let top = card.frame.maxY
  card.finished(FeedbackOutcome(results: [converted(100, 50, "a.pdf")]))
  // Past the end of both animations, so a late one cannot put the old frame back.
  runLoop(for: 0.6)
  let needed = card.contentView!.fittingSize.height
  check(abs(card.frame.height - needed) < 1, "After \(wait) s the card is \(card.frame.height) high and needs \(needed)")
  check(abs(card.frame.maxY - top) < 1, "The card keeps its top edge")
  card.close()
}
// A display that goes away must not take a card with it: errors stay until closed.
do {
  let card = FeedbackPanel()
  card.finished(FeedbackOutcome(results: [], failures: ["a.pdf: damaged"]))
  runLoop(for: 0.4)
  let seen = { NSScreen.screens.contains { $0.visibleFrame.contains(card.frame) } }
  let first = card.frame
  NotificationCenter.default.post(name: NSApplication.didChangeScreenParametersNotification, object: nil)
  check(card.frame == first, "A card that is still in view stays where it is")
  card.setFrame(card.frame.offsetBy(dx: 90_000, dy: 0), display: false)
  NotificationCenter.default.post(name: NSApplication.didChangeScreenParametersNotification, object: nil)
  runLoop(for: 0.1)
  check(seen(), "A card left outside every display comes back")
  card.close()
}
// Studio-only PDF actions follow the shared rules.
let onePDF = PdfInfo(pages: 3, bytes: 10)
let lockedPDF = PdfInfo(pages: 0, bytes: 10, locked: true)
func pdfIDs(_ pdfs: [PdfInfo], studio: Bool = true) -> [String] {
  WirlAction.forSelection([], pdfs: pdfs, studio: studio).map(\.id)
}
check(
  pdfIDs([onePDF]) == ["pdf.compress", "pdf.sign", "pdf.images", "pdf.split", "pdf.organize", "studio"],
  "One PDF offers signing in Studio")
check(pdfIDs([onePDF, onePDF]) == ["pdf.merge", "pdf.organize", "studio"], "Several PDFs offer Merge and Organise")
check(pdfIDs([lockedPDF]) == ["pdf.unlock", "studio"], "A protected PDF offers Unlock")
check(pdfIDs([lockedPDF, onePDF]) == ["studio"], "Protected PDFs are never processed directly")
check(pdfIDs([lockedPDF], studio: false).isEmpty, "Unlocking needs Studio")
check(fileTitles([file("audio", "flac")]).contains("Remove metadata"), "Audio metadata can be removed")
check(!fileTitles([file("video", "mkv")]).contains("Remove metadata"), "MKV needs the media engine")

// A wheel over many files checks a few at once and keeps their order.
let clock = ContinuousClock()
let began = clock.now
let order = try await Engine.each(Array(0..<20)) { item in
  try await Task.sleep(for: .milliseconds(item % 2 == 0 ? 60 : 20))
  return item
}
check(order == Array(0..<20), "Answers keep the order of the files")
check(clock.now - began < .milliseconds(700), "Files are checked side by side")
let nothing = try await Engine.each([Int]()) { $0 }
check(nothing.isEmpty, "No files give no answers")
var refused = false
do { _ = try await Engine.each([1, 2, 3]) { if $0 == 2 { throw EngineFailure.message("no") } } } catch { refused = true }
check(refused, "A file that cannot be read stops the wheel")
// Every process of a cancelled selection is stopped, and none starts later.
let several = ActiveProcess()
let sleepers = try (0..<3).map { _ in
  let sleeper = Process()
  sleeper.executableURL = URL(fileURLWithPath: "/bin/sleep")
  sleeper.arguments = ["30"]
  try several.install(sleeper)
  try sleeper.run()
  return sleeper
}
several.cancel()
sleepers.forEach { $0.waitUntilExit() }
check(sleepers.allSatisfy { $0.terminationReason == .uncaughtSignal }, "Cancelling stops every running check")
check((try? several.install(Process())) == nil, "Nothing starts after cancelling")

// The centre of the wheel keeps every word inside its circle, whatever was chosen.
let pictures = ProcessInfo.processInfo.environment["FILEWIRL_SHOTS"]
let chosenKinds: [(String, [ImageInfo], [PdfInfo], [FileInfo])] = [
  ("photo", [info("jpeg")], [], []), ("mixed", [info("png"), info("jpeg"), info("svg")], [], []), ("svg", [info("svg")], [], []),
  ("icon", [info("ico")], [], []), ("pdf", [], [PdfInfo(pages: 3, bytes: 9000)], []), ("pdfs", [], [PdfInfo(pages: 3, bytes: 1), PdfInfo(pages: 1, bytes: 1)], []),
  ("damaged", [], [PdfInfo(pages: 0, bytes: 1, damaged: true)], []), ("document", [], [], [file("document", "docx")]), ("slides", [], [], [file("presentation", "pptx")]),
  ("table", [], [], [file("spreadsheet", "csv")]), ("data", [], [], [file("data", "json")]), ("archive", [], [], [file("archive", "7z")]),
  ("audio", [], [], [file("audio", "mp3")]), ("video", [], [], [file("video", "mov")]), ("subtitles", [], [], [file("document", "srt")]),
]
let longest = String(repeating: "Quarterly report for the harbour project ", count: 5) + "final.docx"
var explained = 0
for quality in WirlQuality.allCases {
  for (label, images, documents, others) in chosenKinds {
    let actions = WirlAction.wheel(
      WirlAction.forSelection(images, pdfs: documents, files: others, studio: true, preferences: .init(quality: quality), mediaEngine: true), studio: true)
    for (name, dragging) in [("a.png", false), (longest, false), ("Überraschung 日本語のファイル名 👩‍👩‍👧 long enough.jpeg", true)] {
      let panel = WirlPanel(files: [URL(fileURLWithPath: "/tmp/\(name)")], actions: actions, dragging: true, requireShift: false, closable: !dragging) { _, _ in }
      defer { panel.close() }
      for index in [nil] + actions.indices.map(Optional.some) {
        guard let (picture, hub) = panel.pictureForTesting(over: index) else { check(false, "The wheel is drawn"); continue }
        let middle = NSPoint(x: hub.bounds.midX, y: hub.bounds.midY), radius = hub.bounds.width / 2
        for part in hub.partsForTesting {
          let corners = [(part.frame.minX, part.frame.minY), (part.frame.maxX, part.frame.minY), (part.frame.minX, part.frame.maxY), (part.frame.maxX, part.frame.maxY)]
          let out = corners.map { hypot($0.0 - middle.x, $0.1 - middle.y) }.max()!
          if out > radius { check(false, "\(label): \(part.name) “\(part.text.prefix(40))” reaches \(out) of \(radius)") }
        }
        if !hub.detailFitsForTesting { check(false, "\(label): “\(index.map { actions[$0].detail } ?? "")” is cut off") }
        let stack = hub.partsForTesting.map(\.frame)
        for (above, below) in zip(stack, stack.dropFirst()) where below.maxY > above.minY + 0.5 { check(false, "\(label): lines of the centre overlap") }
        explained += 1
        if let pictures, quality == .balanced, index == 1 || index == nil {
          try picture.representation(using: .png, properties: [:])!.write(to: URL(fileURLWithPath: "\(pictures)/mac-\(label)-\(name.count)-\(index ?? 9).png"))
        }
      }
    }
  }
}
check(explained > 1000, "Every explanation was measured in the centre (\(explained))")

print("\(checks) native appearance, geometry, availability, gesture, cancellation, shortcuts and target-size checks passed")
