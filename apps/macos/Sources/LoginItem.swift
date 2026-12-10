import Foundation
import ServiceManagement

/// Start-at-login through `SMAppService`, which exists from macOS 13. Older
/// systems report `.unsupported`; everything else in Wirl works without it.
enum LoginItem {
  enum State { case enabled, requiresApproval, off, unsupported }

  static var state: State {
    guard #available(macOS 13.0, *) else { return .unsupported }
    switch SMAppService.mainApp.status {
    case .enabled: return .enabled
    case .requiresApproval: return .requiresApproval
    default: return .off
    }
  }

  static func register() throws {
    guard #available(macOS 13.0, *) else { throw unsupportedError }
    try SMAppService.mainApp.register()
  }

  static func unregister() throws {
    guard #available(macOS 13.0, *) else { return }
    if SMAppService.mainApp.status != .notRegistered { try SMAppService.mainApp.unregister() }
  }

  static func openSettings() {
    if #available(macOS 13.0, *) { SMAppService.openSystemSettingsLoginItems() }
  }

  /// What to do when macOS refuses the registration.
  static func failureNote(_ error: Error, appPath: String) -> String {
    if !appPath.hasPrefix("/Applications/") {
      return "Move Filewirl to Applications, open it from there and try again."
    }
    return "macOS did not accept this (\(error.localizedDescription)). In Login Items, remove any older Filewirl entry, then add Filewirl with the + button."
  }

  static let unsupportedError = NSError(
    domain: "Filewirl", code: 1,
    userInfo: [NSLocalizedDescriptionKey: "Starting at login needs macOS 13 or newer."])
}
