import AppKit
import Carbon
import UniformTypeIdentifiers
import ServiceManagement

@MainActor
final class AppDelegate: NSObject, NSApplicationDelegate {
  private var item: NSStatusItem!
  private var wheel: WirlPanel?
  private var feedback: FeedbackPanel?
  private let monitor = DragMonitor()
  private var active: ActiveProcess?
  private var task: Task<Void, Never>?
  private var preflight: ActiveProcess?
  private var invocation = UUID()
  private var busy = false
  private var quitAfterJob = false
  private var gestureItem: NSMenuItem!
  private var settings: NSWindow?
  private var ready = false
  private var pendingSettings = false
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
    if pendingSettings {
      pendingSettings = false
      DispatchQueue.main.async { self.showSettings() }
    }
  }
  func application(_ application: NSApplication, open urls: [URL]) {
    if urls.contains(where: isWirlSettingsLink) { requestSettings() }
  }
  func applicationShouldHandleReopen(_ sender: NSApplication, hasVisibleWindows flag: Bool) -> Bool {
    requestSettings()
    return true
  }
  private func requestSettings() {
    guard ready else { pendingSettings = true; return }
    showSettings()
  }
  private func buildMenu() {
    let menu = NSMenu()
    for (title, selector, key) in [
      ("Choose images…", #selector(chooseFiles), "o"), ("About Filewirl", #selector(about), ""),
    ] {
      let value = NSMenuItem(title: title, action: selector, keyEquivalent: key)
      value.target = self
      menu.addItem(value)
    }
    if studioURL != nil {
      let value = NSMenuItem(title: "Open Studio", action: #selector(openStudio), keyEquivalent: "")
      value.target = self
      menu.addItem(value)
    }
    menu.addItem(.separator())
    gestureItem = NSMenuItem(
      title: "Experimental drag Wirl", action: #selector(toggleGesture), keyEquivalent: "")
    gestureItem.target = self
    gestureItem.state = WirlDragMode.stored() != .off ? .on : .off
    menu.addItem(gestureItem)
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
    panel.allowedContentTypes =
      [.jpeg, .png, .tiff, .bmp, .gif] + ["webp", "ico", "svg", "avif", "heic", "heif", "jxl", "jp2", "j2k"].compactMap { UTType(filenameExtension: $0) }
    panel.message = "Choose JPEG, PNG, WebP, HEIC, AVIF, JPEG XL, JPEG 2000, TIFF, BMP, ICO, single-frame GIF or static SVG images. SVGs rasterize at natural dimensions; text uses Filewirl Sans. ICO conversions use the largest image. Originals stay untouched."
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
      error.pointee = "Choose supported image files to use Filewirl."
      return
    }
    present(files, dragging: false)
  }
  private func present(_ files: [URL], dragging: Bool) {
    guard !busy, !files.isEmpty else { return }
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
        for file in files { infos.append(try await Engine.inspect(file, active: process)) }
        guard invocation == ticket else { return }
        if dragging && !monitor.mode.acceptsDrag(
          mousePressed: NSEvent.pressedMouseButtons & 1 != 0,
          shiftPressed: NSEvent.modifierFlags.contains(.shift))
        {
          return
        }
        let actions = WirlAction.forSelection(infos, studio: studioURL != nil)
        wheel = WirlPanel(
          files: files, actions: actions, dragging: dragging, requireShift: dragging && monitor.mode == .shift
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
        if !dragging { showError(error.localizedDescription) }
        if CommandLine.arguments.contains("--smoke") {
          finishSmoke(error: error.localizedDescription)
        }
      }
    }
  }
  private func performCombine(_ files: [URL]) {
    busy = true
    let process = ActiveProcess()
    active = process
    feedback = FeedbackPanel()
    feedback?.processing(
      file: files[0].lastPathComponent, stage: "Combining \(files.count) images…",
      cancel: { [weak self] in self?.cancel() })
    task = Task { @MainActor in
      var completed: [ConvertedFile] = []
      var failure: String?
      var stopped = false
      do {
        completed = [
          try await Engine.combine(
            files, options: ["layout": "row", "format": "png"], active: process
          ) { _ in }
        ]
      } catch is CancellationError {
        stopped = true
      } catch { failure = error.localizedDescription }
      busy = false
      active = nil
      task = nil
      if !completed.isEmpty {
        feedback?.completed(completed)
      } else if stopped {
        feedback?.cancelled()
      } else {
        feedback?.close()
      }
      if let failure { showError(failure) }
      smokeResults = completed
      if CommandLine.arguments.contains("--smoke") { finishSmoke(error: failure) }
      if quitAfterJob { NSApp.reply(toApplicationShouldTerminate: true) }
    }
  }
  private func perform(_ files: [URL], action: WirlAction) {
    guard !busy else { return }
    wheel = nil
    var options: [String: any Sendable] = [:]
    var target: String?
    switch action.kind {
    case .convert(let format): target = format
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
    case .studio:
      openInStudio(files)
      return
    case .combine:
      performCombine(files)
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
    feedback = FeedbackPanel()
    feedback?.processing(
      file: files[0].lastPathComponent, stage: "Preparing your new file…",
      cancel: { [weak self] in self?.cancel() })
    task = Task { @MainActor in
      var completed: [ConvertedFile] = []
      var failures: [String] = []
      var stopped = false
      for file in files {
        if Task.isCancelled {
          stopped = true
          break
        }
        do {
          let format: String
          if let selectedTarget {
            format = selectedTarget
          } else {
            format = try await Engine.inspect(file, active: process).format
          }
          let output = try await Engine.convert(
            file, format: format, options: selectedOptions, active: process
          ) { [weak self] event in
            guard let stage = event.stage else { return }
            Task { @MainActor [weak self] in
              guard let self, self.busy, self.active === process else { return }
              self.feedback?.processing(
                file: file.lastPathComponent, stage: self.stageTitle(stage),
                cancel: { [weak self] in self?.cancel() })
            }
          }
          completed.append(output)
        } catch is CancellationError {
          stopped = true
          break
        } catch { failures.append(file.lastPathComponent + ": " + error.localizedDescription) }
      }
      busy = false
      active = nil
      task = nil
      if !completed.isEmpty {
        feedback?.completed(completed)
      } else if stopped {
        feedback?.cancelled()
      } else {
        feedback?.close()
      }
      if !failures.isEmpty { showError(failures.prefix(3).joined(separator: "\n")) }
      smokeResults = completed
      if CommandLine.arguments.contains("--smoke") { finishSmoke(error: failures.first) }
      if quitAfterJob { NSApp.reply(toApplicationShouldTerminate: true) }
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
  private func cancel() {
    active?.cancel()
    task?.cancel()
  }
  private func showError(_ message: String) {
    let alert = NSAlert()
    alert.messageText = "Could not process this file."
    alert.informativeText = message
    alert.addButton(withTitle: "OK")
    NSApp.activate(ignoringOtherApps: true)
    alert.runModal()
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
    for (index, entry) in [("Maximum KB", "100"), ("Maximum quality", "80"), ("Minimum quality", "40")].enumerated() {
      let y = CGFloat(120 - index * 36)
      let label = NSTextField(labelWithString: entry.0); label.frame = NSRect(x: 0, y: y + 4, width: 170, height: 20)
      let field = NSTextField(string: entry.1); field.frame = NSRect(x: 180, y: y, width: 170, height: 26)
      field.setAccessibilityLabel(entry.0); fields.append(field); view.addSubview(label); view.addSubview(field)
    }
    let smaller = NSButton(checkboxWithTitle: "Allow smaller dimensions if needed", target: nil, action: nil)
    smaller.frame = NSRect(x: 0, y: 4, width: 350, height: 24); smaller.state = .off
    view.addSubview(smaller); alert.accessoryView = view
    alert.addButton(withTitle: "Create new copies"); alert.addButton(withTitle: "Cancel")
    NSApp.activate(ignoringOtherApps: true)
    guard alert.runModal() == .alertFirstButtonReturn else { return nil }
    guard let value = compressionOptions(mode: format.indexOfSelectedItem, kilobytes: fields[0].stringValue,
      maximum: fields[1].stringValue, minimum: fields[2].stringValue, downscale: smaller.state == .on)
    else { showError("Use a size from 0.001 to 134217.728 KB (1 KB = 1,000 bytes) and qualities from 1 to 100, with minimum no higher than maximum."); return nil }
    return value
  }
  @objc private func toggleGesture() {
    let enabled = !monitor.enabled
    guard monitor.setMode(enabled ? .shift : .off) else {
      gestureItem.state = .off
      showError(
        "Mouse observation could not start. Use Choose images or the Finder Service instead.")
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
    guard alert.runModal() == .alertFirstButtonReturn else { return nil }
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
    guard alert.runModal() == .alertFirstButtonReturn else { return nil }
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
      "Filewirl stays in the menu bar when Studio closes. Use the Finder Service or enable experimental drag Wirl. Automatic mode watches for a new file drag; Hold Shift requires the modifier too. File managers may not expose their drag data, and gestures need runtime testing on your Mac. All processing stays on this Mac."
    let view = NSView(frame: NSRect(x: 0, y: 0, width: 340, height: 156))
    let login = NSButton(checkboxWithTitle: "Start Filewirl when I log in", target: nil, action: nil)
    login.frame = NSRect(x: 0, y: 126, width: 340, height: 24)
    login.state = SMAppService.mainApp.status == .enabled ? .on : .off
    let gestureLabel = NSTextField(labelWithString: "Drag Wirl (experimental)")
    gestureLabel.frame = NSRect(x: 0, y: 98, width: 340, height: 20)
    let gesture = NSPopUpButton(frame: NSRect(x: 0, y: 66, width: 340, height: 26))
    gesture.addItems(withTitles: WirlDragMode.allCases.map(\.title))
    gesture.selectItem(at: WirlDragMode.allCases.firstIndex(of: monitor.mode) ?? 0)
    gesture.setAccessibilityLabel("Drag Wirl mode")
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
    NSApp.activate(ignoringOtherApps: true)
    if alert.runModal() == .alertFirstButtonReturn {
      let theme = FilewirlTheme.allCases[appearance.selectedSegment]
      UserDefaults.standard.set(theme.rawValue, forKey: "appearance")
      NSApp.appearance = theme.appearance
      let requested = WirlDragMode.allCases[gesture.indexOfSelectedItem]
      if monitor.setMode(requested) {
        UserDefaults.standard.set(requested.rawValue, forKey: "wirlDragMode")
        gestureItem.state = monitor.enabled ? .on : .off
      } else {
        showError("macOS could not start the drag observer. Use the Finder Quick Action or image chooser.")
      }
      do {
        try setLoginEnabled(login.state == .on)
      } catch {
        showError("The login setting could not be changed. Install Filewirl in Applications and try again. " + error.localizedDescription)
      }
    }
  }
  private func setLoginEnabled(_ enabled: Bool) throws {
    if enabled {
      if SMAppService.mainApp.status != .enabled { try SMAppService.mainApp.register() }
      if SMAppService.mainApp.status == .requiresApproval {
        SMAppService.openSystemSettingsLoginItems()
      }
    } else if SMAppService.mainApp.status != .notRegistered {
      try SMAppService.mainApp.unregister()
    }
  }
  @objc private func about() {
    let alert = NSAlert()
    alert.messageText = "Filewirl"
    alert.informativeText =
      "Development build 0.1.0\n\nOffline desktop file tools.\n\nCopyright © 2026 Rohit Kumar Pulamarasetty.\nApache License 2.0. Branding has separate terms.\n\nStatic JPEG, PNG, WebP, TIFF, BMP, ICO and GIF tools. Native acceptance testing and distribution signing are in progress."
    alert.icon = NSImage(
      contentsOf: Bundle.main.url(forResource: "filewirl", withExtension: "png")!)
    alert.addButton(withTitle: "Done")
    alert.addButton(withTitle: "Licenses")
    alert.addButton(withTitle: "GitHub")
    NSApp.activate(ignoringOtherApps: true)
    switch alert.runModal() {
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
    Task {
      do {
        let config = NSWorkspace.OpenConfiguration()
        let smoke = argument("--studio-smoke")
        if let smoke, let receipt = argument("--receipt") {
          config.arguments = ["--smoke", smoke, receipt]
        }
        let app = try await NSWorkspace.shared.openApplication(at: studioURL, configuration: config)
        if smoke != nil {
          while !app.isTerminated {
            try await Task.sleep(for: .milliseconds(100))
          }
          NSApp.terminate(nil)
        }
      } catch { showError(error.localizedDescription) }
    }
  }
  /// Hands files to Studio as an open-documents event, the same path as
  /// Finder's Open With; Studio admits them like a drop and suggests tools.
  private func openInStudio(_ files: [URL]) {
    guard let studioURL else { return }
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
  func applicationShouldTerminate(_ sender: NSApplication) -> NSApplication.TerminateReply {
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
