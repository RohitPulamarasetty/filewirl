import AppKit

enum WirlDragMode: String, CaseIterable {
  case off, shift, automatic
  static func stored(in defaults: UserDefaults = .standard) -> Self {
    if let value = defaults.string(forKey: "wirlDragMode") { return Self(rawValue: value) ?? .off }
    return defaults.bool(forKey: "shiftGesture") ? .shift : .off
  }
  func acceptsDrag(mousePressed: Bool, shiftPressed: Bool) -> Bool {
    mousePressed && (self == .automatic || (self == .shift && shiftPressed))
  }
  var title: String {
    switch self {
    case .off: "Off"
    case .shift: "Hold Shift"
    case .automatic: "Automatic"
    }
  }
}

/// Optional mouse-only observation. It does not intercept input or read the clipboard.
@MainActor
final class DragMonitor {
  private(set) var enabled = false
  private(set) var mode: WirlDragMode = .off
  var onGesture: (([URL]) -> Void)?
  var onEnd: ((Bool) -> Void)?
  typealias Install = (@escaping @Sendable (UInt) -> Void) -> Any?
  private let install: Install
  private let remove: (Any) -> Void
  private let changeCount: () -> Int
  private let readFiles: () -> [URL]
  private let mousePressed: () -> Bool
  private let shiftPressed: () -> Bool
  private var observer: Any?
  private var timer: Timer?
  private var baseline = 0
  private var activated = false
  init(
    install: Install? = nil, remove: ((Any) -> Void)? = nil,
    changeCount: (() -> Int)? = nil,
    readFiles: (() -> [URL])? = nil, mousePressed: (() -> Bool)? = nil,
    shiftPressed: (() -> Bool)? = nil
  ) {
    self.install =
      install ?? { callback in
        NSEvent.addGlobalMonitorForEvents(
          matching: [.leftMouseDown, .leftMouseDragged, .leftMouseUp],
          handler: { callback($0.type.rawValue) })
      }
    self.remove = remove ?? { NSEvent.removeMonitor($0) }
    self.changeCount = changeCount ?? { NSPasteboard(name: .drag).changeCount }
    self.readFiles = readFiles ?? {
      NSPasteboard(name: .drag).readObjects(
        forClasses: [NSURL.self], options: [.urlReadingFileURLsOnly: true]) as? [URL] ?? []
    }
    self.mousePressed = mousePressed ?? { NSEvent.pressedMouseButtons & 1 != 0 }
    self.shiftPressed = shiftPressed ?? { NSEvent.modifierFlags.contains(.shift) }
  }
  @discardableResult
  func setMode(_ value: WirlDragMode) -> Bool {
    if mode != value { pause() }
    mode = value
    let started = setEnabled(value != .off)
    if !started { mode = .off }
    return started
  }
  @discardableResult
  func setEnabled(_ requested: Bool) -> Bool {
    guard requested else {
      pause()
      return true
    }
    if observer != nil { return true }
    enabled = true
    if mode == .off { mode = .shift }
    baseline = changeCount()
    observer = install { [weak self] raw in
      Task { @MainActor [weak self] in
        self?.event(NSEvent.EventType(rawValue: raw) ?? .applicationDefined)
      }
    }
    guard observer != nil else {
      enabled = false
      baseline = 0
      return false
    }
    return true
  }
  func event(_ type: NSEvent.EventType) {
    guard enabled else { return }
    if type == .leftMouseDown {
      baseline = changeCount()
      activated = false
    }
    if type == .leftMouseDown || type == .leftMouseDragged, timer == nil {
      let value = Timer(timeInterval: 1.0 / 30.0, repeats: true) { [weak self] _ in
        Task { @MainActor [weak self] in self?.poll() }
      }
      RunLoop.main.add(value, forMode: .common)
      timer = value
    }
    if type == .leftMouseUp { end(mouseUp: true) }
  }
  func poll() {
    guard enabled else {
      end(mouseUp: false)
      return
    }
    guard mousePressed() else {
      end(mouseUp: true)
      return
    }
    guard mode.acceptsDrag(mousePressed: true, shiftPressed: shiftPressed()) else {
      if activated { end(mouseUp: false) }
      return
    }
    guard !activated, changeCount() != baseline else { return }
    let files = readFiles()
    guard !files.isEmpty, files.count <= 100, files.allSatisfy(\.isFileURL) else { return }
    activated = true
    onGesture?(files)
  }
  private func end(mouseUp: Bool) {
    timer?.invalidate()
    timer = nil
    if activated {
      activated = false
      onEnd?(mouseUp)
    }
    baseline = enabled ? changeCount() : 0
  }
  func pause() {
    enabled = false
    mode = .off
    if let observer {
      self.observer = nil
      remove(observer)
    }
    end(mouseUp: false)
  }
}
