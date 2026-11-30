import AppKit

/// Optional mouse-only observation. It does not intercept input or read the clipboard.
@MainActor
final class DragMonitor {
  var enabled = false
  var onGesture: (([URL]) -> Void)?
  var onEnd: ((Bool) -> Void)?
  private var monitors: [Any] = []
  private var timer: Timer?
  private var baseline = NSPasteboard(name: .drag).changeCount
  private var activated = false
  func start() {
    guard monitors.isEmpty else { return }
    if let monitor = NSEvent.addGlobalMonitorForEvents(
      matching: [.leftMouseDown, .leftMouseDragged, .leftMouseUp],
      handler: { [weak self] event in
        let raw = event.type.rawValue
        Task { @MainActor [weak self] in
          self?.event(NSEvent.EventType(rawValue: raw) ?? .applicationDefined)
        }
      })
    {
      monitors.append(monitor)
    }
  }
  private func event(_ type: NSEvent.EventType) {
    if type == .leftMouseDown {
      baseline = NSPasteboard(name: .drag).changeCount
      activated = false
    }
    guard enabled else { return }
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
    baseline = NSPasteboard(name: .drag).changeCount
  }
  func pause() {
    enabled = false
    end(mouseUp: false)
  }
}
