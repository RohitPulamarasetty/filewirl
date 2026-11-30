import AppKit

@MainActor
enum Palette {
  static var dark: Bool { UserDefaults.standard.bool(forKey: "darkAppearance") }
  static var paper: NSColor {
    dark
      ? NSColor(srgbRed: 0.14, green: 0.18, blue: 0.15, alpha: 1)
      : NSColor(srgbRed: 0.96, green: 0.95, blue: 0.93, alpha: 1)
  }
  static var ink: NSColor {
    dark
      ? NSColor(srgbRed: 0.93, green: 0.94, blue: 0.90, alpha: 1)
      : NSColor(srgbRed: 0.15, green: 0.18, blue: 0.15, alpha: 1)
  }
  static var surface: NSColor {
    dark
      ? NSColor(srgbRed: 0.24, green: 0.28, blue: 0.24, alpha: 1)
      : NSColor(srgbRed: 0.88, green: 0.86, blue: 0.92, alpha: 1)
  }
  static let accent = NSColor(srgbRed: 0.70, green: 0.27, blue: 0.17, alpha: 1)
}
struct WirlGeometry {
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
    case resize, compress, rotate, metadata
  }
  let title: String
  let detail: String
  let kind: Kind
  static func forSelection(_ infos: [ImageInfo]) -> [WirlAction] {
    guard !infos.isEmpty else { return [] }
    var values: [WirlAction] = []
    if !infos.allSatisfy({ $0.format == "webp" }) {
      values.append(.init(title: "WebP", detail: "Lossless image", kind: .convert("webp")))
    }
    if !infos.allSatisfy({ $0.format == "png" }) {
      values.append(.init(title: "PNG", detail: "New PNG image", kind: .convert("png")))
    }
    if !infos.contains(where: { $0.hasAlpha && $0.hasIccProfile }) {
      values.append(
        .init(title: "JPEG", detail: "Quality 85 · white background", kind: .convert("jpeg")))
    }
    if infos.allSatisfy({ !$0.hasIccProfile }) {
      values.append(.init(title: "Resize…", detail: "Keep proportions", kind: .resize))
    }
    if !infos.contains(where: { $0.hasAlpha && $0.hasIccProfile }) {
      values.append(.init(title: "Compress…", detail: "JPEG byte limit", kind: .compress))
    }
    values.append(.init(title: "Rotate 90°", detail: "New rotated copy", kind: .rotate))
    if infos.allSatisfy({ $0.format != "jpeg" }) && values.count < 6 {
      values.append(
        .init(title: "Metadata", detail: "Remove EXIF/XMP; retain RGB ICC", kind: .metadata))
    }
    return Array(values.prefix(6))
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
    appearance = NSAppearance(named: Palette.dark ? .darkAqua : .aqua)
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
    if dragging {
      orderFrontRegardless()
    } else {
      NSApp.activate(ignoringOtherApps: true)
      makeKeyAndOrderFront(nil)
      makeFirstResponder(view)
    }
  }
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
    for (index, action) in actions.enumerated() {
      let button = NSButton(title: action.title, target: self, action: #selector(choose(_:)))
      button.tag = index
      button.isBordered = false
      button.font = .systemFont(ofSize: 14, weight: .medium)
      button.contentTintColor = Palette.ink
      button.wantsLayer = true
      button.layer?.cornerRadius = 9
      button.layer?.backgroundColor = Palette.surface.cgColor
      button.toolTip = action.detail
      button.setAccessibilityLabel(action.title + ". " + action.detail)
      let angle = CGFloat(index) * 2 * .pi / CGFloat(actions.count)
      let radius = bounds.width * 0.335
      button.frame = NSRect(
        x: bounds.midX + sin(angle) * radius - 50, y: bounds.midY + cos(angle) * radius - 25,
        width: 100, height: 50)
      addSubview(button)
      actionButtons.append(button)
    }
    let hub = NSButton(title: "Cancel", target: self, action: #selector(cancelAction))
    hub.frame = NSRect(x: bounds.midX - 47, y: bounds.midY - 47, width: 94, height: 94)
    hub.isBordered = false
    hub.wantsLayer = true
    hub.layer?.cornerRadius = 47
    hub.layer?.backgroundColor = Palette.accent.cgColor
    hub.contentTintColor = .white
    hub.font = .systemFont(ofSize: 14, weight: .medium)
    hub.setAccessibilityLabel("Cancel Wirl. No file will be changed.")
    addSubview(hub)
    let name = NSTextField(
      labelWithString: files.count == 1 ? files[0].lastPathComponent : "\(files.count) images")
    name.alignment = .center
    name.font = .systemFont(ofSize: 12)
    name.textColor = Palette.ink
    name.lineBreakMode = .byTruncatingMiddle
    name.frame = NSRect(x: bounds.midX - 100, y: bounds.midY - 74, width: 200, height: 19)
    addSubview(name)
  }
  required init?(coder: NSCoder) { fatalError("Programmatic view") }
  override func draw(_ dirtyRect: NSRect) {
    Palette.paper.setFill()
    NSBezierPath(ovalIn: bounds.insetBy(dx: 2, dy: 2)).fill()
    Palette.surface.setStroke()
    let ring = NSBezierPath(ovalIn: bounds.insetBy(dx: 25, dy: 25))
    ring.lineWidth = 1
    ring.stroke()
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
    selected = index
    for (i, button) in actionButtons.enumerated() {
      button.layer?.backgroundColor = (i == index ? Palette.accent : Palette.surface).cgColor
      button.contentTintColor = i == index ? .white : Palette.ink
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
    switch event.keyCode {
    case 53: onCancel?()
    case 36, 76: if let selected { onAction?(files, actions[selected]) }
    case 48, 123, 124, 125, 126:
      let step =
        (event.keyCode == 123 || event.keyCode == 126
          || (event.keyCode == 48 && event.modifierFlags.contains(.shift))) ? -1 : 1
      highlight(((selected ?? (step > 0 ? -1 : 0)) + step + actions.count) % actions.count)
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
