import AppKit

@MainActor
private final class FeedbackBackground: NSView {
  var onAppearanceChanged: (() -> Void)?
  override func viewDidChangeEffectiveAppearance() {
    super.viewDidChangeEffectiveAppearance()
    onAppearanceChanged?()
  }
}

@MainActor
final class FeedbackPanel: NSPanel {
  override var canBecomeKey: Bool { true }
  private let headline = NSTextField(labelWithString: "")
  private let detail = NSTextField(wrappingLabelWithString: "")
  private let spinner = NSProgressIndicator()
  private let button = NSButton()
  private var action: (() -> Void)?
  init() {
    let screen =
      NSScreen.screens.first(where: { $0.frame.contains(NSEvent.mouseLocation) }) ?? NSScreen.main!
    let frame = NSRect(
      x: screen.visibleFrame.maxX - 380, y: screen.visibleFrame.minY + 24, width: 355, height: 124)
    super.init(
      contentRect: frame, styleMask: [.borderless, .nonactivatingPanel], backing: .buffered,
      defer: false)
    isReleasedWhenClosed = false
    level = .floating
    isOpaque = false
    backgroundColor = .clear
    hasShadow = true
    hidesOnDeactivate = false
    let root = FeedbackBackground(frame: NSRect(origin: .zero, size: frame.size))
    root.wantsLayer = true
    root.layer?.backgroundColor = Palette.paper.cgColor
    root.layer?.cornerRadius = 12
    contentView = root
    root.onAppearanceChanged = { [weak self] in self?.refreshAppearance() }
    headline.frame = NSRect(x: 20, y: 87, width: 310, height: 21)
    headline.font = .systemFont(ofSize: 15, weight: .semibold)
    headline.textColor = Palette.ink
    root.addSubview(headline)
    detail.frame = NSRect(x: 20, y: 40, width: 310, height: 41)
    detail.font = .systemFont(ofSize: 12)
    detail.textColor = Palette.ink
    root.addSubview(detail)
    spinner.frame = NSRect(x: 20, y: 15, width: 16, height: 16)
    spinner.style = .spinning
    spinner.controlSize = .small
    spinner.isIndeterminate = true
    root.addSubview(spinner)
    button.frame = NSRect(x: 230, y: 8, width: 105, height: 30)
    button.bezelStyle = .rounded
    button.target = self
    button.action = #selector(performAction)
    root.addSubview(button)
  }
  private func refreshAppearance() {
    contentView?.layer?.backgroundColor = Palette.paper.cgColor
    headline.textColor = Palette.ink
    detail.textColor = Palette.ink
  }
  func processing(file: String, stage: String, cancel: @escaping () -> Void) {
    headline.stringValue = stage
    detail.stringValue = file
    spinner.isHidden = false
    spinner.startAnimation(nil)
    button.title = "Cancel"
    action = cancel
    orderFrontRegardless()
  }
  func completed(_ results: [ConvertedFile]) {
    headline.stringValue =
      results.count == 1 ? "Your new file is ready." : "\(results.count) files are ready."
    detail.stringValue =
      results.count == 1
      ? URL(fileURLWithPath: results[0].output).lastPathComponent + " · "
        + ByteCountFormatter.string(fromByteCount: Int64(results[0].outputBytes), countStyle: .file)
      : "Each result was saved as a separate, validated file."
    spinner.stopAnimation(nil)
    spinner.isHidden = true
    button.title = "Reveal"
    action = {
      NSWorkspace.shared.activateFileViewerSelecting(
        results.map { URL(fileURLWithPath: $0.output) })
    }
    orderFrontRegardless()
  }
  func cancelled() {
    headline.stringValue = "Stopped."
    detail.stringValue = "Your original files are unchanged."
    spinner.stopAnimation(nil)
    spinner.isHidden = true
    button.title = "Dismiss"
    action = { [weak self] in self?.close() }
    orderFrontRegardless()
  }
  @objc private func performAction() { action?() }
}
