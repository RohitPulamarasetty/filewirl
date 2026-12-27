import AppKit
import ServiceManagement

/// What macOS reports for one consent. Filewirl never infers "allowed" without
/// asking the operating system.
enum SetupStatus: Equatable, Sendable {
  case allowed, denied, notAsked, needsApproval, off
  var title: String {
    switch self {
    case .allowed: "Allowed"
    case .denied: "Not allowed"
    case .notAsked: "Not set up"
    case .needsApproval: "Waiting for approval"
    case .off: "Off"
    }
  }
  var symbol: (String, NSColor) {
    switch self {
    case .allowed: ("checkmark.circle.fill", .systemGreen)
    case .denied: ("exclamationmark.circle.fill", .systemOrange)
    case .needsApproval: ("clock.fill", .systemOrange)
    case .notAsked, .off: ("circle.dashed", .secondaryLabelColor)
    }
  }
}

/// The protected folders where Wirl saves results beside originals. macOS asks
/// for each one separately the first time Filewirl reads it.
enum ProtectedFolder: String, CaseIterable, Sendable {
  case desktop, documents, downloads
  var title: String { rawValue.prefix(1).uppercased() + rawValue.dropFirst() }
  var url: URL? {
    let directory: FileManager.SearchPathDirectory =
      switch self {
      case .desktop: .desktopDirectory
      case .documents: .documentDirectory
      case .downloads: .downloadsDirectory
      }
    return FileManager.default.urls(for: directory, in: .userDomainMask).first
  }
  private var askedKey: String { "setupAsked." + rawValue }
  /// The macOS privacy service that guards this folder.
  var privacyService: String { "SystemPolicy\(title)Folder" }

  /// Forgets macOS's earlier answer for this app only, so the next read shows
  /// the system prompt again. These builds are not signed with a paid
  /// certificate, so after an update macOS can keep showing Filewirl as allowed
  /// in System Settings while it refuses the new copy.
  static func askAgain(_ folder: ProtectedFolder, bundleID: String) {
    let reset = Process()
    reset.executableURL = URL(fileURLWithPath: "/usr/bin/tccutil")
    reset.arguments = ["reset", folder.privacyService, bundleID]
    reset.standardOutput = FileHandle.nullDevice
    reset.standardError = FileHandle.nullDevice
    guard (try? reset.run()) != nil else { return }
    reset.waitUntilExit()
  }
  func wasAsked(_ defaults: UserDefaults = .standard) -> Bool { defaults.bool(forKey: askedKey) }
  func markAsked(_ asked: Bool = true, _ defaults: UserDefaults = .standard) { defaults.set(asked, forKey: askedKey) }

  /// Reading the folder is what makes macOS show its consent prompt; once the
  /// person has answered, the same read reports the answer without a prompt.
  /// Never called for a folder that was not asked about, so a status refresh
  /// cannot cause a surprise prompt.
  static func probe(_ url: URL) -> SetupStatus {
    do {
      _ = try FileManager.default.contentsOfDirectory(atPath: url.path)
      return .allowed
    } catch let error as NSError {
      let posix = (error.userInfo[NSUnderlyingErrorKey] as? NSError)?.code
      if error.code == NSFileReadNoPermissionError || posix == Int(EPERM) || posix == Int(EACCES) {
        return .denied
      }
      // Missing, or not readable for another reason: macOS was never asked.
      return .notAsked
    }
  }
}

enum SystemSettingsLink {
  static let filesAndFolders = URL(
    string: "x-apple.systempreferences:com.apple.preference.security?Privacy_FilesAndFolders")!
  static let keyboardShortcuts = URL(
    string: "x-apple.systempreferences:com.apple.Keyboard-Settings.extension")!
}

/// First-launch setup and the place to review or repair it later.
@MainActor
final class SetupWindowController: NSWindowController, NSWindowDelegate {
  static let completedKey = "setupCompleted.v1"
  private let monitor: DragMonitor
  private let onModeChanged: (WirlDragMode) -> Void
  private var rows: [String: SetupRow] = [:]
  private let mode = NSPopUpButton(frame: .zero, pullsDown: false)
  private var observer: NSObjectProtocol?
  var onClose: (() -> Void)?

  init(monitor: DragMonitor, onModeChanged: @escaping (WirlDragMode) -> Void) {
    self.monitor = monitor
    self.onModeChanged = onModeChanged
    let window = NSWindow(
      contentRect: NSRect(x: 0, y: 0, width: 560, height: 600),
      styleMask: [.titled, .closable, .fullSizeContentView], backing: .buffered, defer: false)
    window.title = "Set up Filewirl"
    window.titlebarAppearsTransparent = true
    window.isReleasedWhenClosed = false
    window.collectionBehavior = [.moveToActiveSpace]
    super.init(window: window)
    window.delegate = self
    build()
    refresh()
    // Coming back from System Settings refreshes every status.
    observer = NotificationCenter.default.addObserver(
      forName: NSApplication.didBecomeActiveNotification, object: nil, queue: .main
    ) { [weak self] _ in Task { @MainActor [weak self] in self?.refresh() } }
  }
  required init?(coder: NSCoder) { nil }

  func show() {
    NSApp.activate(ignoringOtherApps: true)
    window?.center()
    showWindow(nil)
    window?.makeKeyAndOrderFront(nil)
    refresh()
  }

  func windowWillClose(_ notification: Notification) {
    UserDefaults.standard.set(true, forKey: Self.completedKey)
    if let observer { NotificationCenter.default.removeObserver(observer) }
    observer = nil
    onClose?()
  }

  private func build() {
    guard let content = window?.contentView else { return }
    let logo = NSImageView()
    if let url = Bundle.main.url(forResource: "filewirl", withExtension: "png") {
      logo.image = NSImage(contentsOf: url)
    }
    logo.imageScaling = .scaleProportionallyUpOrDown
    logo.setAccessibilityElement(false)
    let title = NSTextField(labelWithString: "Drag → Choose → Drop → Done")
    title.font = .systemFont(ofSize: 22, weight: .bold)
    let intro = NSTextField(
      wrappingLabelWithString:
        "Wirl opens a small wheel of file actions where you drag files. Everything is processed on this Mac, and originals are never changed.")
    intro.font = .systemFont(ofSize: 13)
    intro.textColor = .secondaryLabelColor

    let modeLabel = NSTextField(labelWithString: "Open Wirl when I drag files")
    modeLabel.font = .systemFont(ofSize: 13, weight: .semibold)
    mode.addItems(withTitles: WirlDragMode.allCases.map(\.title))
    mode.selectItem(at: WirlDragMode.allCases.firstIndex(of: monitor.mode) ?? 0)
    mode.target = self
    mode.action = #selector(modeChanged)
    mode.setAccessibilityLabel("Open Wirl when dragging files")
    let modeHelp = NSTextField(
      wrappingLabelWithString:
        "Hold Shift is the most predictable: start dragging, then hold Shift. Automatic opens Wirl for any new file drag. Off keeps the menu-bar chooser and Finder Quick Action.")
    modeHelp.font = .systemFont(ofSize: 11)
    modeHelp.textColor = .secondaryLabelColor
    let modeRow = NSStackView(views: [modeLabel, mode])
    modeRow.distribution = .fill
    modeRow.spacing = 12

    let folders = SetupRow(
      title: "Folders where you keep files",
      detail:
        "Required to save results beside files on your Desktop, in Documents and in Downloads. macOS asks once for each folder.",
      symbol: "folder")
    folders.primary.title = "Grant Access"
    folders.primary.target = self
    folders.primary.action = #selector(grantFolders)
    folders.secondary.title = "Open System Settings"
    folders.secondary.target = self
    folders.secondary.action = #selector(openFilesSettings)
    rows["folders"] = folders

    let login = SetupRow(
      title: "Start at login (optional)",
      detail: "Keeps Wirl ready in the menu bar after you restart. You can set this up later.",
      symbol: "power")
    login.primary.title = "Turn On"
    login.primary.target = self
    login.primary.action = #selector(enableLogin)
    login.secondary.title = "Set Up Later"
    login.secondary.target = self
    login.secondary.action = #selector(skipLogin)
    rows["login"] = login

    let service = SetupRow(
      title: "Finder Quick Action (optional)",
      detail:
        "Right-click files in Finder and choose Services → Quick actions with Filewirl. Add a keyboard shortcut in Keyboard Settings if you like.",
      symbol: "contextualmenu.and.cursorarrow")
    service.primary.title = "Keyboard Settings"
    service.primary.target = self
    service.primary.action = #selector(openKeyboardSettings)
    service.secondary.isHidden = true
    rows["service"] = service

    let notNeeded = NSTextField(
      wrappingLabelWithString:
        "Filewirl does not need Accessibility, Input Monitoring, Automation, Screen Recording or Full Disk Access. Wirl only notices that a file drag started; it never reads your keystrokes or clipboard. Studio works even if you allow nothing here.")
    notNeeded.font = .systemFont(ofSize: 11)
    notNeeded.textColor = .secondaryLabelColor

    let retry = NSButton(title: "Check Again", target: self, action: #selector(retryChecks))
    retry.bezelStyle = .rounded
    let done = NSButton(title: "Done", target: self, action: #selector(finish))
    done.bezelStyle = .rounded
    done.keyEquivalent = "\r"
    let footer = NSStackView(views: [retry, NSView(), done])
    footer.distribution = .fill

    let stack = NSStackView(views: [
      logo, title, intro, separator(), modeRow, modeHelp, separator(), folders, login, service,
      notNeeded, footer,
    ])
    stack.orientation = .vertical
    stack.alignment = .leading
    stack.spacing = 12
    stack.setCustomSpacing(6, after: title)
    stack.setCustomSpacing(4, after: modeRow)
    stack.edgeInsets = NSEdgeInsets(top: 36, left: 28, bottom: 22, right: 28)
    stack.translatesAutoresizingMaskIntoConstraints = false
    content.addSubview(stack)
    NSLayoutConstraint.activate([
      stack.leadingAnchor.constraint(equalTo: content.leadingAnchor),
      stack.trailingAnchor.constraint(equalTo: content.trailingAnchor),
      stack.topAnchor.constraint(equalTo: content.topAnchor),
      stack.bottomAnchor.constraint(equalTo: content.bottomAnchor),
      content.widthAnchor.constraint(equalToConstant: 560),
      logo.widthAnchor.constraint(equalToConstant: 56),
      logo.heightAnchor.constraint(equalToConstant: 56),
    ])
    for view in [intro, modeHelp, notNeeded, footer, modeRow, folders, login, service] {
      view.widthAnchor.constraint(equalTo: stack.widthAnchor, constant: -56).isActive = true
    }
    for view in stack.arrangedSubviews where view is NSBox {
      view.widthAnchor.constraint(equalTo: stack.widthAnchor, constant: -56).isActive = true
    }
  }
  private func separator() -> NSBox {
    let box = NSBox()
    box.boxType = .separator
    return box
  }

  /// Reads every status from macOS without causing any new prompt.
  func refresh() {
    let asked = ProtectedFolder.allCases.filter { $0.wasAsked() }
    let folderStatus: SetupStatus
    var names: [String] = []
    var unread: [String] = []
    if asked.isEmpty {
      folderStatus = .notAsked
    } else {
      let results = asked.compactMap { folder in folder.url.map { (folder, ProtectedFolder.probe($0)) } }
      names = results.filter { $0.1 == .denied }.map(\.0.title)
      unread = results.filter { $0.1 == .notAsked }.map(\.0.title)
      let complete = asked.count == ProtectedFolder.allCases.count && unread.isEmpty
      folderStatus = names.isEmpty ? (complete ? .allowed : .notAsked) : .denied
    }
    rows["folders"]?.set(
      folderStatus,
      note: names.isEmpty
        ? (unread.isEmpty ? nil : "Could not be read: \(unread.joined(separator: ", ")).")
        : "Not allowed: \(names.joined(separator: ", ")). Choose Ask Again to see the macOS prompt, or turn Filewirl off and on under Files & Folders in System Settings.")
    rows["folders"]?.primary.isHidden = folderStatus == .allowed
    rows["folders"]?.primary.title = folderStatus == .denied ? "Ask Again" : "Grant Access"

    let login: SetupStatus =
      switch LoginItem.state {
      case .enabled: .allowed
      case .requiresApproval: .needsApproval
      default: .off
      }
    rows["login"]?.set(
      login,
      note: login == .needsApproval ? "Approve Filewirl under Login Items in System Settings." : nil)
    rows["login"]?.primary.title = login == .needsApproval ? "Open System Settings" : "Turn On"
    rows["login"]?.primary.isHidden = login == .allowed
    rows["login"]?.secondary.isHidden = login == .allowed
    rows["service"]?.set(.allowed, note: nil, label: "Available")
  }

  @objc private func modeChanged() {
    onModeChanged(WirlDragMode.allCases[mode.indexOfSelectedItem])
    mode.selectItem(at: WirlDragMode.allCases.firstIndex(of: monitor.mode) ?? 0)
  }
  @objc private func grantFolders() {
    let folders = ProtectedFolder.allCases.compactMap { folder in folder.url.map { (folder, $0) } }
    rows["folders"]?.primary.isEnabled = false
    Task.detached {
      // One folder at a time, so each macOS prompt names its folder.
      for (folder, url) in folders {
        let askedBefore = await MainActor.run { () -> Bool in
          let asked = folder.wasAsked()
          folder.markAsked()
          return asked
        }
        // A folder refused earlier gets a fresh prompt instead of a silent no.
        var status = ProtectedFolder.probe(url)
        if status == .denied, askedBefore, let id = Bundle.main.bundleIdentifier {
          ProtectedFolder.askAgain(folder, bundleID: id)
          status = ProtectedFolder.probe(url)
        }
        // Not there, so not asked: a later look must not cause the prompt.
        if status == .notAsked { await MainActor.run { folder.markAsked(false) } }
      }
      await MainActor.run { [weak self] in
        self?.rows["folders"]?.primary.isEnabled = true
        self?.refresh()
      }
    }
  }
  @objc private func openFilesSettings() { NSWorkspace.shared.open(SystemSettingsLink.filesAndFolders) }
  @objc private func openKeyboardSettings() { NSWorkspace.shared.open(SystemSettingsLink.keyboardShortcuts) }
  @objc private func enableLogin() {
    do {
      if LoginItem.state == .requiresApproval {
        LoginItem.openSettings()
      } else {
        try LoginItem.register()
        if LoginItem.state == .requiresApproval { LoginItem.openSettings() }
      }
    } catch {
      // A registration left by an earlier version blocks the new one.
      try? LoginItem.unregister()
      if (try? LoginItem.register()) == nil {
        rows["login"]?.set(.off, note: LoginItem.failureNote(error, appPath: Bundle.main.bundlePath))
        LoginItem.openSettings()
        return
      }
    }
    refresh()
  }
  @objc private func skipLogin() {
    rows["login"]?.set(.off, note: "You can turn this on later in Filewirl Settings.")
  }
  @objc private func retryChecks() { refresh() }
  @objc private func finish() { window?.close() }
}

/// One consent: icon, explanation, live status and its actions.
@MainActor
final class SetupRow: NSStackView {
  let primary = NSButton()
  let secondary = NSButton()
  private let status = NSTextField(labelWithString: "")
  private let statusIcon = NSImageView()
  private let note = NSTextField(wrappingLabelWithString: "")
  init(title: String, detail: String, symbol: String) {
    super.init(frame: .zero)
    orientation = .horizontal
    alignment = .top
    spacing = 12
    let icon = NSImageView(
      image: NSImage(systemSymbolName: symbol, accessibilityDescription: nil) ?? NSImage())
    icon.symbolConfiguration = .init(pointSize: 18, weight: .regular)
    icon.contentTintColor = .controlAccentColor
    icon.setAccessibilityElement(false)
    icon.widthAnchor.constraint(equalToConstant: 26).isActive = true
    let heading = NSTextField(labelWithString: title)
    heading.font = .systemFont(ofSize: 13, weight: .semibold)
    let text = NSTextField(wrappingLabelWithString: detail)
    text.font = .systemFont(ofSize: 12)
    text.textColor = .secondaryLabelColor
    note.font = .systemFont(ofSize: 11)
    note.textColor = .systemOrange
    note.isHidden = true
    status.font = .systemFont(ofSize: 11, weight: .medium)
    statusIcon.symbolConfiguration = .init(pointSize: 11, weight: .semibold)
    let statusLine = NSStackView(views: [statusIcon, status])
    statusLine.spacing = 4
    for button in [primary, secondary] {
      button.bezelStyle = .rounded
      button.controlSize = .small
    }
    let buttons = NSStackView(views: [primary, secondary])
    buttons.spacing = 8
    let column = NSStackView(views: [heading, text, statusLine, note, buttons])
    column.orientation = .vertical
    column.alignment = .leading
    column.spacing = 4
    column.setCustomSpacing(8, after: note)
    text.setContentCompressionResistancePriority(.defaultLow, for: .horizontal)
    note.setContentCompressionResistancePriority(.defaultLow, for: .horizontal)
    addArrangedSubview(icon)
    addArrangedSubview(column)
    setAccessibilityElement(true)
    setAccessibilityRole(.group)
    setAccessibilityLabel(title)
  }
  required init?(coder: NSCoder) { nil }
  func set(_ value: SetupStatus, note text: String?, label: String? = nil) {
    status.stringValue = label ?? value.title
    statusIcon.image = NSImage(systemSymbolName: value.symbol.0, accessibilityDescription: nil)
    statusIcon.contentTintColor = value.symbol.1
    status.textColor = value.symbol.1 == .secondaryLabelColor ? .secondaryLabelColor : value.symbol.1
    note.stringValue = text ?? ""
    note.isHidden = text == nil
    setAccessibilityValue(status.stringValue + (text.map { ". " + $0 } ?? ""))
  }
}
