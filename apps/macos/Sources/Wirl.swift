import AppKit

enum FilewirlTheme: String, CaseIterable {
  case system, light, dark

  static func stored(in defaults: UserDefaults = .standard) -> Self {
    if let saved = defaults.string(forKey: "appearance") {
      return Self(rawValue: saved) ?? .system
    }
    // Preserve a previous explicit choice; new installations follow macOS.
    if let legacy = defaults.object(forKey: "darkAppearance") as? Bool {
      return legacy ? .dark : .light
    }
    return .system
  }
  var title: String {
    switch self {
    case .system: "System"
    case .light: "Light"
    case .dark: "Dark"
    }
  }
  var appearance: NSAppearance? {
    switch self {
    case .system: nil
    case .light: NSAppearance(named: .aqua)
    case .dark: NSAppearance(named: .darkAqua)
    }
  }
}

@MainActor
enum Palette {
  static var dark: Bool {
    NSApp.effectiveAppearance.bestMatch(from: [.aqua, .darkAqua]) == .darkAqua
  }
  static var paper: NSColor { dark ? color(0x10141b) : color(0xf6f7fa) }
  static var ink: NSColor { dark ? color(0xedf1f7) : color(0x202838) }
  static var muted: NSColor { dark ? color(0xa8b5c9) : color(0x536078) }
  static var surface: NSColor { dark ? color(0x202938) : color(0xedf0f5) }
  static var accent: NSColor { dark ? color(0xb9cdf4) : color(0x355885) }
  static var selectionInk: NSColor { dark ? color(0x182030) : .white }
  private static func color(_ hex: UInt32) -> NSColor {
    NSColor(
      srgbRed: CGFloat((hex >> 16) & 255) / 255, green: CGFloat((hex >> 8) & 255) / 255,
      blue: CGFloat(hex & 255) / 255, alpha: 1)
  }
}
struct WirlGeometry {
  /// Parts of the wheel's width: the centre, the middle of the labels and the ring's outer edge.
  static let hub: CGFloat = 0.205, labels: CGFloat = 0.343, ring: CGFloat = 0.478
  static func shortcutIndex(_ characters: String?, count: Int) -> Int? {
    guard let characters, characters.count == 1, let number = Int(characters),
      number >= 1, number <= count else { return nil }
    return number - 1
  }
  static func frame(at point: NSPoint, inside screen: NSRect, diameter: CGFloat = 430) -> NSRect {
    let side = min(diameter, screen.width, screen.height)
    return NSRect(
      x: min(max(point.x - side / 2, screen.minX), screen.maxX - side),
      y: min(max(point.y - side / 2, screen.minY), screen.maxY - side), width: side, height: side)
  }
  static func sector(at point: NSPoint, center: NSPoint, count: Int, inner: CGFloat, outer: CGFloat)
    -> Int?
  {
    let dx = point.x - center.x
    let dy = point.y - center.y
    guard hypot(dx, dy) >= inner, hypot(dx, dy) <= outer, count > 0 else { return nil }
    var angle = atan2(dx, dy)
    if angle < 0 { angle += 2 * .pi }
    return Int(floor((angle + .pi / CGFloat(count)) / (2 * .pi / CGFloat(count)))) % count
  }
}
/// How Wirl encodes lossy-capable outputs. Conversion keeps dimensions; only the
/// encoder's quality changes. Compression to a size limit is a separate action.
enum WirlQuality: String, CaseIterable, Sendable {
  case balanced, high, smaller, lossless

  static func stored(in defaults: UserDefaults = .standard) -> Self {
    defaults.string(forKey: "wirlQuality").flatMap(Self.init(rawValue:)) ?? .balanced
  }
  var title: String {
    switch self {
    case .balanced: "Balanced"
    case .high: "High quality"
    case .smaller: "Smaller files"
    case .lossless: "Lossless where supported"
    }
  }
  var explanation: String {
    switch self {
    case .balanced: "Photos use visually transparent lossy encoding; graphics stay lossless."
    case .high: "Photos keep more detail at a larger size; graphics stay lossless."
    case .smaller: "Every lossy-capable output is encoded for size. Dimensions never change."
    case .lossless: "WebP is lossless; JPEG, AVIF and HEIC use their highest quality."
    }
  }
  /// Sources that were already lossy. Re-encoding them losslessly stores their
  /// compression artefacts exactly, which is how an 885 KB JPEG becomes a
  /// multi-megabyte lossless WebP.
  static let photographic: Set<String> = ["jpeg", "heif", "avif", "jp2"]

  /// Worker options for one source and destination. Empty means the engine default.
  func options(to format: String, source: String) -> [String: any Sendable] {
    let photo = Self.photographic.contains(source)
    switch format {
    case "webp":
      if self == .lossless || (!photo && self != .smaller) { return [:] }
      return ["webp_compression": "lossy", "quality": quality(webp: true)]
    case "jpeg": return ["quality": quality(webp: false)]
    case "avif": return ["quality": [Self.balanced: 70, .high: 85, .smaller: 55, .lossless: 95][self]!]
    case "heif": return ["quality": [Self.balanced: 80, .high: 90, .smaller: 65, .lossless: 100][self]!]
    default: return [:]
    }
  }
  private func quality(webp: Bool) -> Int {
    switch self {
    case .balanced: webp ? 82 : 85
    case .high: 92
    case .smaller: webp ? 72 : 75
    case .lossless: webp ? 100 : 95
    }
  }
  /// Short description of what a conversion will do for this selection.
  func summary(to format: String, sources: [String]) -> String {
    let photos = sources.filter { Self.photographic.contains($0) }.count
    switch format {
    case "webp":
      if self == .lossless { return "Lossless copy" }
      if self == .smaller { return "Smaller copy · quality 72" }
      if photos == sources.count { return "Photo quality \(quality(webp: true)) · same size in pixels" }
      if photos == 0 { return "Lossless copy" }
      return "Photos quality \(quality(webp: true)) · graphics lossless"
    case "jpeg": return "Quality \(quality(webp: false)) · white behind transparency"
    default: return "New copy"
    }
  }
}

/// A PDF chosen for Wirl, measured by the worker.
struct PdfInfo: Sendable {
  let pages: Int
  let bytes: UInt64
  /// Protected: its pages are unknown until Studio is given the password.
  var locked = false
  /// A PDF that could not be read, which Repair may recover.
  var damaged = false
}

/// A document, sheet, data file, archive or media file the worker recognised.
/// `family` is the engine's: document, spreadsheet, presentation, data,
/// archive, audio, video or other.
struct FileInfo: Decodable, Sendable {
  let family: String
  let format: String
  let bytes: UInt64
  /// A video that certainly has no sound.
  var silent: Bool? = nil
  /// A picture that moves. A moving GIF alone gets the tools that keep it moving.
  var animated: Bool? = nil
}

/// Favourites and how often each action was chosen; stored locally only.
struct WirlPreferences: Sendable {
  var favourites: Set<String> = []
  var usage: [String: Int] = [:]
  var quality: WirlQuality = .balanced

  static func stored(in defaults: UserDefaults = .standard) -> Self {
    Self(
      favourites: Set(defaults.stringArray(forKey: "wirlFavourites") ?? []),
      usage: (defaults.dictionary(forKey: "wirlUsage") as? [String: Int]) ?? [:],
      quality: .stored(in: defaults))
  }
  static func recordUse(_ id: String, in defaults: UserDefaults = .standard) {
    var usage = (defaults.dictionary(forKey: "wirlUsage") as? [String: Int]) ?? [:]
    usage[id, default: 0] = min(usage[id, default: 0] + 1, 1000)
    defaults.set(usage, forKey: "wirlUsage")
  }
  /// Forgets the Wirl preferences: quality, appearance, drag mode, favourites
  /// and what was used. Setup progress and starting at login are left alone.
  static func reset(in defaults: UserDefaults = .standard) {
    for key in ["wirlQuality", "wirlFavourites", "wirlUsage", "appearance", "darkAppearance", "shiftGesture"] {
      defaults.removeObject(forKey: key)
    }
    defaults.set("off", forKey: "wirlDragMode")
  }
  static func toggleFavourite(_ id: String, in defaults: UserDefaults = .standard) {
    var values = Set(defaults.stringArray(forKey: "wirlFavourites") ?? [])
    if values.contains(id) { values.remove(id) } else { values.insert(id) }
    defaults.set(values.sorted(), forKey: "wirlFavourites")
  }
}

struct WirlAction: Sendable {
  enum Kind: Sendable {
    case convert(String)
    case resize, compress, rotate, metadata, combine
    case crop(Int, Int)
    /// Lets the person pick any writable format and a quality preset from a menu.
    case chooseFormat
    case imagesToPdf
    case pdfMerge, pdfCompress, pdfToImages
    /// Runs an engine file tool (documents, sheets, data, archives, media),
    /// optionally to one output format, with the tool's default settings.
    case fileTool(String, to: String?)
    /// Opens the selection in Filewirl Studio, where every tool is available.
    case studio
    /// Needs settings: opens this Studio tool with the selection loaded.
    case studioTool(String)
    /// Names, kinds and sizes of the selection; changes nothing.
    case details
  }
  /// Stable identifier for favourites and usage; never shown.
  let id: String
  let title: String
  let detail: String
  let symbol: String
  let kind: Kind
  /// How useful this action usually is for the selection, before preferences.
  var relevance: Int = 0

  /// Quick slots on the wheel, including More tools when Studio is bundled.
  static let wheelSlots = 6

  /// The ranked quick actions for a selection: the most relevant few, adjusted by
  /// favourites and past use. With `studio`, the last slot is always
  /// "More tools…", so every other compatible tool is one step away.
  static func forSelection(
    _ infos: [ImageInfo], pdfs: [PdfInfo] = [], files: [FileInfo] = [], studio: Bool = false,
    preferences: WirlPreferences = .init(), formats: Set<String> = [], mediaEngine: Bool = false,
    openEngine: Bool = false
  ) -> [WirlAction] {
    var candidates = eligible(
      infos, pdfs: pdfs, files: files, preferences: preferences, formats: formats, mediaEngine: mediaEngine,
      openEngine: openEngine)
    // What needs Studio, matching the shared rules in crates/core/src/wirl.rs.
    if studio, !files.isEmpty, infos.isEmpty, pdfs.isEmpty {
      candidates += studioFileActions(files, mediaEngine: mediaEngine)
    }
    if studio, !pdfs.isEmpty, infos.isEmpty, files.isEmpty, !pdfs.contains(where: \.damaged) {
      let organise = WirlAction(id: "pdf.organize", title: "Organise…", detail: "Reorder pages in Studio", symbol: "square.grid.2x2", kind: .studioTool("pdf-organize"), relevance: 55)
      if pdfs.contains(where: \.locked) {
        if pdfs.count == 1 {
          candidates.append(.init(id: "pdf.unlock", title: "Unlock…", detail: "Enter the password in Studio", symbol: "lock.open", kind: .studioTool("pdf-unlock"), relevance: 90))
        }
      } else if pdfs.count == 1 {
        candidates += [
          .init(id: "pdf.sign", title: "Sign…", detail: "Add a signature or text in Studio", symbol: "signature", kind: .studioTool("pdf-sign"), relevance: 75),
          .init(id: "pdf.split", title: "Split…", detail: "Choose pages in Studio", symbol: "scissors", kind: .studioTool("pdf-split"), relevance: 60),
          organise,
        ]
      } else {
        candidates.append(organise)
      }
    }
    let lockedSelection = pdfs.contains(where: \.locked)
    guard studio, !(infos.isEmpty && pdfs.isEmpty && files.isEmpty), !candidates.isEmpty || lockedSelection else {
      return Array(rank(candidates, preferences).prefix(wheelSlots))
    }
    let more = WirlAction(
      id: "studio", title: "More tools…", detail: "Every compatible tool in Filewirl Studio",
      symbol: "square.grid.3x3.square", kind: .studio)
    return Array(rank(candidates, preferences).prefix(wheelSlots - 1)) + [more]
  }
  /// The positions Wirl draws: up to five ranked actions, file details when
  /// there are fewer than five, and More tools last when Studio is bundled.
  /// Only real actions are returned, so the wheel divides the whole ring
  /// between them and never shows an empty position.
  static func wheel(_ actions: [WirlAction], studio: Bool) -> [WirlAction] {
    var slots = Array(actions.filter { $0.id != "studio" }.prefix(wheelSlots - 1))
    if slots.count < wheelSlots - 1 {
      slots.append(.init(id: "details", title: "File details", detail: "Names, kinds and sizes", symbol: "info.circle", kind: .details))
    }
    if studio {
      slots.append(
        .init(id: "studio", title: "More tools…", detail: "Every compatible tool in Filewirl Studio", symbol: "square.grid.3x3.square", kind: .studio))
    }
    return slots
  }
  static func rank(_ actions: [WirlAction], _ preferences: WirlPreferences) -> [WirlAction] {
    func score(_ action: WirlAction) -> Int {
      action.relevance + (preferences.favourites.contains(action.id) ? 1000 : 0)
        + min(preferences.usage[action.id] ?? 0, 15) * 3
    }
    return actions.enumerated()
      .sorted { score($0.element) != score($1.element) ? score($0.element) > score($1.element) : $0.offset < $1.offset }
      .map(\.element)
  }

  /// Every action that is safe for this selection, unranked and uncapped.
  /// `formats` lists extra writable formats (for the format menu); it does not
  /// change eligibility.
  static func eligible(
    _ infos: [ImageInfo], pdfs: [PdfInfo] = [], files: [FileInfo] = [],
    preferences: WirlPreferences = .init(), formats: Set<String> = [], mediaEngine: Bool = false,
    openEngine: Bool = false
  ) -> [WirlAction] {
    // Different kinds together can still be archived; Studio groups the rest.
    let mixed = WirlAction(
      id: "files.zip", title: "ZIP", detail: "One archive of these files", symbol: "doc.zipper",
      kind: .fileTool("archive-create", to: "zip"), relevance: 30)
    if !files.isEmpty {
      guard infos.isEmpty, pdfs.isEmpty else { return [mixed] }
      return fileActions(files, mediaEngine: mediaEngine, openEngine: openEngine)
    }
    if !pdfs.isEmpty {
      guard infos.isEmpty else { return [mixed] }
      if pdfs.contains(where: \.damaged) {
        guard pdfs.count == 1 else { return [] }
        return [.init(id: "pdf.repair", title: "Repair", detail: "Rebuild a damaged PDF as a copy", symbol: "wrench.and.screwdriver", kind: .fileTool("pdf-repair", to: nil), relevance: 90)]
      }
      guard !pdfs.contains(where: \.locked) else { return [] }
      var values: [WirlAction] = []
      if pdfs.count >= 2 {
        values.append(.init(id: "pdf.merge", title: "Merge", detail: "One PDF in this order", symbol: "doc.on.doc", kind: .pdfMerge, relevance: 95))
      }
      // Compressing or exporting pages works on one document at a time.
      guard pdfs.count == 1 else { return values }
      values.append(.init(id: "pdf.compress", title: "Compress", detail: "Re-save pictures · balanced", symbol: "arrow.down.right.and.arrow.up.left", kind: .pdfCompress, relevance: 80))
      values.append(.init(id: "pdf.images", title: "To images", detail: "Every page as PNG · 150 ppi", symbol: "photo.on.rectangle", kind: .pdfToImages, relevance: 70))
      return values
    }
    guard !infos.isEmpty else { return [] }
    let sources = infos.map(\.format)
    let photo = infos.contains { WirlQuality.photographic.contains($0.format) }
    let phoneFormats = infos.contains { ["heif", "avif", "jp2"].contains($0.format) }
    let quality = preferences.quality
    var values: [WirlAction] = []
    let svgInput = sources.contains("svg")
    let iconInput = sources.contains("ico")
    let flattenSafe = !infos.contains(where: { $0.hasAlpha && !$0.colourEditable })
    let note = iconInput ? "ICO: largest image · " : (svgInput ? "SVG: natural size · " : "")
    if !infos.allSatisfy({ $0.format == "jpeg" }) && flattenSafe {
      values.append(.init(id: "convert.jpeg", title: "JPEG", detail: note + quality.summary(to: "jpeg", sources: sources), symbol: "photo", kind: .convert("jpeg"), relevance: phoneFormats ? 92 : 50))
    }
    if !infos.allSatisfy({ $0.format == "webp" }) {
      values.append(.init(id: "convert.webp", title: "WebP", detail: note + quality.summary(to: "webp", sources: sources), symbol: "doc.badge.arrow.up", kind: .convert("webp"), relevance: photo ? 68 : 58))
    }
    if !infos.allSatisfy({ $0.format == "png" }) {
      values.append(.init(id: "convert.png", title: "PNG", detail: note + "Lossless copy", symbol: "doc.richtext", kind: .convert("png"), relevance: photo ? 30 : 62))
    }
    if infos.count >= 2 && infos.allSatisfy({ $0.colourEditable }) {
      values.append(.init(id: "combine", title: "Combine", detail: "One image, side by side", symbol: "square.grid.2x2", kind: .combine, relevance: 72))
    }
    values.append(.init(id: "pdf.fromImages", title: "Make PDF", detail: infos.count == 1 ? "One A4 page, fitted" : "One PDF · an A4 page per image", symbol: "doc.text", kind: .imagesToPdf, relevance: infos.count >= 2 ? 86 : 40))
    values.append(.init(id: "convert.other", title: "Other format…", detail: "Choose a format and quality", symbol: "ellipsis.circle", kind: .chooseFormat, relevance: 20))
    // Same-format edits cannot export SVG, and ICO/GIF edits would drop
    // representations or quantise alpha: those selections get conversions only.
    if svgInput { return values }
    if iconInput || sources.contains("gif") {
      values.append(.init(id: "compress", title: "Compress…", detail: note + "JPEG or WebP size limit", symbol: "arrow.down.right.and.arrow.up.left", kind: .compress, relevance: 45))
      return values
    }
    if infos.allSatisfy({ $0.colourEditable }) {
      values.append(.init(id: "resize", title: "Resize…", detail: "Keep proportions", symbol: "arrow.up.left.and.arrow.down.right", kind: .resize, relevance: 60))
    }
    if flattenSafe {
      values.append(.init(id: "compress", title: "Compress…", detail: "JPEG or WebP size limit", symbol: "arrow.down.right.and.arrow.up.left", kind: .compress, relevance: photo ? 82 : 45))
    }
    values.append(.init(id: "crop", title: "Crop…", detail: "Choose a pixel rectangle", symbol: "crop", kind: .crop(infos.map(\.width).min() ?? 1, infos.map(\.height).min() ?? 1), relevance: 30))
    values.append(.init(id: "rotate", title: "Rotate 90°", detail: "New rotated copy", symbol: "rotate.right", kind: .rotate, relevance: 35))
    if infos.allSatisfy({ $0.format != "jpeg" }) {
      values.append(.init(id: "metadata", title: "Metadata", detail: "Remove EXIF/XMP; retain RGB ICC", symbol: "doc.text.magnifyingglass", kind: .metadata, relevance: photo ? 55 : 25))
    }
    return values
  }
}

extension WirlAction {
  /// Formats each engine tool reads, mirroring the core registry.
  static let reads: [String: Set<String>] = [
    "document-convert": ["docx", "docm", "odt", "rtf", "md", "txt", "html"],
    "document-merge": ["docx", "docm", "odt", "rtf", "md", "txt", "html", "epub", "pptx", "pptm", "odp"],
    "slides-convert": ["pptx", "pptm", "odp"],
    "sheet-convert": ["xlsx", "xlsm", "xlsb", "xls", "ods", "csv", "tsv"],
    "sheet-merge": ["xlsx", "xlsm", "xlsb", "xls", "ods", "csv", "tsv"],
    "csv-merge": ["csv", "tsv"],
    "data-convert": ["json", "jsonl", "yaml", "toml", "xml", "csv", "tsv"],
    "data-format": ["json", "jsonl", "yaml", "toml", "xml"],
    "archive-extract": ["zip", "7z", "tar", "tar.gz", "tar.bz2", "tar.xz", "gz", "bz2", "xz"],
    "archive-convert": ["zip", "7z", "tar", "tar.gz", "tar.bz2", "tar.xz"],
    "audio-convert": ["mp3", "m4a", "aac", "wav", "flac", "ogg", "aiff", "caf"],
    "video-audio": ["mp4", "mov", "m4v", "mkv", "webm"],
    "video-convert": ["mp4", "mov", "m4v", "3gp"],
    "ebook-convert": ["epub"],
    "subtitle-convert": ["srt", "vtt", "ass", "ssa"],
  ]

  /// Whether a file name ends like a numbered part (`.001`).
  static func isNumberedPart(_ extensionName: String) -> Bool {
    extensionName.count >= 3 && extensionName.allSatisfy { $0.isASCII && $0.isNumber }
  }
  static let subtitleFormats: Set<String> = ["srt", "vtt", "ass", "ssa"]

  /// Actions for documents and media that need a choice made in Studio.
  static func studioFileActions(_ files: [FileInfo], mediaEngine: Bool) -> [WirlAction] {
    func studio(_ id: String, _ title: String, _ detail: String, _ symbol: String, _ tool: String, _ relevance: Int) -> WirlAction {
      .init(id: id, title: title, detail: detail, symbol: symbol, kind: .studioTool(tool), relevance: relevance)
    }
    let videos = files.filter { $0.family == "video" }.count
    let subtitles = files.filter { subtitleFormats.contains($0.format) }.count
    if subtitles == files.count {
      return [studio("subtitle.shift", "Shift timing…", "Move the times in Studio", "clock.arrow.circlepath", "subtitle-convert", 70)]
    }
    var values: [WirlAction] = []
    if mediaEngine && videos == 1 && files.count == 2 && files.contains(where: { $0.family == "audio" }) {
      values.append(studio("video.add-audio", "Add audio…", "Put this sound on the video", "music.note.tv", "video-add-audio", 90))
    }
    if mediaEngine && videos == 1 && subtitles >= 1 && subtitles <= 16 && videos + subtitles == files.count {
      values.append(studio("video.add-subtitles", "Add subtitles…", "Put them inside the video", "captions.bubble", "subtitle-add", 90))
    }
    guard files.count == 1, let file = files.first else { return values }
    if file.family == "audio" && reads["audio-convert"]!.contains(file.format) {
      values.append(studio("audio.trim", "Trim…", "Set start and end in Studio", "scissors", "audio-convert", 65))
    }
    if file.family == "video" && (mediaEngine ? engineVideo : reads["video-convert"]!).contains(file.format) {
      values.append(studio("video.trim", "Trim…", "Set start and end in Studio", "scissors", "video-convert", 70))
    }
    if file.family == "image" && file.format == "gif" {
      if mediaEngine {
        values.append(studio("gif.edit", "Edit GIF…", "Size, speed and colours in Studio", "slider.horizontal.3", "video-gif-edit", 90))
      }
      values.append(studio("gif.frames", "Get frames…", "Save its pictures in Studio", "photo.stack", "animation", 80))
    }
    if file.format == "txt" {
      values.append(studio("text.qr", "QR codes…", "From this text, in Studio", "qrcode", "qr-create", 25))
      values.append(studio("text.barcode", "Barcodes…", "From this text, in Studio", "barcode", "barcode-create", 20))
    }
    return values
  }

  /// Video formats the media engine adds to what macOS reads by itself.
  static let engineVideo: Set<String> = ["mp4", "mov", "m4v", "3gp", "mkv", "webm", "avi"]

  /// Containers the engine rewrites without the media engine.
  static let stripsAlone: Set<String> = ["mp4", "mov", "m4v", "m4a", "3gp", "mp3", "aac", "flac", "wav", "aiff", "caf"]
  private static func stripMetadata(_ formats: Set<String>, mediaEngine: Bool) -> [WirlAction] {
    guard mediaEngine || formats.isSubset(of: stripsAlone) else { return [] }
    return [.init(id: "media.strip", title: "Remove metadata", detail: "Copies without tags or location", symbol: "eye.slash", kind: .fileTool("media-strip", to: nil), relevance: 35)]
  }

  /// Quick actions for documents, sheets, data, archives and media. Every
  /// action is one the engine accepts for every file in the selection.
  static func fileActions(
    _ files: [FileInfo], mediaEngine: Bool = false, openEngine: Bool = false
  ) -> [WirlAction] {
    let formats = Set(files.map(\.format))
    let many = files.count >= 2
    func accepts(_ tool: String) -> Bool { formats.isSubset(of: reads[tool] ?? []) }
    func action(
      _ id: String, _ title: String, _ detail: String, _ symbol: String, _ tool: String,
      to: String? = nil, _ relevance: Int
    ) -> WirlAction {
      .init(id: id, title: title, detail: detail, symbol: symbol, kind: .fileTool(tool, to: to), relevance: relevance)
    }
    let zip = action(
      "files.zip", "ZIP", many ? "One archive of these files" : "A compressed copy", "doc.zipper",
      "archive-create", to: "zip", 30)
    if formats.isSubset(of: subtitleFormats) {
      var values: [WirlAction] = []
      if formats != ["srt"] { values.append(action("subtitle.srt", "To SRT", "Works with most players", "captions.bubble", "subtitle-convert", to: "srt", 90)) }
      if formats != ["vtt"] { values.append(action("subtitle.vtt", "To VTT", "For web video", "captions.bubble", "subtitle-convert", to: "vtt", 80)) }
      return values + [zip]
    }
    if formats == ["part"] {
      return (many ? [action("files.join", "Join parts", "Rebuild the original file", "square.stack.3d.up", "file-join", 95)] : []) + [zip]
    }
    let families = Set(files.map(\.family))
    guard families.count == 1, let family = families.first else { return [zip] }
    var values: [WirlAction] = []
    switch family {
    case "document":
      if accepts("ebook-convert") {
        values.append(action("book.pdf", "To PDF", many ? "A PDF for each book" : "A PDF copy", "doc.richtext", "ebook-convert", to: "pdf", 90))
        values.append(action("book.txt", "Plain text", "Just the words", "text.alignleft", "ebook-convert", to: "txt", 50))
      }
      if accepts("document-convert") {
        values.append(action("doc.pdf", "To PDF", many ? "A PDF for each document" : "A PDF copy", "doc.richtext", "document-convert", to: "pdf", 90))
        if !formats.isSubset(of: ["docx", "docm"]) {
          values.append(action("doc.docx", "To Word", "DOCX copy · text, lists and tables", "doc.text", "document-convert", to: "docx", 70))
        }
        if formats != ["txt"] {
          values.append(action("doc.txt", "Plain text", "Just the words", "text.alignleft", "document-convert", to: "txt", 40))
        }
      }
      if many && accepts("document-merge") {
        values.append(action("doc.merge", "Merge", "One PDF in this order", "doc.on.doc", "document-merge", to: "pdf", 85))
      }
    case "presentation":
      if accepts("slides-convert") {
        values.append(action("slides.pdf", "To PDF", "Slide text as a PDF", "doc.richtext", "slides-convert", to: "pdf", 90))
        values.append(action("slides.docx", "Outline", "Slide text as a Word document", "list.bullet.rectangle", "slides-convert", to: "docx", 50))
      }
    case "spreadsheet":
      // The engine counts plain tables as spreadsheets.
      if formats.isSubset(of: ["csv", "tsv"]) {
        values.append(action("data.xlsx", "To Excel", "An XLSX workbook", "tablecells", "sheet-convert", to: "xlsx", 80))
        values.append(action("data.json", "To JSON", "One object per row", "curlybraces", "data-convert", to: "json", 65))
        if many { values.append(action("data.merge", "Combine", "One table, rows in order", "square.stack.3d.up", "csv-merge", 75)) }
      } else if accepts("sheet-convert") && !formats.contains("csv") {
        values.append(action("sheet.csv", "To CSV", "A CSV for each worksheet", "tablecells", "sheet-convert", to: "csv", 80))
      }
      if accepts("sheet-convert") {
        values.append(action("sheet.pdf", "To PDF", "Tables on printable pages", "doc.richtext", "sheet-convert", to: "pdf", 65))
      }
      if many && accepts("sheet-merge") {
        values.append(action("sheet.merge", "Merge", "One workbook, a sheet per file", "square.stack.3d.up", "sheet-merge", 75))
      }
    case "data":
      if accepts("data-format") {
        values.append(action("data.format", "Format", "Readable indentation", "text.alignleft", "data-format", 80))
        if !formats.isSubset(of: ["json"]) {
          values.append(action("data.json", "To JSON", "Same data as JSON", "curlybraces", "data-convert", to: "json", 65))
        }
        if !formats.isSubset(of: ["yaml"]) {
          values.append(action("data.yaml", "To YAML", "Same data as YAML", "doc.plaintext", "data-convert", to: "yaml", 50))
        }
      }
    case "archive":
      if accepts("archive-extract") {
        values.append(action("archive.extract", "Extract", many ? "A new folder for each archive" : "Into a new folder", "archivebox", "archive-extract", 95))
      }
      if accepts("archive-convert") && formats != ["zip"] {
        values.append(action("archive.zip", "To ZIP", "Repack for any computer", "doc.zipper", "archive-convert", to: "zip", 50))
      }
      return values
    case "audio":
      values += stripMetadata(formats, mediaEngine: mediaEngine)
      if accepts("audio-convert") {
        if formats != ["m4a"] {
          values.append(action("audio.m4a", "To M4A", "AAC · small, plays everywhere", "music.note", "audio-convert", to: "m4a", 85))
        }
        if formats != ["wav"] {
          values.append(action("audio.wav", "To WAV", "Uncompressed", "waveform", "audio-convert", to: "wav", 55))
        }
        if many { values.append(action("audio.merge", "Join", "One track, in this order", "music.note.list", "audio-merge", to: "m4a", 70)) }
      }
    case "video":
      values += stripMetadata(formats, mediaEngine: mediaEngine)
      if accepts("video-audio") && !files.contains(where: { $0.silent == true }) {
        values.append(action("video.audio", "Audio only", "Soundtrack as M4A", "music.note", "video-audio", to: "m4a", 90))
      }
      let converts =
        mediaEngine
        ? formats.isSubset(of: openEngine ? ["webm", "mkv"] : engineVideo) : accepts("video-convert")
      // Only Apple's converter writes MP4 beside an open engine.
      let apple = !mediaEngine || openEngine
      if (apple ? accepts("video-convert") : converts) && formats != ["mp4"] {
        values.append(action("video.mp4", "To MP4", apple ? "H.264 for sharing" : "For sharing", "film", "video-convert", to: "mp4", 70))
      }
      if mediaEngine && converts {
        values.append(action("video.frame", "Thumbnail", "First frame as JPG", "photo", "video-frames", to: "jpg", 60))
        values.append(action("video.gif", "To GIF", "Up to 480p · 12 fps", "square.stack.3d.forward.dottedline", "video-convert", to: "gif", 55))
        if formats != ["webm"] {
          values.append(action("video.webm", "To WebM", "VP9 and Opus", "globe", "video-convert", to: "webm", 45))
        }
      }
    default:
      break
    }
    return values + [zip]
  }
}

@MainActor
final class WirlPanel: NSPanel {
  var keyboardMode = false
  override var canBecomeKey: Bool { keyboardMode }
  override var canBecomeMain: Bool { false }
  init(
    files: [URL], actions: [WirlAction], dragging: Bool, requireShift: Bool,
    favourites: Set<String> = [], onToggleFavourite: ((WirlAction) -> Void)? = nil,
    closable: Bool? = nil, onAction: @escaping ([URL], WirlAction) -> Void
  ) {
    let pointer = NSEvent.mouseLocation
    let screen = NSScreen.screens.first(where: { NSMouseInRect(pointer, $0.frame, false) }) ?? NSScreen.main!
    let bounds = WirlGeometry.frame(at: pointer, inside: screen.visibleFrame)
    super.init(
      contentRect: bounds, styleMask: [.borderless, .nonactivatingPanel], backing: .buffered,
      defer: false)
    keyboardMode = !dragging
    level = .floating
    isOpaque = false
    backgroundColor = .clear
    hasShadow = true
    hidesOnDeactivate = false
    isReleasedWhenClosed = false
    collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary, .transient]
    let view = WirlView(
      frame: NSRect(origin: .zero, size: bounds.size), files: files, actions: actions,
      requireShift: requireShift, dragging: !(closable ?? !dragging),
      origin: NSPoint(x: pointer.x - bounds.minX, y: pointer.y - bounds.minY))
    view.favourites = favourites
    view.onToggleFavourite = onToggleFavourite
    view.onCancel = { [weak self] in self?.close() }
    view.onAction = { [weak self] files, action in
      self?.close()
      onAction(files, action)
    }
    contentView = view
    let animate = !NSWorkspace.shared.accessibilityDisplayShouldReduceMotion
    if animate { alphaValue = 0 }
    if dragging {
      orderFrontRegardless()
    } else {
      NSApp.activate(ignoringOtherApps: true)
      makeKeyAndOrderFront(nil)
      makeFirstResponder(view)
    }
    if animate {
      NSAnimationContext.runAnimationGroup { context in
        context.duration = 0.14
        animator().alphaValue = 1
      }
    }
  }
  private var closing = false
  override func close() {
    guard !closing else { return }
    closing = true
    ignoresMouseEvents = true
    guard isVisible, !NSWorkspace.shared.accessibilityDisplayShouldReduceMotion else {
      super.close()
      return
    }
    NSAnimationContext.runAnimationGroup({ context in
      context.duration = 0.1
      animator().alphaValue = 0
    }, completionHandler: { [weak self] in
      Task { @MainActor [weak self] in self?.finishClose() }
    })
  }
  private func finishClose() { super.close() }
  /// The wheel as drawn, with the pointer over one action, for tests and pictures.
  func pictureForTesting(over index: Int?) -> (picture: NSBitmapImageRep, hub: WirlHub)? {
    guard let view = contentView as? WirlView, let picture = view.bitmapImageRepForCachingDisplay(in: view.bounds) else { return nil }
    view.highlight(index)
    view.cacheDisplay(in: view.bounds, to: picture)
    return (picture, view.hub)
  }
  func activateActionForTesting(_ title: String) -> Bool {
    guard let view = contentView as? WirlView,
      let button = view.actionButtons.first(where: { $0.title == title })
    else { return false }
    button.performClick(nil)
    return true
  }
}

/// Centred lines drawn exactly as they are measured.
@MainActor
final class WirlLines: NSView {
  private static let drawing: NSString.DrawingOptions = [.usesLineFragmentOrigin, .usesFontLeading, .truncatesLastVisibleLine]
  var text = "" { didSet { setAccessibilityValue(text); needsDisplay = true } }
  var font = NSFont.systemFont(ofSize: 11.5) { didSet { needsDisplay = true } }
  var colour = NSColor.labelColor { didSet { needsDisplay = true } }
  override init(frame: NSRect) {
    super.init(frame: frame)
    setAccessibilityElement(true)
    setAccessibilityRole(.staticText)
  }
  required init?(coder: NSCoder) { fatalError("Programmatic view") }
  override var isFlipped: Bool { true }
  /// The wheel follows the pointer over the text too.
  override func hitTest(_ point: NSPoint) -> NSView? { nil }
  private func attributes(_ font: NSFont) -> [NSAttributedString.Key: Any] {
    let centred = NSMutableParagraphStyle()
    centred.alignment = .center
    return [.font: font, .foregroundColor: colour, .paragraphStyle: centred]
  }
  func height(_ font: NSFont, width: CGFloat) -> CGFloat {
    ceil((text as NSString).boundingRect(
      with: NSSize(width: width, height: .greatestFiniteMagnitude), options: Self.drawing, attributes: attributes(font)).height)
  }
  override func draw(_ dirtyRect: NSRect) {
    (text as NSString).draw(with: bounds, options: Self.drawing, attributes: attributes(font))
  }
}

/// The centre of the wheel: Filewirl's mark, what was chosen and what the action under the pointer
/// does. The lines are measured each time they change, so long names and explanations stay inside
/// the circle: an explanation takes up to three lines, then a smaller size, and only then is cut.
@MainActor
final class WirlHub: NSView {
  private let mark = NSImageView()
  private let name = NSTextField(labelWithString: "")
  private let detail = WirlLines(frame: .zero)
  private let close = NSButton(title: "", target: nil, action: nil)
  private let dragging: Bool
  var onClose: (() -> Void)?

  init(frame: NSRect, name selection: String, dragging: Bool) {
    self.dragging = dragging
    super.init(frame: frame)
    if let path = Bundle.main.url(forResource: "filewirl", withExtension: "png") {
      mark.image = NSImage(contentsOf: path)
    }
    mark.imageScaling = .scaleProportionallyUpOrDown
    mark.setAccessibilityElement(false)
    name.stringValue = selection
    name.alignment = .center
    name.lineBreakMode = .byTruncatingMiddle
    name.toolTip = selection
    close.isBordered = false
    close.target = self
    close.action = #selector(closed)
    close.setAccessibilityLabel("Cancel Wirl. No file will be changed.")
    for part in [mark, name, detail, close] { addSubview(part) }
    colour()
    show(nil)
  }
  required init?(coder: NSCoder) { fatalError("Programmatic view") }
  @objc private func closed() { onClose?() }
  /// A click anywhere in the centre closes the wheel.
  override func mouseUp(with event: NSEvent) { if bounds.contains(convert(event.locationInWindow, from: nil)) { onClose?() } }

  func colour() {
    name.textColor = Palette.ink
    detail.colour = Palette.muted
    let words = NSMutableAttributedString(
      string: "Close ", attributes: [.font: NSFont.systemFont(ofSize: 11, weight: .medium), .foregroundColor: Palette.muted])
    words.append(.init(
      string: "Esc", attributes: [.font: NSFont.monospacedSystemFont(ofSize: 10, weight: .regular), .foregroundColor: Palette.muted]))
    close.attributedTitle = words
  }
  /// Explains an action, or what to do when none is under the pointer.
  func show(_ explanation: String?) {
    detail.text = explanation ?? (dragging ? "Drop on an action" : "Choose an action")
    arrange()
  }
  /// The widest a line can be while its corners stay inside the circle.
  private func room(from top: CGFloat, to bottom: CGFloat) -> CGFloat {
    let radius = bounds.width / 2 - 6, away = max(abs(top - bounds.midY), abs(bottom - bounds.midY))
    return away < radius ? 2 * (radius * radius - away * away).squareRoot() : 0
  }
  private func arrange() {
    let image: CGFloat = 40, gap: CGFloat = 3, nameHeight: CGFloat = 17, closeHeight: CGFloat = dragging ? 0 : 18
    var size: CGFloat = 11.5, lines: CGFloat = 0, width: CGFloat = 0, line: CGFloat = 0, top: CGFloat = 0
    while true {
      let font = NSFont.systemFont(ofSize: size)
      line = ceil(font.ascender - font.descender + font.leading) + 1
      // More lines make the stack taller, which moves them to where the circle is narrower: settle it.
      lines = 1
      while true {
        let total = image + gap + nameHeight + gap + lines * line + (closeHeight > 0 ? gap + closeHeight : 0)
        top = bounds.midY + total / 2
        let from = top - image - gap - nameHeight - gap
        width = min(room(from: from, to: from - lines * line), 150)
        if detail.height(font, width: width) <= lines * line + 0.5 || lines == 3 { break }
        lines += 1
      }
      if detail.height(font, width: width) <= lines * line + 0.5 || size <= 9.5 {
        detail.font = font
        break
      }
      size -= 0.5
    }
    mark.frame = NSRect(x: bounds.midX - image / 2, y: top - image, width: image, height: image)
    var y = top - image - gap - nameHeight
    let wide = min(room(from: y + nameHeight, to: y), 150)
    // A long name is set a little smaller before its middle is left out.
    var points: CGFloat = 12.5
    while points > 11, (name.stringValue as NSString).size(withAttributes: [.font: NSFont.systemFont(ofSize: points, weight: .semibold)]).width > wide - 4 { points -= 0.5 }
    name.font = .systemFont(ofSize: points, weight: .semibold)
    name.frame = NSRect(x: bounds.midX - wide / 2, y: y, width: wide, height: nameHeight)
    y -= gap + lines * line
    detail.frame = NSRect(x: bounds.midX - width / 2, y: y, width: width, height: lines * line)
    close.isHidden = dragging
    close.frame = NSRect(x: bounds.midX - 45, y: y - gap - closeHeight, width: 90, height: closeHeight)
  }
  /// The lines' frames, for the test that keeps them inside the circle.
  var partsForTesting: [(name: String, frame: NSRect, text: String)] {
    [("mark", mark.frame, ""), ("name", name.frame, name.stringValue), ("detail", detail.frame, detail.text)]
      + (dragging ? [] : [("close", close.frame, "Close Esc")])
  }
  /// Whether the whole explanation is on screen.
  var detailFitsForTesting: Bool {
    detail.height(detail.font, width: detail.frame.width) <= detail.frame.height + 0.5
  }
}

@MainActor
private final class WirlView: NSView {
  let files: [URL]
  let actions: [WirlAction]
  let requireShift: Bool
  let invocationPoint: NSPoint
  var actionButtons: [NSButton] = []
  var selected: Int?
  var armed = false
  var onAction: (([URL], WirlAction) -> Void)?
  var onCancel: (() -> Void)?
  /// Pins or unpins an action as a favourite from its context menu.
  var onToggleFavourite: ((WirlAction) -> Void)?
  var favourites: Set<String> = []
  private(set) var hub: WirlHub!
  private var tracking: NSTrackingArea?
  override var acceptsFirstResponder: Bool { true }
  init(frame: NSRect, files: [URL], actions: [WirlAction], requireShift: Bool, dragging: Bool, origin: NSPoint) {
    self.files = files
    self.actions = actions
    self.requireShift = requireShift
    invocationPoint = origin
    super.init(frame: frame)
    registerForDraggedTypes([.fileURL])
    setAccessibilityRole(.group)
    setAccessibilityLabel("Filewirl contextual actions")
    setAccessibilityHelp("Use arrow keys to choose, Return to run, or Escape to cancel. Number keys run the corresponding action.")
    for (index, action) in actions.enumerated() {
      let button = NSButton(title: action.title, target: self, action: #selector(choose(_:)))
      button.tag = index
      button.isBordered = false
      button.font = .systemFont(ofSize: 14, weight: .medium)
      button.contentTintColor = Palette.muted
      let symbol = action.symbol
      button.image = NSImage(systemSymbolName: symbol, accessibilityDescription: nil)?
        .withSymbolConfiguration(.init(pointSize: 20, weight: .regular))
      button.imagePosition = .imageAbove
      button.wantsLayer = true
      button.layer?.backgroundColor = NSColor.clear.cgColor
      button.toolTip = "\(action.detail) · Shortcut \(index + 1)"
      button.setAccessibilityLabel(action.title + ". " + action.detail)
      button.setAccessibilityHelp("Press \(index + 1) to run this action, or choose with arrow keys and Return.")
      let angle = CGFloat(index) * 2 * .pi / CGFloat(actions.count)
      let radius = bounds.width * WirlGeometry.labels
      button.frame = NSRect(
        x: bounds.midX + sin(angle) * radius - 50, y: bounds.midY + cos(angle) * radius - 37,
        width: 100, height: 74)
      addSubview(button)
      actionButtons.append(button)
    }
    let side = bounds.width * WirlGeometry.hub * 2
    hub = WirlHub(
      frame: NSRect(x: bounds.midX - side / 2, y: bounds.midY - side / 2, width: side, height: side),
      name: files.count == 1 ? files[0].lastPathComponent : "\(files.count) files", dragging: dragging)
    hub.onClose = { [weak self] in self?.onCancel?() }
    addSubview(hub)
  }
  required init?(coder: NSCoder) { fatalError("Programmatic view") }
  override func viewDidChangeEffectiveAppearance() {
    super.viewDidChangeEffectiveAppearance()
    needsDisplay = true
    hub.colour()
    for child in subviews {
      if let button = child as? NSButton {
        let index = actionButtons.firstIndex(of: button)
        button.contentTintColor =
          index != nil && index == selected
          ? Palette.selectionInk : Palette.muted
      }
    }
  }
  override func draw(_ dirtyRect: NSRect) {
    let center = NSPoint(x: bounds.midX, y: bounds.midY)
    let outer = bounds.width * WirlGeometry.ring
    let inner = bounds.width * WirlGeometry.hub
    let disk = NSBezierPath(ovalIn: bounds.insetBy(dx: 5, dy: 5))
    NSGradient(starting: Palette.surface, ending: Palette.paper)?.draw(in: disk, angle: 290)
    Palette.muted.withAlphaComponent(0.28).setStroke()
    disk.lineWidth = 0.6
    disk.stroke()
    func point(_ angle: CGFloat, _ radius: CGFloat) -> NSPoint {
      NSPoint(
        x: center.x + cos(angle * .pi / 180) * radius, y: center.y + sin(angle * .pi / 180) * radius
      )
    }
    for index in actions.indices {
      let angle = 90 - CGFloat(index) * 360 / CGFloat(actions.count)
      let half = 180 / CGFloat(actions.count) - 1.5
      let path = NSBezierPath()
      path.move(to: point(angle + half, inner))
      path.line(to: point(angle + half, outer))
      path.appendArc(
        withCenter: center, radius: outer, startAngle: angle + half, endAngle: angle - half,
        clockwise: true)
      path.line(to: point(angle - half, inner))
      path.appendArc(
        withCenter: center, radius: inner, startAngle: angle - half, endAngle: angle + half,
        clockwise: false)
      path.close()
      (selected == index ? Palette.accent : Palette.ink.withAlphaComponent(0.018)).setFill()
      path.fill()
      Palette.muted.withAlphaComponent(0.1).setStroke()
      path.lineWidth = 0.5
      path.stroke()
      if favourites.contains(actions[index].id) {
        let dot = point(angle, outer - 12)
        (selected == index ? Palette.selectionInk : Palette.accent).setFill()
        NSBezierPath(ovalIn: NSRect(x: dot.x - 2.5, y: dot.y - 2.5, width: 5, height: 5)).fill()
      }
    }
    Palette.paper.setFill()
    NSBezierPath(
      ovalIn: NSRect(
        x: center.x - inner + 1, y: center.y - inner + 1, width: inner * 2 - 2,
        height: inner * 2 - 2)
    ).fill()
    Palette.muted.withAlphaComponent(0.3).setStroke()
    for index in 0..<60 {
      let angle = CGFloat(index) * 6
      let tick = NSBezierPath()
      tick.move(to: point(angle, bounds.width * 0.488))
      tick.line(to: point(angle, bounds.width * (index % 5 == 0 ? 0.499 : 0.494)))
      tick.lineWidth = 0.5
      tick.stroke()
    }
  }
  override func updateTrackingAreas() {
    if let tracking { removeTrackingArea(tracking) }
    let value = NSTrackingArea(
      rect: bounds, options: [.mouseMoved, .mouseEnteredAndExited, .activeAlways, .inVisibleRect],
      owner: self, userInfo: nil)
    addTrackingArea(value)
    tracking = value
    super.updateTrackingAreas()
  }
  fileprivate func highlight(_ index: Int?) {
    guard selected != index else { return }
    selected = index
    needsDisplay = true
    // The centre keeps the name and explains the action.
    hub.show(index.map { actions[$0].detail })
    for (i, button) in actionButtons.enumerated() {
      button.contentTintColor = i == index ? Palette.selectionInk : Palette.muted
    }
  }
  @objc private func choose(_ sender: NSButton) { onAction?(files, actions[sender.tag]) }
  override func mouseMoved(with event: NSEvent) {
    let p = convert(event.locationInWindow, from: nil)
    highlight(
      WirlGeometry.sector(
        at: p, center: NSPoint(x: bounds.midX, y: bounds.midY), count: actions.count, inner: bounds.width * WirlGeometry.hub,
        outer: bounds.width / 2))
  }
  override func mouseExited(with event: NSEvent) { highlight(nil) }
  override func menu(for event: NSEvent) -> NSMenu? {
    let p = convert(event.locationInWindow, from: nil)
    guard let index = WirlGeometry.sector(
      at: p, center: NSPoint(x: bounds.midX, y: bounds.midY), count: actions.count, inner: bounds.width * WirlGeometry.hub,
        outer: bounds.width / 2), !["studio", "details"].contains(actions[index].id)
    else { return nil }
    let menu = NSMenu()
    let pinned = favourites.contains(actions[index].id)
    let item = NSMenuItem(
      title: pinned ? "Unpin “\(actions[index].title)”" : "Pin “\(actions[index].title)” to Wirl",
      action: #selector(toggleFavourite(_:)), keyEquivalent: "")
    item.tag = index
    item.target = self
    menu.addItem(item)
    return menu
  }
  @objc private func toggleFavourite(_ sender: NSMenuItem) {
    let action = actions[sender.tag]
    if favourites.contains(action.id) { favourites.remove(action.id) } else { favourites.insert(action.id) }
    onToggleFavourite?(action)
    needsDisplay = true
  }
  override func keyDown(with event: NSEvent) {
    if !event.modifierFlags.intersection([.command, .control, .option]).isEmpty {
      super.keyDown(with: event)
      return
    }
    if let index = WirlGeometry.shortcutIndex(event.charactersIgnoringModifiers, count: actions.count) {
      highlight(index)
      onAction?(files, actions[index])
      return
    }
    switch event.keyCode {
    case 53: onCancel?()
    case 36, 76: if let selected { onAction?(files, actions[selected]) }
    case 48, 123, 124, 125, 126:
      let step =
        (event.keyCode == 123 || event.keyCode == 126
          || (event.keyCode == 48 && event.modifierFlags.contains(.shift))) ? -1 : 1
      let next = ((selected ?? (step > 0 ? -1 : 0)) + step + actions.count) % actions.count
      highlight(next)
      if let selected {
        NSAccessibility.post(element: actionButtons[selected], notification: .focusedUIElementChanged)
      }
    default: super.keyDown(with: event)
    }
  }
  private func dragSelection(_ sender: any NSDraggingInfo) -> Int? {
    if requireShift && !NSEvent.modifierFlags.contains(.shift) { return nil }
    let point = convert(sender.draggingLocation, from: nil)
    if hypot(point.x - invocationPoint.x, point.y - invocationPoint.y) >= 10 { armed = true }
    guard armed else { return nil }
    return WirlGeometry.sector(
      at: point, center: NSPoint(x: bounds.midX, y: bounds.midY), count: actions.count, inner: bounds.width * WirlGeometry.hub,
        outer: bounds.width / 2)
  }
  override func draggingEntered(_ sender: any NSDraggingInfo) -> NSDragOperation {
    updateDrag(sender)
  }
  override func draggingUpdated(_ sender: any NSDraggingInfo) -> NSDragOperation {
    updateDrag(sender)
  }
  private func updateDrag(_ sender: any NSDraggingInfo) -> NSDragOperation {
    let index = dragSelection(sender)
    highlight(index)
    return index == nil ? [] : .copy
  }
  override func draggingExited(_ sender: (any NSDraggingInfo)?) { highlight(nil) }
  override func prepareForDragOperation(_ sender: any NSDraggingInfo) -> Bool {
    dragSelection(sender) != nil
  }
  override func performDragOperation(_ sender: any NSDraggingInfo) -> Bool {
    guard let index = dragSelection(sender),
      let urls = sender.draggingPasteboard.readObjects(
        forClasses: [NSURL.self], options: [.urlReadingFileURLsOnly: true]) as? [URL], !urls.isEmpty
    else { return false }
    guard
      Set(urls.map { $0.standardizedFileURL.path })
        == Set(files.map { $0.standardizedFileURL.path })
    else { return false }
    onAction?(urls, actions[index])
    return true
  }
}

// Parse UI fields without allowing overflow or coordinates outside any selected image.
func cropRegion(_ fields: [String], width: Int, height: Int) -> [String: Int]? {
  guard fields.count == 4 else { return nil }
  let numbers = fields.compactMap(Int.init)
  guard numbers.count == 4 else { return nil }
  let x = numbers[0]
  let y = numbers[1]
  let w = numbers[2]
  let h = numbers[3]
  guard x >= 0, y >= 0, x < width, y < height, w > 0, h > 0,
    w <= width - x, h <= height - y
  else { return nil }
  return ["x": x, "y": y, "width": w, "height": h]
}
