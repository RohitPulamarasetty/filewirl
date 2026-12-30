import AppKit

/// What a finished Wirl job produced. Pure data, so the wording and dismissal
/// policy are unit-tested without a window.
struct FeedbackOutcome: Sendable {
  var results: [ConvertedFile] = []
  var failures: [String] = []
  var cancelled = false

  enum Kind: Equatable { case success, partial, failure, cancelled }
  var kind: Kind {
    if !results.isEmpty { return !failures.isEmpty ? .partial : (cancelled ? .cancelled : .success) }
    return failures.isEmpty ? .cancelled : .failure
  }
  /// What the engine left out or changed, from every result.
  var notices: [String] { results.flatMap { $0.notices ?? [] } }
  /// Errors and notices stay until the person dismisses them; success and
  /// "stopped" leave on their own.
  var autoDismisses: Bool { (kind == .success || kind == .cancelled) && notices.isEmpty }
  /// Everything there is to read, one entry per line.
  var report: String { (failures + notices).joined(separator: "\n") }

  var title: String {
    switch kind {
    case .success:
      results.count == 1 ? "Your new file is ready" : "\(results.count) files are ready"
    case .partial:
      "\(results.count) ready, \(failures.count) could not be processed"
    case .failure:
      failures.count == 1 ? "This file could not be processed" : "\(failures.count) files could not be processed"
    case .cancelled:
      results.isEmpty ? "Stopped" : "Stopped after \(results.count) files"
    }
  }
  var detail: String {
    switch kind {
    case .success, .partial:
      if results.count == 1 { return URL(fileURLWithPath: results[0].output).lastPathComponent }
      let names = results.prefix(2).map { URL(fileURLWithPath: $0.output).lastPathComponent }
      return names.joined(separator: ", ") + (results.count > 2 ? " and \(results.count - 2) more" : "")
    case .failure: return failures.first ?? "Nothing was changed."
    case .cancelled:
      return results.isEmpty
        ? "Your original files are unchanged."
        : "Finished files were kept. Your original files are unchanged."
    }
  }
  /// Format, sizes and the change in size, including when a file grew.
  var sizeLine: String? {
    guard !results.isEmpty else { return nil }
    let input = results.reduce(UInt64(0)) { $0 + $1.inputBytes }
    let output = results.reduce(UInt64(0)) { $0 + $1.outputBytes }
    let formats = Set(results.map { URL(fileURLWithPath: $0.output).pathExtension.uppercased() })
    var parts: [String] = []
    if formats.count == 1, let format = formats.first, !format.isEmpty { parts.append(format) }
    if results.count == 1, results[0].width > 0 {
      parts.append("\(results[0].width) × \(results[0].height)")
    }
    parts.append(Self.bytes(input) + " → " + Self.bytes(output))
    if let change = Self.change(from: input, to: output) { parts.append(change) }
    return parts.joined(separator: " · ")
  }
  var grewNoticeably: Bool {
    let input = results.reduce(UInt64(0)) { $0 + $1.inputBytes }
    let output = results.reduce(UInt64(0)) { $0 + $1.outputBytes }
    return input > 0 && Double(output) > Double(input) * 1.05
  }
  static func bytes(_ value: UInt64) -> String {
    ByteCountFormatter.string(fromByteCount: Int64(clamping: value), countStyle: .file)
  }
  static func change(from input: UInt64, to output: UInt64) -> String? {
    guard input > 0 else { return nil }
    let ratio = Double(output) / Double(input)
    if ratio < 0.995 { return "\(Int(((1 - ratio) * 100).rounded()))% smaller" }
    if ratio <= 1.005 { return "same size" }
    if ratio < 2 { return "\(Int(((ratio - 1) * 100).rounded()))% larger" }
    return String(format: "%.1f× larger", ratio)
  }
  /// A new success joins one that is still on screen instead of stacking a second panel.
  mutating func absorb(_ newer: FeedbackOutcome) {
    results += newer.results
    failures += newer.failures
    cancelled = cancelled || newer.cancelled
  }
}

@MainActor
private final class FeedbackRoot: NSVisualEffectView {
  var onHover: ((Bool) -> Void)?
  var onAppearanceChanged: (() -> Void)?
  private var area: NSTrackingArea?
  override func updateTrackingAreas() {
    if let area { removeTrackingArea(area) }
    let value = NSTrackingArea(
      rect: bounds, options: [.mouseEnteredAndExited, .activeAlways, .inVisibleRect], owner: self)
    addTrackingArea(value)
    area = value
    super.updateTrackingAreas()
  }
  override func mouseEntered(with event: NSEvent) { onHover?(true) }
  override func mouseExited(with event: NSEvent) { onHover?(false) }
  override func viewDidChangeEffectiveAppearance() {
    super.viewDidChangeEffectiveAppearance()
    onAppearanceChanged?()
  }
}

/// The single Wirl status panel: progress, then a result that leaves on its own
/// after five seconds (paused while hovered) unless it reports an error.
@MainActor
final class FeedbackPanel: NSPanel {
  static let dismissDelay: TimeInterval = 5
  override var canBecomeKey: Bool { false }
  private let root = FeedbackRoot()
  private let icon = NSImageView()
  private let spinner = NSProgressIndicator()
  private let headline = NSTextField(labelWithString: "")
  private let detail = NSTextField(labelWithString: "")
  private let meta = NSTextField(labelWithString: "")
  private let progress = NSProgressIndicator()
  private let close = NSButton()
  private let primary = NSButton()
  private let secondary = NSButton()
  private var primaryAction: (() -> Void)?
  private var secondaryAction: (() -> Void)?
  private var outcome: FeedbackOutcome?
  private var timer: Timer?
  private var deadline: Date?
  private var remaining: TimeInterval = FeedbackPanel.dismissDelay
  private var hovering = false
  private var dismissing = false
  /// Where the card comes to rest. While it moves, `frame` is only a step on the way.
  private var resting: NSRect?
  private static let width: CGFloat = 360

  init() {
    super.init(
      contentRect: NSRect(x: 0, y: 0, width: Self.width, height: 100),
      styleMask: [.borderless, .nonactivatingPanel], backing: .buffered, defer: true)
    isReleasedWhenClosed = false
    level = .floating
    isOpaque = false
    backgroundColor = .clear
    hasShadow = true
    hidesOnDeactivate = false
    becomesKeyOnlyIfNeeded = true
    collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary, .transient, .ignoresCycle]
    root.material = .popover
    root.blendingMode = .behindWindow
    root.state = .active
    root.wantsLayer = true
    root.layer?.cornerRadius = 14
    root.layer?.masksToBounds = true
    root.layer?.borderWidth = 0.5
    root.setAccessibilityRole(.group)
    root.setAccessibilityLabel("Filewirl status")
    contentView = root
    root.onHover = { [weak self] inside in self?.hover(inside) }
    root.onAppearanceChanged = { [weak self] in self?.refreshAppearance() }

    icon.symbolConfiguration = .init(pointSize: 22, weight: .semibold)
    icon.setAccessibilityElement(false)
    spinner.style = .spinning
    spinner.controlSize = .small
    spinner.isIndeterminate = true
    headline.font = .systemFont(ofSize: 13, weight: .semibold)
    headline.lineBreakMode = .byTruncatingTail
    detail.font = .systemFont(ofSize: 12)
    detail.lineBreakMode = .byTruncatingMiddle
    detail.maximumNumberOfLines = 2
    detail.cell?.wraps = true
    meta.font = .monospacedDigitSystemFont(ofSize: 11, weight: .regular)
    meta.lineBreakMode = .byTruncatingTail
    progress.style = .bar
    progress.controlSize = .small
    progress.isIndeterminate = false
    progress.minValue = 0

    close.isBordered = false
    close.image = NSImage(systemSymbolName: "xmark", accessibilityDescription: "Dismiss")?
      .withSymbolConfiguration(.init(pointSize: 10, weight: .bold))
    close.target = self
    close.action = #selector(closeClicked)
    close.toolTip = "Dismiss (the new file is kept)"
    close.setAccessibilityLabel("Dismiss notification. The new file is kept.")
    for button in [primary, secondary] {
      button.bezelStyle = .rounded
      button.controlSize = .small
      button.font = .systemFont(ofSize: 12, weight: .medium)
      button.target = self
    }
    primary.action = #selector(primaryClicked)
    primary.keyEquivalent = ""
    secondary.action = #selector(secondaryClicked)

    let text = NSStackView(views: [headline, detail, meta, progress])
    text.orientation = .vertical
    text.alignment = .leading
    text.spacing = 2
    text.setCustomSpacing(6, after: meta)
    let buttons = NSStackView(views: [secondary, primary])
    buttons.orientation = .horizontal
    buttons.spacing = 8
    let column = NSStackView(views: [text, buttons])
    column.orientation = .vertical
    column.alignment = .trailing
    column.spacing = 10
    let leading = NSView()
    for view in [icon, spinner] {
      view.translatesAutoresizingMaskIntoConstraints = false
      leading.addSubview(view)
      NSLayoutConstraint.activate([
        view.centerXAnchor.constraint(equalTo: leading.centerXAnchor),
        view.topAnchor.constraint(equalTo: leading.topAnchor, constant: 2),
      ])
    }
    for view in [leading, column, close] {
      view.translatesAutoresizingMaskIntoConstraints = false
      root.addSubview(view)
    }
    NSLayoutConstraint.activate([
      root.widthAnchor.constraint(equalToConstant: Self.width),
      leading.leadingAnchor.constraint(equalTo: root.leadingAnchor, constant: 14),
      leading.topAnchor.constraint(equalTo: root.topAnchor, constant: 14),
      leading.widthAnchor.constraint(equalToConstant: 28),
      leading.heightAnchor.constraint(equalToConstant: 28),
      column.leadingAnchor.constraint(equalTo: leading.trailingAnchor, constant: 10),
      column.trailingAnchor.constraint(equalTo: root.trailingAnchor, constant: -14),
      column.topAnchor.constraint(equalTo: root.topAnchor, constant: 14),
      column.bottomAnchor.constraint(equalTo: root.bottomAnchor, constant: -12),
      text.leadingAnchor.constraint(equalTo: column.leadingAnchor),
      text.trailingAnchor.constraint(equalTo: column.trailingAnchor, constant: -18),
      progress.widthAnchor.constraint(equalTo: text.widthAnchor),
      close.topAnchor.constraint(equalTo: root.topAnchor, constant: 10),
      close.trailingAnchor.constraint(equalTo: root.trailingAnchor, constant: -10),
      close.widthAnchor.constraint(equalToConstant: 18),
      close.heightAnchor.constraint(equalToConstant: 18),
    ])
    detail.setContentCompressionResistancePriority(.defaultLow, for: .horizontal)
    headline.setContentCompressionResistancePriority(.defaultLow, for: .horizontal)
    meta.setContentCompressionResistancePriority(.defaultLow, for: .horizontal)
    refreshAppearance()
    NotificationCenter.default.addObserver(
      self, selector: #selector(displaysChanged),
      name: NSApplication.didChangeScreenParametersNotification, object: nil)
  }

  // MARK: States

  /// A line kept under the progress until the job finishes.
  private var pendingNote: String?
  func note(_ text: String) {
    pendingNote = text
    meta.stringValue = text
    meta.isHidden = false
    present(announce: text)
  }

  func processing(file: String, stage: String, index: Int = 0, total: Int = 1, cancel: @escaping () -> Void) {
    stopTimer()
    outcome = nil
    icon.isHidden = true
    spinner.isHidden = false
    spinner.startAnimation(nil)
    headline.stringValue = stage
    detail.stringValue = total > 1 ? "\(file) · \(index + 1) of \(total)" : file
    meta.stringValue = pendingNote ?? ""
    meta.isHidden = pendingNote == nil
    progress.isHidden = total <= 1
    progress.maxValue = Double(max(total, 1))
    progress.doubleValue = Double(index)
    configure(primary: ("Cancel", cancel), secondary: nil)
    present(announce: nil)
  }

  /// Shows a finished job. A success that arrives while another success is still
  /// visible is grouped into one summary.
  func finished(_ newer: FeedbackOutcome, onOpenStudio: (() -> Void)? = nil) {
    var value = newer
    if isVisible, !dismissing, let current = outcome, current.kind == .success, newer.kind == .success {
      var merged = current
      merged.absorb(newer)
      value = merged
    }
    outcome = value
    pendingNote = nil
    spinner.stopAnimation(nil)
    spinner.isHidden = true
    icon.isHidden = false
    progress.isHidden = true
    headline.stringValue = value.title
    detail.stringValue = value.detail
    detail.toolTip = value.kind == .failure || value.kind == .partial
      ? value.failures.joined(separator: "\n") : value.results.map(\.output).joined(separator: "\n")
    if let line = value.sizeLine {
      meta.isHidden = false
      meta.stringValue = value.grewNoticeably ? line + " — larger than the original" : line
    } else {
      meta.isHidden = true
    }
    if let notice = value.notices.first, value.failures.isEmpty {
      meta.isHidden = false
      meta.stringValue = notice
    }
    let symbol: (String, NSColor) =
      switch value.kind {
      case .success where !value.notices.isEmpty: ("exclamationmark.triangle.fill", .systemOrange)
      case .success: ("checkmark.circle.fill", .systemGreen)
      case .partial: ("exclamationmark.triangle.fill", .systemOrange)
      case .failure: ("xmark.octagon.fill", .systemRed)
      case .cancelled: ("stop.circle.fill", .secondaryLabelColor)
      }
    icon.image = NSImage(systemSymbolName: symbol.0, accessibilityDescription: nil)
    icon.contentTintColor = symbol.1
    let urls = value.results.map { URL(fileURLWithPath: $0.output) }
    let reveal: (String, () -> Void) = ("Show in Finder", {
      NSWorkspace.shared.activateFileViewerSelecting(urls)
    })
    // An unpacked folder named like an app would start it, so it is only shown.
    let opens = urls.count == 1 && !(urls[0].hasDirectoryPath && !urls[0].pathExtension.isEmpty)
    switch value.kind {
    case .success where !value.notices.isEmpty:
      configure(primary: reveal, secondary: ("Details", { [weak self] in self?.showDetails() }))
    case .success:
      configure(
        primary: opens ? ("Open", { NSWorkspace.shared.open(urls[0]) }) : reveal,
        secondary: opens ? reveal : nil)
    case .partial:
      configure(primary: reveal, secondary: ("Details", { [weak self] in self?.showDetails() }))
    case .failure:
      configure(
        primary: ("Details", { [weak self] in self?.showDetails() }),
        secondary: onOpenStudio.map { ("Open in Studio", $0) })
    case .cancelled:
      configure(primary: urls.isEmpty ? nil : reveal, secondary: nil)
    }
    present(announce: value.title + ". " + (value.notices.first ?? value.sizeLine ?? value.detail))
    if value.autoDismisses { startTimer(Self.dismissDelay) } else { stopTimer() }
  }

  // MARK: Presentation

  private func configure(primary p: (String, () -> Void)?, secondary s: (String, () -> Void)?) {
    primary.isHidden = p == nil
    primary.title = p?.0 ?? ""
    primaryAction = p?.1
    secondary.isHidden = s == nil
    secondary.title = s?.0 ?? ""
    secondaryAction = s?.1
  }

  private func targetFrame() -> NSRect {
    let pointer = NSEvent.mouseLocation
    let screen =
      NSScreen.screens.first(where: { NSMouseInRect(pointer, $0.frame, false) })
      ?? NSScreen.main ?? NSScreen.screens.first
    root.layoutSubtreeIfNeeded()
    let height = max(72, root.fittingSize.height)
    guard let area = screen?.visibleFrame else {
      return NSRect(x: 0, y: 0, width: Self.width, height: height)
    }
    return FeedbackGeometry.frame(size: NSSize(width: Self.width, height: height), in: area)
  }

  private func present(announce: String?) {
    let wasVisible = isVisible && !dismissing
    dismissing = false
    let frame = targetFrame()
    let reduce = NSWorkspace.shared.accessibilityDisplayShouldReduceMotion
    if wasVisible {
      // Keep the panel on the display it appeared on; only its height may change.
      let updated = FeedbackGeometry.resized(resting ?? self.frame, toHeight: frame.height)
      if updated != resting {
        resting = updated
        // Through the animator, so it replaces a move that is still running.
        // A plain setFrame would be undone by that move's next step.
        NSAnimationContext.runAnimationGroup { context in
          context.duration = reduce ? 0 : 0.22
          context.timingFunction = CAMediaTimingFunction(name: .easeOut)
          animator().setFrame(updated, display: true)
        }
      }
    } else {
      resting = frame
      setFrame(reduce ? frame : frame.offsetBy(dx: 24, dy: 0), display: false)
      alphaValue = 0
      orderFrontRegardless()
      NSAnimationContext.runAnimationGroup { context in
        context.duration = reduce ? 0.12 : 0.22
        context.timingFunction = CAMediaTimingFunction(name: .easeOut)
        animator().alphaValue = 1
        animator().setFrame(frame, display: true)
      }
    }
    if let announce {
      NSAccessibility.post(
        element: NSApp as Any, notification: .announcementRequested,
        userInfo: [.announcement: announce, .priority: NSAccessibilityPriorityLevel.high.rawValue])
    }
  }

  /// Hides the panel. Never touches the files it reports.
  func dismiss() {
    stopTimer()
    guard isVisible, !dismissing else { return }
    dismissing = true
    let reduce = NSWorkspace.shared.accessibilityDisplayShouldReduceMotion
    NSAnimationContext.runAnimationGroup({ context in
      context.duration = reduce ? 0.1 : 0.18
      context.timingFunction = CAMediaTimingFunction(name: .easeIn)
      animator().alphaValue = 0
      if !reduce { animator().setFrame(frame.offsetBy(dx: 24, dy: 0), display: true) }
    }, completionHandler: { [weak self] in
      Task { @MainActor [weak self] in
        guard let self, self.dismissing else { return }
        self.orderOut(nil)
        self.dismissing = false
        self.outcome = nil
      }
    })
  }

  /// macOS may move the card when a display is added, removed or resized. One
  /// left outside every display is brought back, since an error stays until closed.
  @objc private func displaysChanged() {
    resting = nil
    guard isVisible, !dismissing,
      !NSScreen.screens.contains(where: { $0.visibleFrame.contains(frame) })
    else { return }
    let back = targetFrame()
    resting = back
    NSAnimationContext.runAnimationGroup { context in
      context.duration = 0
      animator().setFrame(back, display: true)
    }
  }

  private func refreshAppearance() {
    headline.textColor = .labelColor
    detail.textColor = .secondaryLabelColor
    meta.textColor = .secondaryLabelColor
    close.contentTintColor = .secondaryLabelColor
    root.layer?.borderColor = NSColor.separatorColor.cgColor
  }

  // MARK: Timer

  private func startTimer(_ interval: TimeInterval) {
    stopTimer()
    remaining = interval
    guard !hovering else { return }
    deadline = Date().addingTimeInterval(interval)
    timer = Timer.scheduledTimer(withTimeInterval: interval, repeats: false) { [weak self] _ in
      Task { @MainActor [weak self] in self?.dismiss() }
    }
  }
  private func stopTimer() {
    timer?.invalidate()
    timer = nil
    deadline = nil
  }
  private func hover(_ inside: Bool) {
    hovering = inside
    guard outcome?.autoDismisses == true else { return }
    if inside {
      if let deadline { remaining = max(deadline.timeIntervalSinceNow, 0) }
      timer?.invalidate()
      timer = nil
      deadline = nil
    } else {
      // Leave a moment to read after the pointer moves away.
      startTimer(max(remaining, 1.5))
    }
  }

  private func showDetails() {
    guard let outcome else { return }
    stopTimer()
    let alert = NSAlert()
    alert.messageText = outcome.title
    alert.informativeText = "Original files are unchanged."
    alert.accessoryView = Self.reading(outcome.report)
    alert.addButton(withTitle: "OK")
    NSApp.activate(ignoringOtherApps: true)
    alert.runInView()
  }

  /// The whole text, to scroll through, select and copy.
  private static func reading(_ text: String) -> NSView {
    let scroll = NSTextView.scrollableTextView()
    scroll.frame = NSRect(x: 0, y: 0, width: 380, height: 160)
    scroll.borderType = .bezelBorder
    if let view = scroll.documentView as? NSTextView {
      view.string = text
      view.isEditable = false
      view.font = .systemFont(ofSize: NSFont.smallSystemFontSize)
      view.textContainerInset = NSSize(width: 4, height: 6)
      view.setAccessibilityLabel("Details")
    }
    return scroll
  }

  @objc private func closeClicked() { dismiss() }
  @objc private func primaryClicked() { primaryAction?() }
  @objc private func secondaryClicked() { secondaryAction?() }
}

enum FeedbackGeometry {
  /// Top-right of the usable area of the display under the pointer, below the
  /// menu bar, like system banners; clamped for very small displays.
  static func frame(size: NSSize, in area: NSRect, inset: CGFloat = 14) -> NSRect {
    let width = min(size.width, area.width - inset * 2)
    let height = min(size.height, area.height - inset * 2)
    return NSRect(
      x: area.maxX - width - inset, y: area.maxY - height - inset, width: max(width, 0),
      height: max(height, 0))
  }
  /// The same place with another height. The top edge stays where it is.
  static func resized(_ frame: NSRect, toHeight height: CGFloat) -> NSRect {
    NSRect(x: frame.minX, y: frame.maxY - height, width: frame.width, height: height)
  }
}

extension NSAlert {
  /// Runs the alert where Stage Manager doesn't put it away when another app
  /// comes forward. A menu bar app has no Dock icon to bring it back with.
  @discardableResult func runInView() -> NSApplication.ModalResponse {
    window.collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary]
    return runModal()
  }
}
