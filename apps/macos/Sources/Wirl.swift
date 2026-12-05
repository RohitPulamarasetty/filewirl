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
struct WirlAction: Sendable {
  enum Kind: Sendable {
    case convert(String)
    case resize, compress, rotate, metadata, combine
    case crop(Int, Int)
    /// Opens the selection in Filewirl Studio, where every tool is available.
    case studio
  }
  let title: String
  let detail: String
  let kind: Kind
  /// Quick actions for an inspected selection. With `studio`, the last slot is
  /// always "More tools…", so anything the wheel can't do is one step away.
  static func forSelection(_ infos: [ImageInfo], studio: Bool = false) -> [WirlAction] {
    let quick = quickActions(infos)
    guard studio, !infos.isEmpty else { return quick }
    let more = WirlAction(
      title: "More tools…", detail: "Open in Filewirl Studio", kind: .studio)
    return Array(quick.prefix(6)) + [more]
  }
  private static func quickActions(_ infos: [ImageInfo]) -> [WirlAction] {
    guard !infos.isEmpty else { return [] }
    var values: [WirlAction] = []
    let svgInput = infos.contains(where: { $0.format == "svg" })
    let iconInput = infos.contains(where: { $0.format == "ico" })
    if !infos.allSatisfy({ $0.format == "webp" }) {
      values.append(.init(title: "WebP", detail: iconInput ? "ICO inputs: largest image" : "Lossless image", kind: .convert("webp")))
    }
    if !infos.allSatisfy({ $0.format == "png" }) {
      values.append(.init(title: "PNG", detail: iconInput ? "ICO inputs: largest image" : "New PNG image", kind: .convert("png")))
    }
    if !infos.contains(where: { $0.hasAlpha && !$0.colourEditable }) {
      values.append(
        .init(title: "JPEG", detail: iconInput ? "ICO inputs: largest image" : "Quality 85 · white background", kind: .convert("jpeg")))
    }
    // Several images can become one: a row, beside the first image.
    if infos.count >= 2 && infos.allSatisfy({ $0.colourEditable }) {
      values.insert(.init(title: "Combine", detail: "One image, side by side", kind: .combine), at: 0)
    }
    // Same-format edits cannot export SVG. Expose only explicit raster destinations.
    if svgInput {
      return values.map {
        if case .combine = $0.kind { return $0 }
        return .init(title: $0.title, detail: "SVG: natural size · bundled font · new raster copy", kind: $0.kind)
      }
    }
    if iconInput || infos.contains(where: { $0.format == "gif" }) {
      values.append(.init(title: "Compress…", detail: iconInput ? "ICO inputs: largest image · JPEG or WebP size limit" : "JPEG or WebP size limit", kind: .compress))
      return values
    }
    if infos.allSatisfy({ $0.colourEditable }) {
      values.append(.init(title: "Resize…", detail: "Keep proportions", kind: .resize))
    }
    if !infos.contains(where: { $0.hasAlpha && !$0.colourEditable }) {
      values.append(.init(title: "Compress…", detail: "JPEG or WebP size limit", kind: .compress))
    }
    values.append(
      .init(
        title: "Crop…", detail: "Choose a pixel rectangle",
        kind: .crop(infos.map(\.width).min() ?? 1, infos.map(\.height).min() ?? 1)))
    values.append(.init(title: "Rotate 90°", detail: "New rotated copy", kind: .rotate))
    if infos.allSatisfy({ $0.format != "jpeg" }) && values.count < 7 {
      values.append(
        .init(title: "Metadata", detail: "Remove EXIF/XMP; retain RGB ICC", kind: .metadata))
    }
    return Array(values.prefix(7))
  }
}

@MainActor
final class WirlPanel: NSPanel {
  var keyboardMode = false
  override var canBecomeKey: Bool { keyboardMode }
  override var canBecomeMain: Bool { false }
  init(
    files: [URL], actions: [WirlAction], dragging: Bool, requireShift: Bool,
    onAction: @escaping ([URL], WirlAction) -> Void
  ) {
    let pointer = NSEvent.mouseLocation
    let screen = NSScreen.screens.first(where: { $0.frame.contains(pointer) }) ?? NSScreen.main!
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
      requireShift: requireShift,
      origin: NSPoint(x: pointer.x - bounds.minX, y: pointer.y - bounds.minY))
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
  func activateActionForTesting(_ title: String) -> Bool {
    guard let view = contentView as? WirlView,
      let button = view.actionButtons.first(where: { $0.title == title })
    else { return false }
    button.performClick(nil)
    return true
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
  private var tracking: NSTrackingArea?
  override var acceptsFirstResponder: Bool { true }
  init(frame: NSRect, files: [URL], actions: [WirlAction], requireShift: Bool, origin: NSPoint) {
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
      let symbol: String
      switch action.kind {
      case .convert(let format): symbol = format == "jpeg" ? "photo" : "doc.badge.arrow.up"
      case .crop: symbol = "crop"
      case .resize: symbol = "arrow.up.left.and.arrow.down.right"
      case .compress: symbol = "arrow.down.right.and.arrow.up.left"
      case .rotate: symbol = "rotate.right"
      case .metadata: symbol = "doc.text.magnifyingglass"
      case .combine: symbol = "square.grid.2x2"
      case .studio: symbol = "square.grid.3x3.square"
      }
      button.image = NSImage(systemSymbolName: symbol, accessibilityDescription: nil)?
        .withSymbolConfiguration(.init(pointSize: 20, weight: .regular))
      button.imagePosition = .imageAbove
      button.wantsLayer = true
      button.layer?.backgroundColor = NSColor.clear.cgColor
      button.toolTip = "\(action.detail) · Shortcut \(index + 1)"
      button.setAccessibilityLabel(action.title + ". " + action.detail)
      button.setAccessibilityHelp("Press \(index + 1) to run this action, or choose with arrow keys and Return.")
      let angle = CGFloat(index) * 2 * .pi / CGFloat(actions.count)
      let radius = bounds.width * 0.335
      button.frame = NSRect(
        x: bounds.midX + sin(angle) * radius - 50, y: bounds.midY + cos(angle) * radius - 37,
        width: 100, height: 74)
      addSubview(button)
      actionButtons.append(button)
    }
    let hub = NSButton(title: "Cancel", target: self, action: #selector(cancelAction))
    hub.frame = NSRect(x: bounds.midX - 55, y: bounds.midY - 43, width: 110, height: 108)
    hub.isBordered = false
    if let path = Bundle.main.url(forResource: "filewirl", withExtension: "png") {
      hub.image = NSImage(contentsOf: path)
      hub.image?.size = NSSize(width: 70, height: 70)
      hub.imagePosition = .imageAbove
    }
    hub.contentTintColor = Palette.muted
    hub.font = .systemFont(ofSize: 11, weight: .medium)
    hub.setAccessibilityLabel("Cancel Wirl. No file will be changed.")
    addSubview(hub)
    let name = NSTextField(
      labelWithString: files.count == 1 ? files[0].lastPathComponent : "\(files.count) images")
    name.alignment = .center
    name.font = .systemFont(ofSize: 10)
    name.textColor = Palette.muted
    name.lineBreakMode = .byTruncatingMiddle
    name.toolTip = name.stringValue
    name.frame = NSRect(x: bounds.midX - 53, y: bounds.midY - 66, width: 106, height: 15)
    addSubview(name)
    let hint = NSTextField(labelWithString: "← → Choose   ↵ Run   Esc Cancel")
    hint.alignment = .center
    hint.font = .systemFont(ofSize: 9, weight: .medium)
    hint.textColor = Palette.muted
    hint.frame = NSRect(x: bounds.midX - 105, y: 10, width: 210, height: 14)
    hint.setAccessibilityElement(false)
    addSubview(hint)
  }
  required init?(coder: NSCoder) { fatalError("Programmatic view") }
  override func viewDidChangeEffectiveAppearance() {
    super.viewDidChangeEffectiveAppearance()
    needsDisplay = true
    for child in subviews {
      if let button = child as? NSButton {
        let index = actionButtons.firstIndex(of: button)
        button.contentTintColor =
          index != nil && index == selected
          ? Palette.selectionInk : Palette.muted
      } else if let label = child as? NSTextField {
        label.textColor = Palette.muted
      }
    }
  }
  override func draw(_ dirtyRect: NSRect) {
    let center = NSPoint(x: bounds.midX, y: bounds.midY)
    let outer = bounds.width * 0.478
    let inner = bounds.width * 0.181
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
  private func highlight(_ index: Int?) {
    guard selected != index else { return }
    selected = index
    needsDisplay = true
    for (i, button) in actionButtons.enumerated() {
      button.contentTintColor = i == index ? Palette.selectionInk : Palette.muted
    }
  }
  @objc private func choose(_ sender: NSButton) { onAction?(files, actions[sender.tag]) }
  @objc private func cancelAction() { onCancel?() }
  override func mouseMoved(with event: NSEvent) {
    let p = convert(event.locationInWindow, from: nil)
    highlight(
      WirlGeometry.sector(
        at: p, center: NSPoint(x: bounds.midX, y: bounds.midY), count: actions.count, inner: 78,
        outer: bounds.width / 2))
  }
  override func mouseExited(with event: NSEvent) { highlight(nil) }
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
      highlight(((selected ?? (step > 0 ? -1 : 0)) + step + actions.count) % actions.count)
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
      at: point, center: NSPoint(x: bounds.midX, y: bounds.midY), count: actions.count, inner: 78,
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
