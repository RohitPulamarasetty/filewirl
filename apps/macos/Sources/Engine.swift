import Foundation

struct ImageInfo: Decodable, Sendable {
  let format: String
  let width: Int
  let height: Int
  let bytes: UInt64
  let hasAlpha: Bool
  let hasIccProfile: Bool
  let colourEditable: Bool
  var animated: Bool? = nil
}
struct ConvertedFile: Decodable, Sendable {
  let input: String
  let output: String
  let inputBytes: UInt64
  let outputBytes: UInt64
  let width: Int
  let height: Int
  /// What the engine left out or changed on the way; on the first output only.
  var notices: [String]? = nil
}
struct WorkerEvent: Decodable, Sendable {
  let event: String?
  let stage: String?
  let message: String?
  /// The engine's error code on a failed event.
  let error: String?
  let result: ConvertedFile?
}
enum EngineFailure: LocalizedError {
  case message(String)
  /// The file is protected and needs its password, which Studio asks for.
  case locked(String)
  var errorDescription: String? {
    switch self {
    case .message(let value), .locked(let value): value
    }
  }
}

/// Protects cancellation/startup races; never exposes process arguments to a shell.
final class ActiveProcess: @unchecked Sendable {
  private let lock = NSLock()
  /// More than one while a selection is recognised.
  private var processes: [Process] = []
  private var cancelled = false
  func install(_ value: Process) throws {
    lock.lock()
    defer { lock.unlock() }
    if cancelled { throw CancellationError() }
    processes.append(value)
  }
  func started(_ value: Process) {
    if wasCancelled, value.isRunning { value.interrupt() }
  }
  func finished(_ value: Process) {
    lock.lock()
    defer { lock.unlock() }
    processes.removeAll { $0 === value }
  }
  func cancel() {
    lock.lock()
    cancelled = true
    let running = processes
    lock.unlock()
    for process in running where process.isRunning { process.interrupt() }
  }
  var wasCancelled: Bool {
    lock.lock()
    defer { lock.unlock() }
    return cancelled
  }
}
private final class BoundedDiagnostics: @unchecked Sendable {
  private let lock = NSLock()
  private var bytes = Data()
  func append(_ data: Data) {
    lock.lock()
    defer { lock.unlock() }
    bytes.append(data)
    if bytes.count > 8192 { bytes = bytes.suffix(8192) }
  }
  var text: String {
    lock.lock()
    defer { lock.unlock() }
    return String(decoding: bytes, as: UTF8.self)
  }
}

struct Engine {
  static var executable: URL {
    Bundle.main.bundleURL.appendingPathComponent("Contents/MacOS/filewirl-engine")
  }
  /// The worker finds its media engine beside itself.
  static var hasMediaEngine: Bool {
    FileManager.default.isExecutableFile(
      atPath: executable.deletingLastPathComponent().appendingPathComponent("filewirl-media").path)
  }
  /// The open-formats build has no MPEG codecs, so it can neither read H.264
  /// nor write MP4. Asked once; an engine that can't answer counts as open.
  static let mediaEngineIsOpen: Bool = {
    let process = Process()
    let output = Pipe()
    process.executableURL = executable.deletingLastPathComponent().appendingPathComponent("filewirl-media")
    process.arguments = ["-hide_banner", "-encoders"]
    process.standardOutput = output
    process.standardError = FileHandle.nullDevice
    guard (try? process.run()) != nil else { return true }
    let data = output.fileHandleForReading.readDataToEndOfFile()
    process.waitUntilExit()
    return !String(decoding: data, as: UTF8.self).contains(" mpeg4 ")
  }()
  static func decoder() -> JSONDecoder {
    let d = JSONDecoder()
    d.keyDecodingStrategy = .convertFromSnakeCase
    return d
  }

  /// Runs `work` for every item, a few at a time, and keeps their order.
  static func each<Item: Sendable, Value: Sendable>(
    _ items: [Item], atOnce: Int = 4, work: @escaping @Sendable (Item) async throws -> Value
  ) async throws -> [Value] {
    try await withThrowingTaskGroup(of: (Int, Value).self) { group in
      var found = [Value?](repeating: nil, count: items.count)
      var next = 0
      func add() {
        guard next < items.count else { return }
        let index = next
        let item = items[index]
        next += 1
        group.addTask { (index, try await work(item)) }
      }
      for _ in 0..<atOnce { add() }
      while let (index, value) = try await group.next() {
        found[index] = value
        add()
      }
      return found.compactMap { $0 }
    }
  }
  static func inspect(_ file: URL, active: ActiveProcess = ActiveProcess()) async throws
    -> ImageInfo
  {
    let data = try await run(arguments: ["inspect", file.path], input: nil, active: active)
    return try decoder().decode(ImageInfo.self, from: data)
  }
  static func convert(
    _ file: URL, format: String, options: [String: any Sendable], active: ActiveProcess,
    onEvent: @escaping @Sendable (WorkerEvent) -> Void
  ) async throws -> ConvertedFile {
    let payload: [String: Any] = [
      "protocol": 1, "input": file.path, "to": format, "options": options,
    ]
    let input = try JSONSerialization.data(withJSONObject: payload)
    let data = try await run(arguments: ["worker"], input: input, active: active, onEvent: onEvent)
    for line in data.split(separator: 10).reversed() {
      if let value = try? decoder().decode(WorkerEvent.self, from: Data(line)),
        value.event == "completed", let result = value.result
      {
        return result
      }
    }
    throw EngineFailure.message("The operation returned no validated result.")
  }
  /// Joins images into one new image beside the first; originals are untouched.
  static func combine(
    _ files: [URL], options: [String: any Sendable], active: ActiveProcess,
    onEvent: @escaping @Sendable (WorkerEvent) -> Void
  ) async throws -> ConvertedFile {
    struct Completed: Decodable { let output: String; let width: Int; let height: Int; let bytes: UInt64 }
    struct Event: Decodable { let event: String?; let result: Completed? }
    let payload: [String: Any] = [
      "protocol": 1, "operation": "combine_images", "inputs": files.map(\.path),
      "options": options, "output_dir": NSNull(),
    ]
    let input = try JSONSerialization.data(withJSONObject: payload)
    let data = try await run(arguments: ["worker"], input: input, active: active, onEvent: onEvent)
    for line in data.split(separator: 10).reversed() {
      if let value = try? decoder().decode(Event.self, from: Data(line)), value.event == "completed",
        let result = value.result
      {
        let inputBytes = files.reduce(UInt64(0)) {
          $0 + UInt64((try? $1.resourceValues(forKeys: [.fileSizeKey]).fileSize) ?? 0)
        }
        return ConvertedFile(
          input: files[0].path, output: result.output, inputBytes: inputBytes,
          outputBytes: result.bytes, width: result.width, height: result.height)
      }
    }
    throw EngineFailure.message("The combined image could not be verified.")
  }
  /// Page count and size of one PDF, read by the worker; nothing is written.
  static func inspectPDF(_ file: URL, active: ActiveProcess) async throws -> PdfInfo {
    struct Document: Decodable { let pages: Int; let bytes: UInt64 }
    struct Inspection: Decodable { let documents: [Document] }
    struct Event: Decodable { let event: String?; let result: Inspection? }
    let payload: [String: Any] = ["protocol": 1, "operation": "pdf_inspect", "inputs": [file.path]]
    let data = try await run(
      arguments: ["worker"], input: try JSONSerialization.data(withJSONObject: payload),
      active: active)
    for line in data.split(separator: 10).reversed() {
      if let value = try? decoder().decode(Event.self, from: Data(line)), value.event == "completed",
        let document = value.result?.documents.first
      {
        return PdfInfo(pages: document.pages, bytes: document.bytes)
      }
    }
    throw EngineFailure.message("This PDF could not be read.")
  }
  /// Recognises any file through the worker, without reading its contents.
  static func inspectFile(_ file: URL, active: ActiveProcess) async throws -> FileInfo {
    struct Event: Decodable { let event: String?; let result: FileInfo? }
    let request = try JSONSerialization.data(withJSONObject: [
      "protocol": 1, "operation": "file_inspect", "path": file.path, "brief": true,
    ])
    let data = try await run(arguments: ["worker"], input: request, active: active)
    for line in data.split(separator: 10).reversed() {
      if let value = try? decoder().decode(Event.self, from: Data(line)), value.event == "completed",
        let result = value.result
      {
        return result
      }
    }
    throw EngineFailure.message("This file could not be recognised.")
  }
  /// Runs an engine file tool on the inputs and reports every verified output.
  static func fileTool(
    _ tool: String, inputs: [URL], to: String?, active: ActiveProcess,
    onEvent: @escaping @Sendable (WorkerEvent) -> Void
  ) async throws -> FeedbackOutcome {
    struct Output: Decodable { let path: String; let bytes: UInt64 }
    struct Failure: Decodable { let name: String; let message: String }
    struct Completed: Decodable {
      let outputs: [Output]
      let sourceBytes: UInt64?
      let notices: [String]?
      /// Files of a batch that could not be processed; the others were.
      let failures: [Failure]?
      let stopped: Bool?
    }
    struct Event: Decodable { let event: String?; let result: Completed? }
    var options: [String: Any] = [:]
    if let to { options["to"] = to }
    let request = try JSONSerialization.data(withJSONObject: [
      "protocol": 1, "operation": "file_tool", "tool": tool, "inputs": inputs.map(\.path),
      "options": options,
    ])
    let data = try await run(arguments: ["worker"], input: request, active: active, onEvent: onEvent)
    for line in data.split(separator: 10).reversed() {
      if let value = try? decoder().decode(Event.self, from: Data(line)), value.event == "completed",
        let result = value.result, !result.outputs.isEmpty
      {
        let measured = inputs.reduce(UInt64(0)) {
          $0 + UInt64((try? $1.resourceValues(forKeys: [.fileSizeKey]).fileSize) ?? 0)
        }
        let source = result.sourceBytes.flatMap { $0 > 0 ? $0 : nil } ?? measured
        // One result per output; the source size is counted once.
        let made = result.outputs.enumerated().map { index, output in
          ConvertedFile(
            input: inputs[min(index, inputs.count - 1)].path, output: output.path,
            inputBytes: index == 0 ? source : 0, outputBytes: output.bytes, width: 0, height: 0,
            notices: index == 0 ? result.notices : nil)
        }
        return FeedbackOutcome(
          results: made, failures: (result.failures ?? []).map { "\($0.name): \($0.message)" },
          cancelled: result.stopped ?? false)
      }
    }
    throw EngineFailure.message("The result could not be verified.")
  }
  /// Runs a typed PDF or image-to-PDF worker request and reports its verified output.
  static func document(
    _ request: Data, inputs: [URL], active: ActiveProcess,
    onEvent: @escaping @Sendable (WorkerEvent) -> Void
  ) async throws -> ConvertedFile {
    struct Completed: Decodable {
      let output: String
      let bytes: UInt64
      let sourceBytes: UInt64?
      /// Pictures call them notices, PDF tools notes.
      let notices: [String]?
      let notes: [String]?
    }
    struct Event: Decodable { let event: String?; let result: Completed? }
    let data = try await run(arguments: ["worker"], input: request, active: active, onEvent: onEvent)
    for line in data.split(separator: 10).reversed() {
      if let value = try? decoder().decode(Event.self, from: Data(line)), value.event == "completed",
        let result = value.result
      {
        let measured = inputs.reduce(UInt64(0)) {
          $0 + UInt64((try? $1.resourceValues(forKeys: [.fileSizeKey]).fileSize) ?? 0)
        }
        return ConvertedFile(
          input: inputs.first?.path ?? "", output: result.output,
          inputBytes: result.sourceBytes.flatMap { $0 > 0 ? $0 : nil } ?? measured,
          outputBytes: result.bytes, width: 0, height: 0, notices: result.notices ?? result.notes)
      }
    }
    throw EngineFailure.message("The document could not be verified.")
  }
  private static func run(
    arguments: [String], input: Data?, active: ActiveProcess,
    onEvent: @escaping @Sendable (WorkerEvent) -> Void = { _ in }
  ) async throws -> Data {
    try await withCheckedThrowingContinuation { continuation in
      DispatchQueue.global(qos: .userInitiated).async {
        do {
          let process = Process()
          process.executableURL = executable
          process.arguments = arguments
          process.currentDirectoryURL = Bundle.main.bundleURL
          process.environment = [
            "PATH": "/usr/bin:/bin", "TMPDIR": NSTemporaryDirectory(), "LANG": "en_US.UTF-8",
          ]
          let output = Pipe()
          let errors = Pipe()
          let standardInput = Pipe()
          process.standardOutput = output
          process.standardError = errors
          process.standardInput = standardInput
          let diagnostics = BoundedDiagnostics()
          let errorDone = DispatchGroup()
          errorDone.enter()
          errors.fileHandleForReading.readabilityHandler = { handle in
            let chunk = handle.availableData
            if chunk.isEmpty {
              handle.readabilityHandler = nil
              errorDone.leave()
            } else {
              diagnostics.append(chunk)
            }
          }
          defer {
            // Reap our child even when a pipe or protocol read fails.
            if process.isRunning {
              process.terminate()
              process.waitUntilExit()
            }
            active.finished(process)
            errors.fileHandleForReading.readabilityHandler = nil
            try? standardInput.fileHandleForWriting.close()
            try? output.fileHandleForReading.close()
            try? errors.fileHandleForReading.close()
          }
          try active.install(process)
          try process.run()
          active.started(process)
          if let input { try standardInput.fileHandleForWriting.write(contentsOf: input) }
          try standardInput.fileHandleForWriting.close()
          var bytes = Data()
          var pending = Data()
          while let chunk = try output.fileHandleForReading.read(upToCount: 4096), !chunk.isEmpty {
            pending.append(chunk)
            while let newline = pending.firstIndex(of: 10) {
              let line = pending.prefix(through: newline)
              let value = try? decoder().decode(WorkerEvent.self, from: line.dropLast())
              if let value { onEvent(value) }
              // Progress is handled as it arrives and never counts against the
              // limit, so a very long job is not cut off for reporting it.
              if value?.event != "stage" { bytes.append(line) }
              pending.removeSubrange(...newline)
            }
            // Room for a batch that names thousands of outputs: a job must not
            // be reported as failed after it has saved its files.
            if bytes.count + pending.count > 8_388_608 {
              process.interrupt()
              throw EngineFailure.message("The processing response exceeded its limit.")
            }
          }
          bytes.append(pending)
          process.waitUntilExit()
          _ = errorDone.wait(timeout: .now() + 3)
          errors.fileHandleForReading.readabilityHandler = nil
          if active.wasCancelled && process.terminationStatus != 0 { throw CancellationError() }
          guard process.terminationStatus == 0 else {
            let lines = bytes.split(separator: 10)
            let failure = lines.reversed().compactMap {
              try? decoder().decode(WorkerEvent.self, from: Data($0))
            }.first(where: { $0.message != nil })
            if failure?.error == "password_required", let message = failure?.message {
              throw EngineFailure.locked(message)
            }
            let message = failure?.message
            let fallback =
              (try? JSONSerialization.jsonObject(with: bytes) as? [String: Any])?["message"]
              as? String
            // The system ends a program this way to free memory; it can't say so itself.
            if message == nil, fallback == nil, process.terminationReason == .uncaughtSignal,
              process.terminationStatus == SIGKILL
            {
              throw EngineFailure.message(
                "This computer ran out of memory. Close other programs or use a smaller file, then try again. Your files are unchanged."
              )
            }
            throw EngineFailure.message(
              message ?? fallback
                ?? (diagnostics.text.isEmpty
                  ? "The file could not be processed." : diagnostics.text))
          }
          continuation.resume(returning: bytes)
        } catch { continuation.resume(throwing: error) }
      }
    }
  }
}

// Validated native settings; each source's output dimensions are checked by the worker.
func resizeOptions(
  mode: Int, width: String, height: String, percent: String,
  allowUpscale: Bool
) -> [String: any Sendable]? {
  var options: [String: any Sendable] = ["keep_aspect": mode != 1, "allow_upscale": allowUpscale]
  if mode == 2 {
    guard let scale = Int(percent), (1...65535).contains(scale), scale <= 100 || allowUpscale else {
      return nil
    }
    options["resize_percent"] = scale
  } else {
    guard mode == 0 || mode == 1, let w = Int(width), (1...16384).contains(w) else { return nil }
    options["width"] = w
    if !height.isEmpty || mode == 1 {
      guard let h = Int(height), (1...16384).contains(h) else { return nil }
      options["height"] = h
    }
  }
  return options
}

struct ImageCompressionSettings: Sendable {
  let format: String
  let options: [String: any Sendable]
}

/// What the Compress dialog offers first. A phone photo does not fit 100 KB
/// without losing pixels, so that limit refused ordinary ones.
let compressionDefaults = (kilobytes: "1000", maximum: "80", minimum: "40", downscale: true)

func compressionOptions(
  mode: Int, kilobytes: String, maximum: String, minimum: String, downscale: Bool
) -> ImageCompressionSettings? {
  guard (0...1).contains(mode), let kb = Double(kilobytes), kb.isFinite,
    kb > 0, kb <= 134217.728,
    let ceiling = Int(maximum), let floor = Int(minimum),
    (1...100).contains(ceiling), (1...ceiling).contains(floor)
  else { return nil }
  let bytes = kb * 1000
  guard bytes >= 1, abs(bytes - bytes.rounded()) < 0.000001 else { return nil }
  var options: [String: any Sendable] = [
    "target_bytes": Int(bytes.rounded()), "quality": ceiling,
    "min_quality": floor, "allow_downscale": downscale,
  ]
  if mode == 1 { options["webp_compression"] = "lossy" }
  return .init(format: mode == 0 ? "jpeg" : "webp", options: options)
}

/// A link may open preferences, but cannot change settings or submit files.
func isWirlSettingsLink(_ url: URL) -> Bool {
  url.scheme?.lowercased() == "filewirl" && url.host?.lowercased() == "settings"
    && (url.path.isEmpty || url.path == "/") && url.query == nil && url.fragment == nil
    && url.user == nil && url.password == nil && url.port == nil
}
