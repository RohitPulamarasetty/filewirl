import AppKit

var checks = 0
@MainActor
func check(_ condition: @autoclosure () -> Bool, _ message: String) {
  precondition(condition(), message)
  checks += 1
}
let screens = [
  NSRect(x: 0, y: 0, width: 1440, height: 850),
  NSRect(x: -1920, y: 120, width: 1920, height: 1080),
  NSRect(x: 0, y: -600, width: 800, height: 600),
  NSRect(x: 0, y: 0, width: 320, height: 240),
]
for screen in screens {
  for point in [
    NSPoint(x: screen.minX, y: screen.minY), NSPoint(x: screen.maxX, y: screen.maxY),
    NSPoint(x: screen.midX, y: screen.midY),
  ] {
    let frame = WirlGeometry.frame(at: point, inside: screen)
    check(screen.contains(frame), "Wirl must remain inside each display's usable coordinates")
    check(frame.width == frame.height, "Wirl stays circular on small displays")
  }
}
for count in 1...6 {
  for index in 0..<count {
    let angle = CGFloat(index) * 2 * .pi / CGFloat(count)
    let point = NSPoint(x: sin(angle) * 150, y: cos(angle) * 150)
    check(
      WirlGeometry.sector(at: point, center: .zero, count: count, inner: 78, outer: 215) == index,
      "Each action center hits its own sector")
  }
}
for point in [NSPoint.zero, NSPoint(x: 77, y: 0), NSPoint(x: 216, y: 0)] {
  check(
    WirlGeometry.sector(at: point, center: .zero, count: 6, inner: 78, outer: 215) == nil,
    "Cancel hub and outside must not trigger actions")
}
func info(_ format: String, alpha: Bool = false, icc: Bool = false) -> ImageInfo {
  ImageInfo(
    format: format, width: 100, height: 100, bytes: 1000, hasAlpha: alpha, hasIccProfile: icc)
}
func titles(_ infos: [ImageInfo]) -> [String] { WirlAction.forSelection(infos).map(\.title) }
check(titles([]).isEmpty, "No actions without an inspected selection")
check(!titles([info("webp")]).contains("WebP"), "Hide redundant lossless format conversion")
check(
  !titles([info("png", alpha: true, icc: true)]).contains("JPEG"),
  "Profiled alpha must not be flattened without colour management")
check(
  !titles([info("png", icc: true)]).contains("Resize…"),
  "Profiled resizing requires a colour managed engine")
check(
  !titles([info("jpeg")]).contains("Metadata"),
  "Do not advertise lossless metadata removal through JPEG reencoding")
check(
  titles([info("png"), info("webp")]).contains("PNG"), "Mixed selection exposes common conversion")
check(
  !titles([info("png"), info("png", alpha: true, icc: true)]).contains("Compress…"),
  "One unsupported file disables a lossy batch action")
let process = ActiveProcess()
process.cancel()
do {
  try process.install(Process())
  fatalError("Cancellation before startup must prevent a child launch")
} catch is CancellationError { checks += 1 }
print("\(checks) native geometry, availability and cancellation checks passed")
