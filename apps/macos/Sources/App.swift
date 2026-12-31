import AppKit
import Carbon
import UniformTypeIdentifiers
import ServiceManagement

@MainActor
final class AppDelegate: NSObject, NSApplicationDelegate, NSMenuItemValidation {
  private var item: NSStatusItem!
  private var wheel: WirlPanel?
  private lazy var feedback = FeedbackPanel()
  /// Inspected format of each selected file, so conversions choose per-file quality.
  private var inspected: [String: String] = [:]
  private let monitor = DragMonitor()
  private var active: ActiveProcess?
  private var task: Task<Void, Never>?
  private var preflight: ActiveProcess?
  private var invocation = UUID()
  private var busy = false
  /// Files sent from Finder while a job was running; offered when it finishes.
  private var waiting: [URL] = []
  private var quitAfterJob = false
  private var gestureItem: NSMenuItem!
  private var settings: NSWindow?
  private var setup: SetupWindowController?
  private var ready = false
  private var pendingSettings = false
  private var settingsLinkAt = Date.distantPast
  private var smokeResults: [ConvertedFile] = []

  func applicationWillFinishLaunching(_ notification: Notification) {
    // A manually hosted NSApplication must register URL Apple events itself.
    NSAppleEventManager.shared().setEventHandler(
      self, andSelector: #selector(handleSettingsURL(_:withReplyEvent:)),
      forEventClass: AEEventClass(kInternetEventClass), andEventID: AEEventID(kAEGetURL))
  }
  @objc private func handleSettingsURL(_ event: NSAppleEventDescriptor, withReplyEvent reply: NSAppleEventDescriptor) {
    guard let value = event.paramDescriptor(forKeyword: AEKeyword(keyDirectObject))?.stringValue,
      let url = URL(string: value), isWirlSettingsLink(url) else { return }
    openSettingsLink()
  }
  private func openSettingsLink() {
    settingsLinkAt = Date()
    requestSettings()
  }
  func applicationDidFinishLaunching(_ notification: Notification) {
    NSApp.setActivationPolicy(.accessory)
    NSApp.appearance = FilewirlTheme.stored().appearance
    item = NSStatusBar.system.statusItem(withLength: NSStatusItem.squareLength)
    if let button = item.button {
      button.image = NSImage(
        contentsOf: Bundle.main.url(forResource: "filewirl-template", withExtension: "png")!)
      button.image?.size = NSSize(width: 20, height: 20)
      button.image?.isTemplate = true
      button.toolTip = "Filewirl"
      button.setAccessibilityLabel("Filewirl file tools")
    }
    buildMenu()
    if CommandLine.arguments.contains("--enable-login") {
      do { try setLoginEnabled(true) }
      catch { showError("Filewirl could not start at login. " + error.localizedDescription) }
    }
    NSApp.servicesProvider = self
    NSUpdateDynamicServices()
    let gestureMode = WirlDragMode.stored()
    monitor.onGesture = { [weak self] files in self?.present(files, dragging: true) }
    monitor.onEnd = { [weak self] mouseUp in
      guard let self else { return }
      let old = self.wheel
      self.invocation = UUID()
      self.preflight?.cancel()
      if mouseUp {
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.3) {
          if self.wheel === old {
            old?.close()
            self.wheel = nil
          }
        }
      } else {
        old?.close()
        self.wheel = nil
      }
    }
    monitor.setMode(gestureMode)
    gestureItem.state = monitor.enabled ? .on : .off
    if let index = CommandLine.arguments.firstIndex(of: "--smoke"),
      index + 1 < CommandLine.arguments.count
    {
      DispatchQueue.main.asyncAfter(deadline: .now() + 0.3) {
        self.present([URL(fileURLWithPath: CommandLine.arguments[index + 1])], dragging: false)
      }
    }
    if argument("--studio-smoke") != nil {
      DispatchQueue.main.asyncAfter(deadline: .now() + 0.3) {
        guard let menu = self.item.menu,
          let index = menu.items.firstIndex(where: { $0.action == #selector(self.openStudio) })
        else {
          self.finishSmoke(error: "Studio is not included in this development bundle.")
          return
        }
        menu.performActionForItem(at: index)
      }
    }
    ready = true
    let automated = CommandLine.arguments.contains("--smoke") || argument("--studio-smoke") != nil
    if !automated && !UserDefaults.standard.bool(forKey: SetupWindowController.completedKey) {
      DispatchQueue.main.asyncAfter(deadline: .now() + 0.4) { if self.setup == nil { self.showSetup() } }
    }
    if pendingSettings {
      pendingSettings = false
      DispatchQueue.main.async { self.requestSettings() }
    }
  }
  func application(_ application: NSApplication, open urls: [URL]) {
    if urls.contains(where: isWirlSettingsLink) { openSettingsLink() }
    // Files from Finder's Open With go to Studio, like a drop on its window.
    let files = urls.filter(\.isFileURL)
    if !files.isEmpty {
      if studioURL != nil { openInStudio(files) } else { present(files, dragging: false) }
    }
  }
  /// Opening Filewirl again brings up Studio. Setup comes first, and a Wirl
  /// settings link (which may arrive with the reopen) still shows Settings.
  func applicationShouldHandleReopen(_ sender: NSApplication, hasVisibleWindows flag: Bool) -> Bool {
    guard ready, studioURL != nil, setup == nil,
      UserDefaults.standard.bool(forKey: SetupWindowController.completedKey)
    else {
      requestSettings()
      return true
    }
    DispatchQueue.main.asyncAfter(deadline: .now() + 0.25) {
      if Date().timeIntervalSince(self.settingsLinkAt) > 1 { self.openStudio() }
    }
    return true
  }
  private func requestSettings() {
    guard ready else { pendingSettings = true; return }
    // During first-launch setup, reopening the app brings setup forward
    // instead of stacking Settings on top of it.
    if setup != nil || !UserDefaults.standard.bool(forKey: SetupWindowController.completedKey) {
      showSetup()
      return
    }
    showSettings()
  }
  private func buildMenu() {
    let menu = NSMenu()
    if studioURL != nil {
      let value = NSMenuItem(title: "Open Studio", action: #selector(openStudio), keyEquivalent: "")
      value.target = self
      menu.addItem(value)
    }
    for (title, selector, key) in [
      ("Choose files…", #selector(chooseFiles), "o"), ("About Filewirl", #selector(about), ""),
    ] {
      let value = NSMenuItem(title: title, action: selector, keyEquivalent: key)
      value.target = self
      menu.addItem(value)
    }
    menu.addItem(.separator())
    gestureItem = NSMenuItem(
      title: "Open Wirl when I drag files", action: #selector(toggleGesture), keyEquivalent: "")
    gestureItem.target = self
    gestureItem.state = WirlDragMode.stored() != .off ? .on : .off
    menu.addItem(gestureItem)
    let setupItem = NSMenuItem(title: "Wirl Setup…", action: #selector(showSetup), keyEquivalent: "")
    setupItem.target = self
    menu.addItem(setupItem)
    let preferences = NSMenuItem(
      title: "Settings…", action: #selector(showSettings), keyEquivalent: ",")
    preferences.target = self
    menu.addItem(preferences)
    menu.addItem(.separator())
    let stop = NSMenuItem(
      title: "Cancel current operation", action: #selector(cancelCurrentOperation),
      keyEquivalent: ".")
    stop.target = self
    menu.addItem(stop)
    let quit = NSMenuItem(title: "Quit Filewirl", action: #selector(quit), keyEquivalent: "q")
    quit.target = self
    menu.addItem(quit)
    item.menu = menu
  }
  @objc private func chooseFiles() {
    let panel = NSOpenPanel()
    panel.canChooseDirectories = false
    panel.allowsMultipleSelection = true
    panel.message = "Choose pictures, PDFs, documents, presentations, spreadsheets, data files, archives, audio or video. Wirl offers the actions that fit them. Originals stay untouched."
    NSApp.activate(ignoringOtherApps: true)
    if panel.runModal() == .OK { present(panel.urls, dragging: false) }
  }
  @objc func transformImages(
    _ pasteboard: NSPasteboard, userData: String?,
    error: AutoreleasingUnsafeMutablePointer<NSString?>
  ) {
    let files =
      pasteboard.readObjects(forClasses: [NSURL.self], options: [.urlReadingFileURLsOnly: true])
      as? [URL] ?? []
    if files.isEmpty {
      error.pointee = "Choose one or more files to use Filewirl."
      return
    }
    present(files, dragging: false)
  }
  private func present(_ files: [URL], dragging: Bool) {
    guard !files.isEmpty else { return }
    if busy {
      // A drag is over by the time the job ends, so only chosen files wait.
      if !dragging {
        waiting = files
        NSApp.activate(ignoringOtherApps: true)
        NSSound.beep()
        feedback.note("Your new selection opens when this finishes.")
      }
      return
    }
    preflight?.cancel()
    let process = ActiveProcess()
    preflight = process
    let ticket = UUID()
    invocation = ticket
    wheel?.close()
    wheel = nil
    Task { @MainActor in
      do {
        var infos: [ImageInfo] = []
        var pdfs: [PdfInfo] = []
        var others: [FileInfo] = []
        var imageFormats: [String: String] = [:]
        let studio = studioURL != nil
        let alone = files.count == 1
        let facts = try await Engine.each(files) { file in
          try await Self.recognise(file, alone: alone, active: process, studio: studio)
        }
        for (file, fact) in zip(files, facts) {
          switch fact {
          case .image(let info):
            infos.append(info)
            imageFormats[file.path] = info.format
          case .pdf(let info): pdfs.append(info)
          case .other(let info): others.append(info)
          }
        }
        guard invocation == ticket else { return }
        inspected = imageFormats
        if dragging && !monitor.mode.acceptsDrag(
          mousePressed: NSEvent.pressedMouseButtons & 1 != 0,
          shiftPressed: NSEvent.modifierFlags.contains(.shift))
        {
          return
        }
        var preferences = WirlPreferences.stored()
        if CommandLine.arguments.contains("--smoke"), let title = argument("--format") {
          // Automated checks choose actions by title; pin it for this run only.
          let all = WirlAction.eligible(
            infos, pdfs: pdfs, files: others, preferences: preferences, mediaEngine: Engine.hasMediaEngine,
            openEngine: Engine.hasMediaEngine && Engine.mediaEngineIsOpen)
          if let wanted = all.first(where: { $0.title == title }) { preferences.favourites.insert(wanted.id) }
        }
        var actions = WirlAction.forSelection(
          infos, pdfs: pdfs, files: others, studio: studioURL != nil, preferences: preferences,
          mediaEngine: Engine.hasMediaEngine,
          openEngine: Engine.hasMediaEngine && Engine.mediaEngineIsOpen)
        // Mixed kinds of file have no quick action; Studio sorts them by type.
        guard !actions.isEmpty || studioURL != nil else {
          if !dragging { showError("Filewirl has no quick actions for this mix of files. Open them in Filewirl Studio.") }
          return
        }
        actions = WirlAction.wheel(actions, studio: studioURL != nil)
        wheel = WirlPanel(
          files: files, actions: actions, dragging: dragging,
          requireShift: dragging && monitor.mode == .shift, favourites: preferences.favourites,
          onToggleFavourite: { action in WirlPreferences.toggleFavourite(action.id) }
        ) { [weak self] selected, action in self?.perform(selected, action: action) }
        if CommandLine.arguments.contains("--smoke") {
          if let path = argument("--capture"), let view = wheel?.contentView,
            let bitmap = view.bitmapImageRepForCachingDisplay(in: view.bounds)
          {
            view.cacheDisplay(in: view.bounds, to: bitmap)
            try bitmap.representation(using: .png, properties: [:])?.write(
              to: URL(fileURLWithPath: path))
          }
          DispatchQueue.main.asyncAfter(deadline: .now() + 0.3) {
            guard self.wheel?.activateActionForTesting(self.argument("--format") ?? "WebP") == true
            else {
              self.finishSmoke(error: "The requested native action was unavailable.")
              return
            }
          }
        }
      } catch {
        guard invocation == ticket else { return }
        if !dragging {
          showError(error.localizedDescription)
        } else if monitor.mode == .shift, NSEvent.modifierFlags.contains(.shift), !(error is CancellationError) {
          // Shift was held on purpose, so say why no wheel came. The banner
          // takes no focus and leaves the drag alone.
          feedback.finished(FeedbackOutcome(failures: [error.localizedDescription]))
        }
        if CommandLine.arguments.contains("--smoke") {
          finishSmoke(error: error.localizedDescription)
        }
      }
    }
  }
  /// What one chosen file is, as far as its actions need to know.
  private enum Fact: Sendable {
    case image(ImageInfo)
    case pdf(PdfInfo)
    case other(FileInfo)
  }
  private static func recognise(_ file: URL, alone: Bool, active: ActiveProcess, studio: Bool) async throws -> Fact {
    let ext = file.pathExtension.lowercased()
    // A first part carries the whole file's signature, so go by the name.
    if WirlAction.isNumberedPart(ext) {
      let bytes = (try? file.resourceValues(forKeys: [.fileSizeKey]).fileSize) ?? 0
      return .other(FileInfo(family: "other", format: "part", bytes: UInt64(bytes)))
    }
    if ext == "pdf" { return .pdf(try await pdfInfo(file, active: active, studio: studio)) }
    // Pictures are inspected by the image engine; anything else is recognised
    // by the file worker first, so an unknown file gets no actions.
    if !imageExtensions.contains(ext) {
      let info = try await Engine.inspectFile(file, active: active)
      switch info.family {
      case "image": break
      case "pdf": return .pdf(try await pdfInfo(file, active: active, studio: studio))
      default: return .other(info)
      }
    }
    let picture = try await Engine.inspect(file, active: active)
    // A moving GIF on its own has tools that keep it moving. Among other
    // pictures it is used as its first frame.
    if alone, picture.animated == true, picture.format == "gif" {
      return .other(try await Engine.inspectFile(file, active: active))
    }
    return .image(picture)
  }
  /// A protected PDF still gets a wheel when Studio can ask for its password.
  private static func pdfInfo(_ file: URL, active: ActiveProcess, studio: Bool) async throws -> PdfInfo {
    do {
      return try await Engine.inspectPDF(file, active: active)
    } catch EngineFailure.locked where studio {
      let bytes = (try? file.resourceValues(forKeys: [.fileSizeKey]).fileSize) ?? 0
      return PdfInfo(pages: 0, bytes: UInt64(bytes), locked: true)
    } catch EngineFailure.message(let message) {
      // A file that says it is a PDF but cannot be read can still be repaired.
      let handle = try FileHandle(forReadingFrom: file)
      defer { try? handle.close() }
      guard try handle.read(upToCount: 5) == Data("%PDF-".utf8), !active.wasCancelled else {
        throw EngineFailure.message(message)
      }
      let bytes = (try? file.resourceValues(forKeys: [.fileSizeKey]).fileSize) ?? 0
      return PdfInfo(pages: 0, bytes: UInt64(bytes), damaged: true)
    }
  }
  /// Picture file extensions the image engine reads directly.
  static let imageExtensions: Set<String> = [
    "jpg", "jpeg", "jpe", "png", "webp", "gif", "bmp", "tif", "tiff", "ico", "heic", "heif", "avif",
    "jp2", "j2k", "jxl", "svg",
  ]
  static func stage(for tool: String, count: Int) -> String {
    let files = count == 1 ? "your file" : "\(count) files"
    return switch tool {
    case "archive-extract": "Extracting \(files)…"
    case "archive-create": "Compressing \(files)…"
    case "document-merge", "sheet-merge", "csv-merge": "Combining \(files)…"
    case "audio-merge": "Joining \(files)…"
    case "file-join": "Joining the parts…"
    case "pdf-repair": "Repairing your PDF…"
    case "data-format": "Formatting \(files)…"
    default: "Converting \(files)…"
    }
  }
  /// Runs one job that writes one or more verified outputs.
  private func performMany(
    _ files: [URL], stage: String,
    job: @escaping @MainActor (ActiveProcess, @escaping @Sendable (WorkerEvent) -> Void) async throws -> FeedbackOutcome
  ) {
    busy = true
    let process = ActiveProcess()
    active = process
    feedback.processing(
      file: files.count == 1 ? files[0].lastPathComponent : "\(files.count) files", stage: stage,
      cancel: { [weak self] in self?.cancel() })
    task = Task { @MainActor in
      var outcome = FeedbackOutcome()
      do {
        outcome = try await job(process) { _ in }
      } catch is CancellationError {
        outcome.cancelled = true
      } catch {
        if process.wasCancelled { outcome.cancelled = true } else { outcome.failures = [error.localizedDescription] }
      }
      finish(outcome, files: files)
    }
  }
  /// Runs one job that turns several inputs into one verified document or image.
  private func performSingle(
    _ files: [URL], stage: String,
    job: @escaping @MainActor (ActiveProcess, @escaping @Sendable (WorkerEvent) -> Void) async throws -> ConvertedFile
  ) {
    busy = true
    let process = ActiveProcess()
    active = process
    feedback.processing(
      file: files.count == 1 ? files[0].lastPathComponent : "\(files.count) files", stage: stage,
      cancel: { [weak self] in self?.cancel() })
    task = Task { @MainActor in
      var outcome = FeedbackOutcome()
      do {
        outcome.results = [try await job(process) { _ in }]
      } catch is CancellationError {
        outcome.cancelled = true
      } catch {
        if process.wasCancelled { outcome.cancelled = true } else { outcome.failures = [error.localizedDescription] }
      }
      finish(outcome, files: files)
    }
  }
  private func finish(_ outcome: FeedbackOutcome, files: [URL]) {
    busy = false
    active = nil
    task = nil
    feedback.finished(outcome, onOpenStudio: studioURL == nil ? nil : { [weak self] in self?.openInStudio(files) })
    smokeResults = outcome.results
    if CommandLine.arguments.contains("--smoke") { finishSmoke(error: outcome.failures.first) }
    if quitAfterJob {
      NSApp.reply(toApplicationShouldTerminate: true)
      return
    }
    let next = waiting
    waiting = []
    present(next, dragging: false)
  }
  /// Every format the engine can write from a still image, for the format menu.
  private static let menuFormats: [(String, String)] = [
    ("jpeg", "JPEG"), ("png", "PNG"), ("webp", "WebP"), ("avif", "AVIF"), ("heif", "HEIC"),
    ("jxl", "JPEG XL (lossless)"), ("tiff", "TIFF"), ("bmp", "BMP"), ("gif", "GIF"), ("ico", "ICO icon"),
  ]
  /// Pops up a menu at the pointer for a destination format and quality preset.
  private func chooseFormat() -> String? {
    let menu = NSMenu(title: "Convert to")
    menu.autoenablesItems = false
    let header = NSMenuItem(title: "Convert to", action: nil, keyEquivalent: "")
    header.isEnabled = false
    menu.addItem(header)
    for (index, entry) in Self.menuFormats.enumerated() {
      let item = NSMenuItem(title: entry.1, action: #selector(menuChoice(_:)), keyEquivalent: "")
      item.target = self
      item.tag = index
      menu.addItem(item)
    }
    menu.addItem(.separator())
    let qualityHeader = NSMenuItem(title: "Quality", action: nil, keyEquivalent: "")
    qualityHeader.isEnabled = false
    menu.addItem(qualityHeader)
    let current = WirlQuality.stored()
    for (index, preset) in WirlQuality.allCases.enumerated() {
      let item = NSMenuItem(title: preset.title, action: #selector(menuChoice(_:)), keyEquivalent: "")
      item.target = self
      item.tag = 100 + index
      item.state = preset == current ? .on : .off
      item.toolTip = preset.explanation
      menu.addItem(item)
    }
    while true {
      menuSelection = nil
      NSApp.activate(ignoringOtherApps: true)
      menu.popUp(positioning: nil, at: NSEvent.mouseLocation, in: nil)
      guard let tag = menuSelection else { return nil }
      if tag >= 100 {
        // Changing the preset keeps the menu open for the format choice.
        let preset = WirlQuality.allCases[tag - 100]
        UserDefaults.standard.set(preset.rawValue, forKey: "wirlQuality")
        for item in menu.items where item.tag >= 100 { item.state = item.tag == tag ? .on : .off }
        continue
      }
      return Self.menuFormats[tag].0
    }
  }
  private var menuSelection: Int?
  @objc private func menuChoice(_ sender: NSMenuItem) { menuSelection = sender.tag }

  private func perform(_ files: [URL], action: WirlAction) {
    guard !busy else { return }
    wheel = nil
    if !CommandLine.arguments.contains("--smoke") { WirlPreferences.recordUse(action.id) }
    var options: [String: any Sendable] = [:]
    var target: String?
    var applyQuality = false
    switch action.kind {
    case .convert(let format):
      target = format
      applyQuality = true
    case .chooseFormat:
      guard let format = chooseFormat() else { return }
      target = format
      applyQuality = true
    case .rotate: options["rotate"] = 90
    case .crop(let width, let height):
      let crop: [String: Int]?
      if CommandLine.arguments.contains("--smoke"), let value = argument("--crop") {
        crop = cropRegion(
          value.split(separator: ",").map(String.init), width: width, height: height)
      } else {
        crop = cropSettings(width: width, height: height)
      }
      guard let crop else {
        if CommandLine.arguments.contains("--smoke") {
          finishSmoke(error: "Invalid crop rectangle.")
        }
        return
      }
      options["crop"] = crop
    case .metadata: break
    case .details:
      showDetails(files)
      return
    case .studio:
      openInStudio(files)
      return
    case .studioTool(let tool):
      openInStudio(files, tool: tool)
      return
    case .fileTool(let tool, let to):
      performMany(files, stage: Self.stage(for: tool, count: files.count)) { process, events in
        try await Engine.fileTool(tool, inputs: files, to: to, active: process, onEvent: events)
      }
      return
    case .combine:
      performSingle(files, stage: "Combining \(files.count) images…") { process, events in
        try await Engine.combine(files, options: ["layout": "row", "format": "png"], active: process, onEvent: events)
      }
      return
    case .imagesToPdf:
      let payload: [String: Any] = [
        "protocol": 1, "operation": "images_to_pdf",
        "inputs": files.map { ["input": $0.path] }, "options": [String: Any](), "output_dir": NSNull(),
      ]
      let request = (try? JSONSerialization.data(withJSONObject: payload)) ?? Data()
      performSingle(files, stage: "Making a PDF…") { process, events in
        try await Engine.document(request, inputs: files, active: process, onEvent: events)
      }
      return
    case .pdfMerge, .pdfCompress, .pdfToImages:
      let kind = action.kind
      let stage: String =
        switch kind {
        case .pdfMerge: "Merging \(files.count) PDFs…"
        case .pdfCompress: "Compressing your PDF…"
        default: "Saving pages as images…"
        }
      performSingle(files, stage: stage) { process, events in
        var pages: [[Int]] = []
        for (index, file) in files.enumerated() {
          let info = try await Engine.inspectPDF(file, active: process)
          pages.append([index, 1, info.pages, 0])
        }
        var payload: [String: Any] = [
          "protocol": 1, "inputs": files.map(\.path), "output_dir": NSNull(),
        ]
        switch kind {
        case .pdfToImages:
          payload["operation"] = "pdf_to_images"
          payload["export"] = ["format": "png", "dpi": 150]
        case .pdfCompress:
          payload["operation"] = "pdf_organize"
          payload["pages"] = pages
          payload["options"] = [
            "compress": true, "repack": true, "smaller_only": true, "images": ["quality": 70, "max_edge": 2000],
          ]
        default:
          payload["operation"] = "pdf_organize"
          payload["pages"] = pages
          payload["options"] = ["compress": true]
        }
        let request = try JSONSerialization.data(withJSONObject: payload)
        return try await Engine.document(request, inputs: files, active: process, onEvent: events)
      }
      return
    case .resize:
      let settings: [String: any Sendable]?
      if CommandLine.arguments.contains("--smoke"), let text = argument("--resize") {
        let values = text.components(separatedBy: ",")
        settings =
          values.count == 5
          ? resizeOptions(
            mode: Int(values[0]) ?? -1,
            width: values[1], height: values[2], percent: values[3], allowUpscale: values[4] == "1")
          : nil
      } else {
        settings = resizeSettings()
      }
      guard let settings else {
        if CommandLine.arguments.contains("--smoke") {
          finishSmoke(error: "Invalid resize settings.")
        }
        return
      }
      options = settings
    case .compress:
      let settings: ImageCompressionSettings?
      if CommandLine.arguments.contains("--smoke"), let value = argument("--compress") {
        let fields = value.components(separatedBy: ",")
        settings = fields.count == 5 ? compressionOptions(mode: Int(fields[0]) ?? -1,
          kilobytes: fields[1], maximum: fields[2], minimum: fields[3], downscale: fields[4] == "1") : nil
      } else { settings = compressionSettings() }
      guard let settings else {
        if CommandLine.arguments.contains("--smoke") { finishSmoke(error: "Invalid compression settings.") }
        return
      }
      target = settings.format
      options = settings.options
    }
    busy = true
    let process = ActiveProcess()
    active = process
    let selectedTarget = target
    let selectedOptions = options
    let quality = WirlQuality.stored()
    let formats = inspected
    feedback.processing(
      file: files[0].lastPathComponent, stage: "Preparing your new file…", index: 0, total: files.count,
      cancel: { [weak self] in self?.cancel() })
    task = Task { @MainActor in
      var outcome = FeedbackOutcome()
      for (index, file) in files.enumerated() {
        if Task.isCancelled || process.wasCancelled {
          outcome.cancelled = true
          break
        }
        do {
          let source: String
          if let known = formats[file.path] {
            source = known
          } else {
            source = try await Engine.inspect(file, active: process).format
          }
          let format = selectedTarget ?? source
          var fileOptions = selectedOptions
          if applyQuality {
            fileOptions.merge(quality.options(to: format, source: source)) { current, _ in current }
          }
          let output = try await Engine.convert(
            file, format: format, options: fileOptions, active: process
          ) { [weak self] event in
            guard let stage = event.stage else { return }
            Task { @MainActor [weak self] in
              guard let self, self.busy, self.active === process else { return }
              self.feedback.processing(
                file: file.lastPathComponent, stage: self.stageTitle(stage), index: index,
                total: files.count, cancel: { [weak self] in self?.cancel() })
            }
          }
          outcome.results.append(output)
        } catch is CancellationError {
          outcome.cancelled = true
          break
        } catch {
          if process.wasCancelled {
            outcome.cancelled = true
            break
          }
          outcome.failures.append(file.lastPathComponent + ": " + error.localizedDescription)
        }
      }
      finish(outcome, files: files)
    }
  }
  private func stageTitle(_ stage: String) -> String {
    switch stage {
    case "waiting": "Waiting for another job…"
    case "reading": "Reading your image…"
    case "decoding": "Opening your image…"
    case "transforming": "Editing your image…"
    case "encoding": "Creating a new image…"
    case "validating": "Checking the result…"
    case "committing": "Saving beside the original…"
    default: "Processing…"
    }
  }
  @objc private func cancelCurrentOperation() { cancel() }
  /// Cancel is offered only while there is something to cancel.
  func validateMenuItem(_ item: NSMenuItem) -> Bool {
    item.action != #selector(cancelCurrentOperation) || busy
  }
  private func cancel() {
    active?.cancel()
    task?.cancel()
  }
  private func showError(_ message: String) {
    let alert = NSAlert()
    alert.messageText = "Filewirl couldn’t finish that."
    alert.informativeText = message
    alert.addButton(withTitle: "OK")
    NSApp.activate(ignoringOtherApps: true)
    alert.runInView()
  }
  private func compressionSettings() -> ImageCompressionSettings? {
    let alert = NSAlert()
    alert.messageText = "Compress to a size limit"
    alert.informativeText = "Save a new JPEG or WebP within the measured byte limit. WebP preserves transparency; JPEG uses white behind transparent pixels. Quality and dimensions change only within your settings. Originals stay untouched."
    let view = NSView(frame: NSRect(x: 0, y: 0, width: 350, height: 192))
    let format = NSPopUpButton(frame: NSRect(x: 180, y: 156, width: 170, height: 28), pullsDown: false)
    format.addItems(withTitles: ["JPEG", "WebP (lossy RGB)"])
    format.setAccessibilityLabel("Compression format")
    let formatLabel = NSTextField(labelWithString: "Format")
    formatLabel.frame = NSRect(x: 0, y: 160, width: 170, height: 20)
    view.addSubview(formatLabel); view.addSubview(format)
    var fields: [NSTextField] = []
    for (index, entry) in [("Maximum KB", compressionDefaults.kilobytes), ("Maximum quality", compressionDefaults.maximum), ("Minimum quality", compressionDefaults.minimum)].enumerated() {
      let y = CGFloat(120 - index * 36)
      let label = NSTextField(labelWithString: entry.0); label.frame = NSRect(x: 0, y: y + 4, width: 170, height: 20)
      let field = NSTextField(string: entry.1); field.frame = NSRect(x: 180, y: y, width: 170, height: 26)
      field.setAccessibilityLabel(entry.0); fields.append(field); view.addSubview(label); view.addSubview(field)
    }
    let smaller = NSButton(checkboxWithTitle: "Allow smaller dimensions if needed", target: nil, action: nil)
    smaller.frame = NSRect(x: 0, y: 4, width: 350, height: 24); smaller.state = compressionDefaults.downscale ? .on : .off
    view.addSubview(smaller); alert.accessoryView = view
    alert.addButton(withTitle: "Create new copies"); alert.addButton(withTitle: "Cancel")
    NSApp.activate(ignoringOtherApps: true)
    guard alert.runInView() == .alertFirstButtonReturn else { return nil }
    guard let value = compressionOptions(mode: format.indexOfSelectedItem, kilobytes: fields[0].stringValue,
      maximum: fields[1].stringValue, minimum: fields[2].stringValue, downscale: smaller.state == .on)
    else { showError("Use a size from 0.001 to 134217.728 KB (1 KB = 1,000 bytes) and qualities from 1 to 100, with minimum no higher than maximum."); return nil }
    return value
  }
  @objc private func showSetup() {
    if let setup { setup.show(); return }
    let controller = SetupWindowController(monitor: monitor) { [weak self] mode in
      guard let self else { return }
      if self.monitor.setMode(mode) {
        UserDefaults.standard.set(mode.rawValue, forKey: "wirlDragMode")
      }
      self.gestureItem.state = self.monitor.enabled ? .on : .off
    }
    controller.onClose = { [weak self] in self?.setup = nil }
    setup = controller
    controller.show()
  }
  @objc private func toggleGesture() {
    let enabled = !monitor.enabled
    guard monitor.setMode(enabled ? .shift : .off) else {
      gestureItem.state = .off
      showError(
        "Mouse observation could not start. Use Choose files or the Finder Service instead.")
      return
    }
    UserDefaults.standard.set(monitor.mode.rawValue, forKey: "wirlDragMode")
    gestureItem.state = enabled ? .on : .off
  }
  private func resizeSettings() -> [String: any Sendable]? {
    let alert = NSAlert()
    alert.messageText = "Resize images"
    alert.informativeText =
      "Fit and percentage keep proportions. Exact dimensions can stretch the image. Enlargement interpolates pixels; it does not restore detail."
    let settings = ImageResizeSettingsView()
    alert.accessoryView = settings
    alert.addButton(withTitle: "Create resized copies")
    alert.addButton(withTitle: "Cancel")
    NSApp.activate(ignoringOtherApps: true)
    guard alert.runInView() == .alertFirstButtonReturn else { return nil }
    guard
      let options = resizeOptions(
        mode: settings.method.indexOfSelectedItem,
        width: settings.width.stringValue, height: settings.height.stringValue,
        percent: settings.percent.stringValue, allowUpscale: settings.enlarge.state == .on)
    else {
      showError(
        "Enter positive whole numbers. Pixel dimensions are limited to 16384; percentages above 100 need enlargement enabled."
      )
      return nil
    }
    return options
  }
  private func cropSettings(width: Int, height: Int) -> [String: Int]? {
    let alert = NSAlert()
    alert.messageText = "Crop images"
    alert.informativeText =
      "Enter pixels from the top-left of the oriented original. The rectangle applies to every selected image. For a visual preview, use Crop image in Studio."
    let view = NSView(frame: NSRect(x: 0, y: 0, width: 300, height: 136))
    let labels = ["X", "Y", "Width", "Height"]
    let defaults = [0, 0, width, height]
    var fields: [NSTextField] = []
    for index in 0..<4 {
      let label = NSTextField(labelWithString: labels[index])
      label.frame = NSRect(x: 0, y: 102 - index * 32, width: 100, height: 24)
      let field = NSTextField(string: String(defaults[index]))
      field.frame = NSRect(x: 110, y: 102 - index * 32, width: 180, height: 24)
      field.setAccessibilityLabel("Crop " + labels[index].lowercased())
      view.addSubview(label)
      view.addSubview(field)
      fields.append(field)
    }
    alert.accessoryView = view
    alert.addButton(withTitle: "Create cropped copies")
    alert.addButton(withTitle: "Cancel")
    NSApp.activate(ignoringOtherApps: true)
    guard alert.runInView() == .alertFirstButtonReturn else { return nil }
    guard let crop = cropRegion(fields.map(\.stringValue), width: width, height: height) else {
      showError("Enter whole pixels and keep the crop inside every selected image.")
      return nil
    }
    return crop
  }
  @objc private func showSettings() {
    if let settings { NSApp.activate(ignoringOtherApps: true); settings.makeKeyAndOrderFront(nil); return }
    let alert = NSAlert()
    settings = alert.window
    defer { settings = nil }
    alert.messageText = "Filewirl settings"
    alert.informativeText =
      "Filewirl stays in the menu bar when Studio closes. To open Wirl, use the Finder Service, or let it open while you drag files: Automatic opens it on every file drag, Hold Shift only while you hold Shift. Some file managers don’t share what is being dragged, so Wirl may not open from them. All processing stays on this Mac."
    let view = NSView(frame: NSRect(x: 0, y: 0, width: 340, height: 214))
    let qualityLabel = NSTextField(labelWithString: "Wirl conversion quality")
    qualityLabel.frame = NSRect(x: 0, y: 186, width: 340, height: 20)
    let quality = NSPopUpButton(frame: NSRect(x: 0, y: 154, width: 340, height: 26))
    quality.addItems(withTitles: WirlQuality.allCases.map(\.title))
    quality.selectItem(at: WirlQuality.allCases.firstIndex(of: WirlQuality.stored()) ?? 0)
    quality.setAccessibilityLabel("Wirl conversion quality")
    for (index, preset) in WirlQuality.allCases.enumerated() { quality.item(at: index)?.toolTip = preset.explanation }
    view.addSubview(qualityLabel)
    view.addSubview(quality)
    let login = NSButton(checkboxWithTitle: "Start Filewirl when I log in", target: nil, action: nil)
    login.frame = NSRect(x: 0, y: 126, width: 340, height: 24)
    let loginPending = LoginItem.state == .requiresApproval
    login.state = loginEnabled() || loginPending ? .on : .off
    let loginShown = login.state
    if loginPending { login.title = "Start Filewirl when I log in (needs approval)" }
    if !loginSupported {
      login.isEnabled = false
      login.toolTip = "Starting at login needs macOS 13 or newer. Add Filewirl in System Settings → Users & Groups → Login Items."
    }
    let gestureLabel = NSTextField(labelWithString: "Open Wirl when I drag files")
    gestureLabel.frame = NSRect(x: 0, y: 98, width: 340, height: 20)
    let gesture = NSPopUpButton(frame: NSRect(x: 0, y: 66, width: 340, height: 26))
    gesture.addItems(withTitles: WirlDragMode.allCases.map(\.title))
    gesture.selectItem(at: WirlDragMode.allCases.firstIndex(of: monitor.mode) ?? 0)
    gesture.setAccessibilityLabel("Open Wirl when I drag files")
    view.addSubview(login)
    view.addSubview(gestureLabel)
    view.addSubview(gesture)
    let label = NSTextField(labelWithString: "Appearance")
    label.frame = NSRect(x: 0, y: 6, width: 100, height: 20)
    let appearance = NSSegmentedControl(
      labels: FilewirlTheme.allCases.map(\.title), trackingMode: .selectOne, target: nil,
      action: nil)
    appearance.frame = NSRect(x: 100, y: 2, width: 240, height: 28)
    appearance.selectedSegment = FilewirlTheme.allCases.firstIndex(of: FilewirlTheme.stored()) ?? 0
    appearance.setAccessibilityLabel("Appearance")
    view.addSubview(label)
    view.addSubview(appearance)
    alert.accessoryView = view
    alert.addButton(withTitle: "Save")
    alert.addButton(withTitle: "Cancel")
    alert.addButton(withTitle: "Wirl Setup…")
    alert.addButton(withTitle: "Reset to Defaults")
    NSApp.activate(ignoringOtherApps: true)
    let response = alert.runInView()
    if response.rawValue == NSApplication.ModalResponse.alertThirdButtonReturn.rawValue + 1 {
      WirlPreferences.reset()
      NSApp.appearance = nil
      _ = monitor.setMode(.off)
      gestureItem.state = .off
      return
    }
    if response == .alertThirdButtonReturn {
      DispatchQueue.main.async { self.showSetup() }
      return
    }
    if response == .alertFirstButtonReturn {
      UserDefaults.standard.set(WirlQuality.allCases[quality.indexOfSelectedItem].rawValue, forKey: "wirlQuality")
      let theme = FilewirlTheme.allCases[appearance.selectedSegment]
      UserDefaults.standard.set(theme.rawValue, forKey: "appearance")
      NSApp.appearance = theme.appearance
      let requested = WirlDragMode.allCases[gesture.indexOfSelectedItem]
      if monitor.setMode(requested) {
        UserDefaults.standard.set(requested.rawValue, forKey: "wirlDragMode")
        gestureItem.state = monitor.enabled ? .on : .off
      } else {
        showError("macOS could not start the drag observer. Use the Finder Service or Choose files.")
      }
      do {
        // Only a change is acted on, so saving something else keeps a pending approval.
        if loginSupported, login.state != loginShown { try setLoginEnabled(login.state == .on) }
      } catch {
        showError("The login setting could not be changed. Install Filewirl in Applications and try again. " + error.localizedDescription)
      }
    }
  }
  private var loginSupported: Bool { LoginItem.state != .unsupported }
  private func loginEnabled() -> Bool { LoginItem.state == .enabled }
  private func setLoginEnabled(_ enabled: Bool) throws {
    if enabled {
      if LoginItem.state != .enabled { try LoginItem.register() }
      if LoginItem.state == .requiresApproval { LoginItem.openSettings() }
    } else {
      try LoginItem.unregister()
    }
  }
  @objc private func about() {
    let alert = NSAlert()
    alert.messageText = "Filewirl"
    alert.informativeText =
      "Filewirl \(AppVersion.display)\n\nOffline desktop file tools.\n\nCopyright © 2026 Rohit Kumar Pulamarasetty.\nApache License 2.0. Branding has separate terms.\n\nImages, PDFs, documents, spreadsheets, archives, audio and video tools that run entirely on this computer. Open Filewirl Studio for everything, or use Wirl for quick actions on the files you pick."
    alert.icon = NSImage(
      contentsOf: Bundle.main.url(forResource: "filewirl", withExtension: "png")!)
    alert.addButton(withTitle: "Done")
    alert.addButton(withTitle: "Licenses")
    alert.addButton(withTitle: "GitHub")
    NSApp.activate(ignoringOtherApps: true)
    switch alert.runInView() {
    case .alertSecondButtonReturn:
      if let file = Bundle.main.url(forResource: "RUST-NOTICES", withExtension: "txt") {
        NSWorkspace.shared.open(file)
      }
    case .alertThirdButtonReturn:
      NSWorkspace.shared.open(URL(string: "https://github.com/RohitPulamarasetty/filewirl")!)
    default: break
    }
  }
  private var studioURL: URL? {
    Bundle.main.url(forResource: "Filewirl Studio", withExtension: "app")
  }
  @objc private func openStudio() {
    guard let studioURL else { return }
    if let smoke = argument("--studio-smoke"), let receipt = argument("--receipt") {
      // Automated checks start this bundle's own Studio directly. LaunchServices
      // would hand the request to an installed Studio with the same identifier.
      let process = Process()
      process.executableURL = studioURL.appendingPathComponent("Contents/MacOS/filewirl-studio")
      process.arguments = ["--smoke", smoke, receipt]
      process.terminationHandler = { _ in
        DispatchQueue.main.async { NSApp.terminate(nil) }
      }
      do { try process.run() } catch { finishSmoke(error: error.localizedDescription) }
      return
    }
    Task {
      do {
        _ = try await NSWorkspace.shared.openApplication(
          at: studioURL, configuration: NSWorkspace.OpenConfiguration())
      } catch { showError(error.localizedDescription) }
    }
  }
  private func showDetails(_ files: [URL]) {
    let lines = files.prefix(12).map { file in
      let values = try? file.resourceValues(forKeys: [.fileSizeKey, .localizedTypeDescriptionKey])
      let size = ByteCountFormatter.string(fromByteCount: Int64(values?.fileSize ?? 0), countStyle: .file)
      return "\(file.lastPathComponent)\n\(values?.localizedTypeDescription ?? "File") · \(size)"
    }
    let alert = NSAlert()
    alert.messageText = files.count == 1 ? "File details" : "\(files.count) files"
    alert.informativeText =
      lines.joined(separator: "\n\n") + (files.count > 12 ? "\n\nAnd \(files.count - 12) more." : "")
    NSApp.activate(ignoringOtherApps: true)
    alert.runInView()
  }
  /// Hands files to Studio as an open-documents event, the same path as
  /// Finder's Open With; Studio opens the matching catalogue or chosen tool.
  /// An open-documents event cannot name a tool, so one is left as a short-lived
  /// note in Studio's own data folder. The note holds no file names.
  private func openInStudio(_ files: [URL], tool: String? = nil) {
    guard let studioURL else { return }
    if let identifier = Bundle(url: studioURL)?.bundleIdentifier,
      let support = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask).first
    {
      let folder = support.appendingPathComponent(identifier, isDirectory: true)
      // An explicit catalogue request replaces any unconsumed tool request.
      try? FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
      let destination: Any = tool.map { $0 as Any } ?? NSNull()
      try? JSONSerialization.data(withJSONObject: ["tool": destination])
        .write(to: folder.appendingPathComponent("handoff.json"), options: .atomic)
    }
    Task {
      do {
        let config = NSWorkspace.OpenConfiguration()
        config.activates = true
        _ = try await NSWorkspace.shared.open(files, withApplicationAt: studioURL, configuration: config)
        if CommandLine.arguments.contains("--smoke") { finishSmoke(error: nil) }
      } catch {
        showError(error.localizedDescription)
        if CommandLine.arguments.contains("--smoke") { finishSmoke(error: error.localizedDescription) }
      }
    }
  }
  @objc private func quit() { NSApp.terminate(nil) }
  /// Filewirl is one app to the person, so quitting it quits Studio too.
  /// Studio stops its own running job cleanly. Automated runs leave it alone.
  private func quitStudio() {
    guard let studioURL, let identifier = Bundle(url: studioURL)?.bundleIdentifier,
      !CommandLine.arguments.contains("--smoke"), argument("--studio-smoke") == nil
    else { return }
    let mine = studioURL.resolvingSymlinksInPath().path
    for studio in NSRunningApplication.runningApplications(withBundleIdentifier: identifier)
    where studio.bundleURL?.resolvingSymlinksInPath().path == mine {
      studio.terminate()
    }
  }
  func applicationShouldTerminate(_ sender: NSApplication) -> NSApplication.TerminateReply {
    quitStudio()
    if busy {
      quitAfterJob = true
      cancel()
      return .terminateLater
    }
    preflight?.cancel()
    return .terminateNow
  }
  private func argument(_ key: String) -> String? {
    guard let index = CommandLine.arguments.firstIndex(of: key),
      index + 1 < CommandLine.arguments.count
    else { return nil }
    return CommandLine.arguments[index + 1]
  }
  private func finishSmoke(error: String?) {
    if let path = argument("--receipt") {
      let payload: [String: Any] = [
        "error": error as Any? ?? NSNull(),
        "outputs": smokeResults.map { ["path": $0.output, "bytes": $0.outputBytes] },
      ]
      if let bytes = try? JSONSerialization.data(withJSONObject: payload, options: [.prettyPrinted])
      {
        try? bytes.write(to: URL(fileURLWithPath: path), options: .withoutOverwriting)
      }
    }
    DispatchQueue.main.asyncAfter(deadline: .now() + 0.4) { NSApp.terminate(nil) }
  }
}

@MainActor
private final class ImageResizeSettingsView: NSView {
  let method = NSPopUpButton(frame: .zero, pullsDown: false)
  let width = NSTextField(string: "1200")
  let height = NSTextField(string: "")
  let percent = NSTextField(string: "50")
  let enlarge = NSButton(checkboxWithTitle: "Allow enlargement", target: nil, action: nil)
  private let widthLabel = NSTextField(labelWithString: "Width (px)")
  private let heightLabel = NSTextField(labelWithString: "Height (px)")
  private let percentLabel = NSTextField(labelWithString: "Scale (%)")
  init() {
    super.init(frame: NSRect(x: 0, y: 0, width: 340, height: 154))
    method.addItems(withTitles: ["Fit within pixels", "Exact dimensions", "Percentage"])
    method.frame = NSRect(x: 0, y: 122, width: 340, height: 28)
    method.setAccessibilityLabel("Resize method")
    method.target = self
    method.action = #selector(updateFields)
    addSubview(method)
    for (label, field, y) in [
      (widthLabel, width, 86), (heightLabel, height, 52), (percentLabel, percent, 86),
    ] {
      label.frame = NSRect(x: 0, y: CGFloat(y), width: 140, height: 25)
      field.frame = NSRect(x: 150, y: CGFloat(y), width: 185, height: 25)
      field.setAccessibilityLabel(label.stringValue)
      addSubview(label)
      addSubview(field)
    }
    height.placeholderString = "Optional for fit"
    enlarge.frame = NSRect(x: 0, y: 8, width: 340, height: 26)
    addSubview(enlarge)
    updateFields()
  }
  required init?(coder: NSCoder) { return nil }
  @objc private func updateFields() {
    let percentage = method.indexOfSelectedItem == 2
    for view in [widthLabel, width, heightLabel, height] { view.isHidden = percentage }
    percentLabel.isHidden = !percentage
    percent.isHidden = !percentage
    height.placeholderString = method.indexOfSelectedItem == 1 ? "Required" : "Optional for fit"
  }
}

/// The version shown to people. It comes from the app bundle, which the build
/// stamps from the VERSION file (see scripts/version.py), so no number is typed
/// into the source. Release builds carry the full release name (for example
/// 0.3.1-preview.1) in FilewirlRelease; macOS itself wants a numeric-only
/// CFBundleShortVersionString.
enum AppVersion {
  static var display: String {
    let info = Bundle.main.infoDictionary
    return (info?["FilewirlRelease"] as? String)
      ?? (info?["CFBundleShortVersionString"] as? String)
      ?? "unknown version"
  }
}
