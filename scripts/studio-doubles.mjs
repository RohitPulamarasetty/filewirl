// IPC doubles for Studio in a plain browser: the native side is replaced by
// representative data so layout and screenshots can be checked. Native
// behaviour is verified in the installed app.
export function studioDoubles({ preview, welcome = false, officeBytes = "", version = "0.1.0-preview.2", pictures = null }) {
  localStorage.setItem("filewirl-interface-scale", "1");
  // The one-time welcome shows only when a page asks for it.
  if (!welcome) localStorage.setItem("filewirl-welcomed-v1", "yes");
  const file = (id, name, w, h) => ({ id, name, info: { format: "png", width: w, height: h, bytes: 453240, alpha: true, icc: false, editable: true } });
  const files = pictures?.map((p, i) => file("abc"[i], ...p)) ?? [file("a", "harbour-at-dawn.png", 1600, 1067), file("b", "portrait-of-a-lighthouse-keeper.png", 900, 1200)];
  const doc = (id, name, pages) => ({ id, name, info: { pages, version: "1.7", bytes: 120000 * pages, title: null, author: null, subject: null, keywords: null, creator: null, producer: null, xmp: false, outlines: false, forms: false, tagged: false, protected: false, links: false, sizes: Array.from({ length: pages }, () => [595, 842, 0]) } });
  const docs = [doc("p1", "annual-report-2026.pdf", 6), doc("p2", "appendix.pdf", 2)];
  window.__TAURI_INTERNALS__ = {
    metadata: { currentWindow: { label: "studio" }, currentWebview: { label: "studio" } },
    transformCallback: () => 1,
    convertFileSrc: (id, scheme) => `${scheme}://localhost/${encodeURIComponent(id)}`,
    unregisterCallback: () => {},
    invoke: async (command, args) => {
      // No native zoom here: the preview falls back to CSS zoom.
      if (command.startsWith("plugin:webview")) throw Error("no native zoom in the audit");
      if (command === "selection") return { files: [], smoke: false, checksum: false, host_settings: true };
      if (command === "subscribe_handoff") { window.__handoff = args.updates; return null; }
      if (command === "accept_handoff") { const next = window.__pending ?? null; window.__pending = null; return next; }
      if (command === "choose_any_files") {
        window.__pending = { tool: null, files, pdfs: 0, others: 0, skipped: [], inputs: files.map((f) => ({ name: f.name, format: "png", category: "images" })), more: false };
        setTimeout(() => window.__handoff?.onmessage(null));
        return { kind: "routed" };
      }
      if (command === "choose_images") return files;
      if (command === "compatible_image_tools") return ["convert", "compress", "resize", "crop", "rotate", "adjust", "watermark", "canvas", "metadata", "redact", "palette", "icons", "combine", "split", "images-pdf"];
      if (command === "preview_image" || command === "preview_edits") return preview;
      if (command === "image_pdf_layout") return args.items.map((_, i) => ({ width: 595.28, height: 841.89, placements: [{ input_index: i, x: 28, y: 300, width: 539, height: 300, clip: [28, 28, 539, 786] }] }));
      if (command === "pdf_selection") return docs;
      if (command === "choose_documents" || command === "choose_document_folder") {
        const ext = (args?.extensions ?? ["csv"])[0];
        const family = ["docx", "docm", "odt", "rtf", "md", "txt", "html", "pdf"].includes(ext) ? "document" : ["pptx", "pptm", "odp"].includes(ext) ? "presentation" : ["xlsx", "xlsm", "xlsb", "xls", "ods", "csv", "tsv"].includes(ext) ? "spreadsheet" : "data";
        const details = family === "spreadsheet" ? [["Rows", "1,204"]] : [];
        const report = (b) => ({ family, format: ext, bytes: b, details, items: [] });
        return { files: [{ id: "d1", name: `quarterly-sales.${ext}`, report: report(48210) }, { id: "d2", name: `regional-targets.${ext}`, report: report(9120) }], rejected: [] };
      }
      if (command === "preview_bytes" && officeBytes) return Uint8Array.from(atob(officeBytes), (c) => c.charCodeAt(0)).buffer;
      if (command === "pdf_pages") return [];
      if (command === "utility_selection" || command === "file_selection") return [];
      if (command === "animation_selection") return null;
      if (command === "inspect_image_metadata") return { fields: [], location: false, camera: false, dates: false, software: false, comments: false };
      if (command === "plugin:window|is_focused") return true;
      if (command === "app_version") return version;
      if (command === "audio_outputs") return ["wav", "flac", "mp3", "opus", "m4a", "alac", "aac", "aiff", "caf"];
      if (command === "video_outputs") return ["mp4", "mov", "m4v", "webm", "mkv", "gif"];
      if (command === "video_codecs") return ["hevc", "prores"];
      if (command === "media_preview") return { seconds: 62.5, details: [["Duration", "01:02"]], frame: null, peaks: Array.from({ length: 200 }, (_, i) => (i * 37) % 255) };
      if (command === "check_for_updates" && version !== "0.1.0-preview.2") return { current: version, newer: false, latest: null };
      if (command === "check_for_updates")
        return { current: "0.1.0-preview.2", newer: true, latest: { tag: "v0.1.0-preview.3", name: "Filewirl 0.1.0 Preview 3", published: "2026-12-05", prerelease: true, notes: "Readable settings in every tool.\nSpreadsheet and document tools open files again.\nUpdate checks and a new About page.", installer: { name: "Filewirl-0.1.0-preview.3-universal.dmg", bytes: 41_200_000 } }, installable: false, blocker: "This build can’t verify updates yet." };
      if (command === "update_status") return null;
      if (command === "history_list")
        return { enabled: true, retention_days: 30, available: true, entries: [
          { id: "h1", at_ms: Date.now() - 120000, operation: "compress", title: "Compress images", files: 4, failed: 0, cancelled: false, input_formats: ["jpeg"], output_formats: ["jpeg"], input_bytes: 4_000_000, output_bytes: 1_200_000, folder: null, outputs: [], settings: null },
          { id: "h2", at_ms: Date.now() - 86_400_000, operation: "pdf-merge", title: "Merge PDFs", files: 3, failed: 0, cancelled: false, input_formats: ["pdf"], output_formats: ["pdf"], input_bytes: 900_000, output_bytes: 880_000, folder: null, outputs: [], settings: null },
        ] };
      return null;
    },
  };
}
