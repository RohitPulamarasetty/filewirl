// Copyright © 2026 Rohit Kumar Pulamarasetty. SPDX-License-Identifier: Apache-2.0
import Darwin
import Foundation
import PDFKit

struct InvalidPDF: Error {
  let message: String
}

func inspect(_ path: String) throws -> [String: Any] {
  guard path.hasPrefix("/") else {
    throw InvalidPDF(message: "Choose an absolute file location.")
  }
  let fd = path.withCString { Darwin.open($0, O_RDONLY | O_NONBLOCK | O_NOFOLLOW) }
  guard fd >= 0 else { throw InvalidPDF(message: "The PDF could not be opened.") }
  defer { Darwin.close(fd) }
  var before = stat()
  guard fstat(fd, &before) == 0,
    before.st_mode & mode_t(S_IFMT) == mode_t(S_IFREG),
    before.st_size > 0, before.st_size <= 128 * 1024 * 1024
  else { throw InvalidPDF(message: "Choose a regular PDF no larger than 128 MiB.") }
  var bytes = Data()
  var buffer = [UInt8](repeating: 0, count: 64 * 1024)
  while true {
    let count = Darwin.read(fd, &buffer, buffer.count)
    if count < 0 {
      if errno == EINTR { continue }
      throw InvalidPDF(message: "The PDF could not be read.")
    }
    if count == 0 { break }
    guard bytes.count + count <= 128 * 1024 * 1024 else {
      throw InvalidPDF(message: "The PDF exceeded its read limit.")
    }
    bytes.append(contentsOf: buffer.prefix(count))
  }
  var after = stat()
  guard fstat(fd, &after) == 0, before.st_size == after.st_size,
    before.st_mtimespec.tv_sec == after.st_mtimespec.tv_sec,
    before.st_mtimespec.tv_nsec == after.st_mtimespec.tv_nsec,
    Int64(bytes.count) == before.st_size
  else { throw InvalidPDF(message: "The source changed while it was being read.") }
  guard bytes.prefix(1024).range(of: Data("%PDF-".utf8)) != nil,
    let document = PDFDocument(data: bytes)
  else { throw InvalidPDF(message: "The file is not a readable PDF.") }
  guard !document.isEncrypted, !document.isLocked else {
    throw InvalidPDF(message: "Encrypted PDFs are not supported by this operation.")
  }
  guard document.pageCount > 0, document.pageCount <= 1000 else {
    throw InvalidPDF(message: "Choose a PDF with between 1 and 1,000 pages.")
  }
  var pages: [[String: Any]] = []
  for index in 0..<document.pageCount {
    guard let page = document.page(at: index) else {
      throw InvalidPDF(message: "A page could not be validated.")
    }
    func box(_ kind: PDFDisplayBox) throws -> [String: CGFloat] {
      let bounds = page.bounds(for: kind)
      guard bounds.origin.x.isFinite, bounds.origin.y.isFinite,
        abs(bounds.origin.x) <= 1_000_000, abs(bounds.origin.y) <= 1_000_000,
        bounds.width.isFinite, bounds.height.isFinite,
        bounds.width > 0, bounds.height > 0,
        bounds.width <= 14_400, bounds.height <= 14_400
      else { throw InvalidPDF(message: "A page exceeds the supported geometry limits.") }
      return ["x": bounds.origin.x, "y": bounds.origin.y, "width": bounds.width, "height": bounds.height]
    }
    guard page.rotation % 90 == 0 else { throw InvalidPDF(message: "The PDF page rotation is invalid.") }
    var fields: [String: Any] = try box(.mediaBox).mapValues { $0 as Any }
    for (name, kind) in [("crop", PDFDisplayBox.cropBox), ("bleed", .bleedBox), ("trim", .trimBox), ("art", .artBox)] {
      fields[name] = try box(kind)
    }
    fields["rotation"] = ((page.rotation % 360) + 360) % 360
    pages.append(fields)
  }
  let attributes = document.documentAttributes ?? [:]
  var metadata: [String: String] = [:]
  for name in ["Title", "Author", "Subject", "Keywords", "Creator", "Producer"] {
    let raw = attributes[PDFDocumentAttribute(rawValue: name)]
    let value = (raw as? String) ?? (raw as? [String])?.joined(separator: "\u{1F}")
    if let value {
      guard value.utf8.count <= 16_384 else {
        throw InvalidPDF(message: "The PDF metadata exceeds its read limit.")
      }
      metadata[name] = value
    }
  }
  let dates = ISO8601DateFormatter()
  for name in ["CreationDate", "ModDate"] {
    if let date = attributes[PDFDocumentAttribute(rawValue: name)] as? Date {
      metadata[name] = dates.string(from: date)
    }
  }
  return ["schema": 1, "pages": pages, "metadata": metadata]
}

do {
  guard CommandLine.arguments.count == 3, CommandLine.arguments[1] == "inspect" else {
    throw InvalidPDF(message: "Expected inspect and one file location.")
  }
  let result = try inspect(CommandLine.arguments[2])
  let output = try JSONSerialization.data(withJSONObject: result, options: [.sortedKeys])
  FileHandle.standardOutput.write(output)
  FileHandle.standardOutput.write(Data([10]))
} catch {
  let message = (error as? InvalidPDF)?.message ?? "The PDF could not be validated."
  let output = try JSONSerialization.data(
    withJSONObject: ["error": "invalid_pdf", "message": message], options: [.sortedKeys])
  FileHandle.standardOutput.write(output)
  FileHandle.standardOutput.write(Data([10]))
  exit(1)
}
