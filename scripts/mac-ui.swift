// Drives the Mac as a person does: real key, mouse and drag events, Finder's service, and the accessibility tree.
import AppKit
import ApplicationServices
let a = Array(CommandLine.arguments.dropFirst())
func out(_ v: Any) { print(String(data: try! JSONSerialization.data(withJSONObject: v, options: [.fragmentsAllowed]), encoding: .utf8)!) }
func attr(_ e: AXUIElement, _ n: String) -> AnyObject? { var v: AnyObject?; return AXUIElementCopyAttributeValue(e, n as CFString, &v) == .success ? v : nil }
func pids(_ name: String) -> [pid_t] { NSWorkspace.shared.runningApplications.filter { $0.localizedName == name }.map(\.processIdentifier) }
func frame(_ e: AXUIElement) -> CGRect {
  var p = CGPoint.zero, s = CGSize.zero
  if let v = attr(e, "AXPosition") { AXValueGetValue(v as! AXValue, .cgPoint, &p) }
  if let v = attr(e, "AXSize") { AXValueGetValue(v as! AXValue, .cgSize, &s) }
  return CGRect(origin: p, size: s)
}
func walk(_ e: AXUIElement, _ depth: Int = 0, _ visit: (AXUIElement) -> Void) {
  visit(e); guard depth < 14 else { return }
  for c in attr(e, "AXChildren") as? [AXUIElement] ?? [] { walk(c, depth + 1, visit) }
}
func said(_ e: AXUIElement) -> [String] { ["AXTitle", "AXDescription", "AXValue", "AXFilename"].compactMap { attr(e, $0) as? String }.filter { !$0.isEmpty } }
func windows() -> [[String: Any]] {
  (CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as? [[String: Any]] ?? []).compactMap { w in
    guard let o = w["kCGWindowOwnerName"] as? String, o.contains("Filewirl"), let b = w["kCGWindowBounds"] as? [String: Any], (b["Height"] as? Double ?? 0) > 40 else { return nil }
    return ["owner": o, "x": b["X"]!, "y": b["Y"]!, "w": b["Width"]!, "h": b["Height"]!, "layer": w["kCGWindowLayer"]!]
  }
}
/// The wheel's panel: its frame, its actions in order, and whether its group is exposed to assistive programs.
func wheel() -> (CGRect, [String], Bool)? {
  for pid in pids("Filewirl") {
    let app = AXUIElementCreateApplication(pid)
    var tops = attr(app, "AXWindows") as? [AXUIElement] ?? []
    tops += (attr(app, "AXChildren") as? [AXUIElement] ?? []).filter { attr($0, "AXRole") as? String != "AXMenuBar" }
    for w in tops {
      var names: [String] = [], cancel = false, group = false
      walk(w) { e in
        let s = said(e)
        if s.contains("Filewirl contextual actions") { group = true }
        guard attr(e, "AXRole") as? String == "AXButton" else { return }
        if s.contains(where: { $0.hasPrefix("Cancel Wirl") }) { cancel = true } else if let t = s.first(where: { $0.contains(". ") }) ?? s.first { names.append(t) }
      }
      if cancel { return (frame(w), names, group) }
    }
  }
  return nil
}
let source = CGEventSource(stateID: .hidSystemState)
func key(_ code: CGKeyCode, _ down: Bool, _ flags: CGEventFlags = []) { let e = CGEvent(keyboardEventSource: source, virtualKey: code, keyDown: down)!; e.flags = flags; e.post(tap: .cghidEventTap) }
func mouse(_ t: CGEventType, _ p: CGPoint, _ shift: Bool) { let e = CGEvent(mouseEventSource: source, mouseType: t, mouseCursorPosition: p, mouseButton: .left)!; e.flags = shift ? .maskShift : []; e.post(tap: .cghidEventTap); usleep(12000) }
switch a.first {
case "trusted": out(["accessibility": AXIsProcessTrusted(), "post": CGPreflightPostEventAccess()])
case "service":
  let board = NSPasteboard(name: .init("audit-\(getpid())")); board.clearContents(); board.writeObjects(a.dropFirst().map { NSURL(fileURLWithPath: $0) })
  out(NSPerformService("Quick actions with Filewirl", board))
case "windows": out(windows())
case "wheel": if let (f, n, g) = wheel() { out(["x": f.midX, "y": f.midY, "side": f.width, "actions": n, "group": g]) } else { out(NSNull()) }
case "dump":
  var all: [String] = []
  for pid in pids("Filewirl") { let app = AXUIElementCreateApplication(pid); all.append("windows \((attr(app, "AXWindows") as? [AXUIElement])?.count ?? -1)")
    for c in attr(app, "AXChildren") as? [AXUIElement] ?? [] where attr(c, "AXRole") as? String != "AXMenuBar" { walk(c) { all.append("\(attr($0, "AXRole") as? String ?? "?") \(attr($0, "AXSubrole") as? String ?? "") \(said($0))") } } }
  out(["pids": pids("Filewirl").count, "tree": all, "names": NSWorkspace.shared.runningApplications.compactMap(\.localizedName).filter { $0.contains("ilewirl") }])
case "text":
  var all: [String] = []
  for pid in pids(a[1]) { for w in attr(AXUIElementCreateApplication(pid), "AXWindows") as? [AXUIElement] ?? [] { walk(w) { all += said($0) } } }
  out(all)
case "find":
  var best: (Int, CGRect)?
  for pid in pids(a[1]) { for w in attr(AXUIElementCreateApplication(pid), "AXWindows") as? [AXUIElement] ?? [] { walk(w) { e in
    guard said(e).contains(a[2]) else { return }; let f = frame(e); guard f.width > 8 else { return }
    let rank = ["AXImage": 3, "AXTextField": 2, "AXStaticText": 1][attr(e, "AXRole") as? String ?? ""] ?? 0
    if rank > best?.0 ?? 0 { best = (rank, f) }
  } } }
  if let f = best?.1 { out([f.midX, f.midY]) } else { out(NSNull()) }
case "key": let c = CGKeyCode(a[1])!; key(c, true); usleep(60000); key(c, false); usleep(100000); out(true)
case "drag":  // x y shift(before|after|none) drop(index|centre) picture
  let from = CGPoint(x: Double(a[1])!, y: Double(a[2])!), how = a[3], drop = a[4]
  var shift = false; func press(_ d: Bool) { key(56, d, d ? .maskShift : []); shift = d; usleep(40000) }
  mouse(.mouseMoved, from, false); usleep(200000)
  mouse(.leftMouseDown, from, false); usleep(250000)
  if how == "before" { press(true) }
  var at = from
  for i in 1...25 { at = CGPoint(x: from.x + Double(i) * 8, y: from.y + Double(i) * 5); mouse(.leftMouseDragged, at, shift) }
  if how == "after" { usleep(300000); press(true) }
  let began = Date(); var seen: (CGRect, [String], Bool)?
  while Date().timeIntervalSince(began) < (how == "none" ? 3 : 8) {
    if let w = wheel(), !w.1.isEmpty { seen = w; break }
    at.x += at.x.truncatingRemainder(dividingBy: 2) == 0 ? 1 : -1; mouse(.leftMouseDragged, at, shift); usleep(30000)
  }
  let took = Date().timeIntervalSince(began); var result: [String: Any] = ["wheel": seen != nil, "seconds": took]
  if let (f, names, _) = seen {
    result["actions"] = names
    var to = CGPoint(x: f.midX, y: f.midY)
    if let n = Int(drop) { let t = Double(n) * 2 * .pi / Double(names.count); to.x += sin(t) * f.width * 0.335; to.y -= cos(t) * f.width * 0.335 }
    for i in 1...20 { mouse(.leftMouseDragged, CGPoint(x: at.x + (to.x - at.x) * Double(i) / 20, y: at.y + (to.y - at.y) * Double(i) / 20), shift) }
    at = to; for _ in 0..<12 { mouse(.leftMouseDragged, at, shift); usleep(25000) }
  }
  if a.count > 5 { let p = Process(); p.executableURL = URL(fileURLWithPath: "/usr/sbin/screencapture"); p.arguments = ["-x", a[5]]; try? p.run(); p.waitUntilExit() }
  mouse(.leftMouseUp, at, shift); usleep(150000); if shift { press(false) }
  out(result)
default: fatalError("unknown command")
}
