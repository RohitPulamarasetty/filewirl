import AppKit

/// Optional mouse-only observation. It does not intercept input or read the clipboard.
@MainActor
final class DragMonitor {
  private(set) var enabled = false
  var onGesture: (([URL]) -> Void)?
  var onEnd: ((Bool) -> Void)?
  typealias Install = (@escaping @Sendable (UInt) -> Void) -> Any?
  private let install: Install
  private let remove: (Any) -> Void
  private let changeCount: () -> Int
  private var observer: Any?
  private var timer: Timer?
  private var baseline = 0
  private var activated = false
  init(
    install: Install? = nil, remove: ((Any) -> Void)? = nil,
    changeCount: (() -> Int)? = nil
  ) {
    self.install =
      install ?? { callback in
        NSEvent.addGlobalMonitorForEvents(
          matching: [.leftMouseDown, .leftMouseDragged, .leftMouseUp],
          handler: { callback($0.type.rawValue) })
      }
    self.remove = remove ?? { NSEvent.removeMonitor($0) }
    self.changeCount = changeCount ?? { NSPasteboard(name: .drag).changeCount }
  }
  @discardableResult
  func setEnabled(_ requested: Bool) -> Bool {
    guard requested else {
      pause()
      return true
    }
    if observer != nil { return true }
    enabled = true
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
  private func event(_ type: NSEvent.EventType) {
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
  private func poll() {
    guard enabled else {
      end(mouseUp: false)
      return
    }
    guard NSEvent.pressedMouseButtons & 1 != 0 else {
      end(mouseUp: true)
      return
    }
    guard NSEvent.modifierFlags.contains(.shift) else {
      if activated { end(mouseUp: false) }
      return
    }
    let board = NSPasteboard(name: .drag)
    guard !activated, board.changeCount != baseline else { return }
    let files =
      (board.readObjects(forClasses: [NSURL.self], options: [.urlReadingFileURLsOnly: true])
      as? [URL] ?? []).filter(\.isFileURL)
    guard !files.isEmpty else { return }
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
    if let observer {
      self.observer = nil
      remove(observer)
    }
    end(mouseUp: false)
  }
}
