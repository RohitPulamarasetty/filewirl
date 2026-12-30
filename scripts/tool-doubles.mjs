// Native-side doubles that leave every tool screen populated: files of the kinds
// the open tool reads, drawn previews, progress, results and failures. Used by
// check-tool-screens.mjs; nothing here says anything about what the engine does.
//
// The page steers them through `window.__native`:
//   mode   "ok" (default), "hang" (stops after some progress) or "fail"
//   choose "ok" (default) or "hang" (the chooser never answers: loading state)
export function toolDoubles() {
  localStorage.setItem("filewirl-welcomed-v1", "yes");
  localStorage.setItem("filewirl-interface-scale", "1");
  const native = (window.__native = { mode: "ok", choose: "ok", calls: [], drops: {} });
  const callbacks = new Map();
  let nextCallback = 0;
  const sent = new Map();
  const emit = (channel, message) => {
    if (!channel) return;
    const index = sent.get(channel.id) ?? 0;
    sent.set(channel.id, index + 1);
    callbacks.get(channel.id)?.({ index, message });
  };
  native.drop = (kind, message) => emit(native.drops[kind], message);

  // Drawn pictures ----------------------------------------------------------------
  const scene = (width, height, seed = 0) => {
    const canvas = document.createElement("canvas");
    canvas.width = width;
    canvas.height = height;
    const g = canvas.getContext("2d");
    const sky = g.createLinearGradient(0, 0, 0, height);
    sky.addColorStop(0, ["#1e3a6e", "#5b2a68", "#14505c"][seed % 3]);
    sky.addColorStop(1, ["#f0a45c", "#f2c179", "#a8d8c0"][seed % 3]);
    g.fillStyle = sky;
    g.fillRect(0, 0, width, height);
    g.fillStyle = "#ffe9b0";
    g.beginPath();
    g.arc(width * 0.7, height * 0.38, Math.min(width, height) * 0.1, 0, Math.PI * 2);
    g.fill();
    g.fillStyle = "#23303f";
    g.beginPath();
    g.moveTo(0, height);
    for (let i = 0; i <= 10; i++) g.lineTo((width * i) / 10, height * (0.68 + 0.09 * Math.sin(i * 1.7 + seed)));
    g.lineTo(width, height);
    g.fill();
    g.fillStyle = "#f7f4ee";
    g.fillRect(width * 0.2, height * 0.42, width * 0.06, height * 0.3);
    g.fillStyle = "#c0392b";
    g.fillRect(width * 0.19, height * 0.38, width * 0.08, height * 0.05);
    return canvas.toDataURL();
  };
  const prose = [["Prepared for Alex Morgan, account 4482 1190, by the finance team.", 136], ["Questions go to alex.morgan@example.org or to the front desk.", 158], ["Alex Morgan signs the last page.", 180]];
  /** The words drawn on every sheet, where they are drawn. */
  const wordsOfPaper = () => {
    const g = document.createElement("canvas").getContext("2d");
    g.font = "13px sans-serif";
    return prose.flatMap(([text, y], line) => {
      let at = 0;
      return text.split(" ").map((word) => {
        const x = 60 + g.measureText(text.slice(0, at)).width;
        at += word.length + 1;
        return { text: word, line, rect: { x: x / 595, y: (y - 12) / 842, width: g.measureText(word).width / 595, height: 16 / 842 } };
      });
    });
  };
  const sheetOfPaper = (page) => {
    const canvas = document.createElement("canvas");
    canvas.width = 595;
    canvas.height = 842;
    const g = canvas.getContext("2d");
    g.fillStyle = "#fff";
    g.fillRect(0, 0, 595, 842);
    g.fillStyle = "#222";
    g.font = "26px sans-serif";
    g.fillText(`Annual report · page ${page}`, 60, 90);
    g.font = "13px sans-serif";
    for (const [text, y] of prose) g.fillText(text, 60, y);
    g.fillStyle = "#777";
    for (let i = 3; i < 22; i++) g.fillRect(60, 130 + i * 28, 300 + ((i * 53 + page * 31) % 170), 8);
    return canvas.toDataURL();
  };

  // Files -------------------------------------------------------------------------
  const image = (id, name, format, width, height) => ({ id, name, info: { format, width, height, bytes: 2_453_240, alpha: format === "png", icc: false, editable: true } });
  const images = [
    image("a", "harbour-at-dawn.png", "png", 1600, 1067),
    image("b", "portrait-of-a-lighthouse-keeper-winter-2026-final.jpg", "jpeg", 900, 1200),
    image("c", "coast-road.webp", "webp", 1920, 1080),
  ];
  const family = (format) =>
    ["docx", "docm", "odt", "rtf", "md", "markdown", "epub", "html", "htm"].includes(format) ? "document"
    : ["pptx", "pptm", "odp"].includes(format) ? "presentation"
    : ["xlsx", "xlsm", "xlsb", "xls", "ods", "csv", "tsv"].includes(format) ? "spreadsheet"
    : ["zip", "7z", "tar", "tar.gz", "tar.bz2", "tar.xz"].includes(format) ? "archive"
    : ["mp3", "m4a", "aac", "wav", "flac", "ogg", "opus", "aiff", "aif", "caf"].includes(format) ? "audio"
    : ["mp4", "mov", "m4v", "3gp", "mkv", "webm", "avi", "gif"].includes(format) ? "video"
    : ["png", "jpg", "jpeg", "webp", "heic"].includes(format) ? "image"
    : format === "pdf" ? "pdf"
    : ["srt", "vtt", "ass", "ssa"].includes(format) ? "subtitles"
    : "data";
  const stems = ["quarterly-sales-by-region-and-channel-2026-final-v3", "meeting-notes", "site-survey"];
  const details = (f) =>
    ({
      video: [["Duration", "01:32"], ["Picture", "1920 × 1080 · 29.97 fps"], ["Video", "H.264"], ["Sound", "AAC stereo"]],
      audio: [["Duration", "03:12"], ["Sound", "44.1 kHz stereo"]],
      spreadsheet: [["Sheets", "3"], ["Rows", "1,204"], ["Columns", "8"]],
      archive: [["Entries", "42"], ["Unpacked", "18.4 MB"]],
      document: [["Pages", "12"], ["Words", "3,480"]],
      presentation: [["Slides", "18"]],
      subtitles: [["Cues", "412"], ["Last cue ends", "01:31"]],
      image: [["Size", "1600 × 1067"]],
      data: [["Records", "1,204"], ["Encoding", "UTF-8"]],
    })[f] ?? [];
  const chosen = (tool, extensions) => {
    if (extensions) window.__extensions = extensions;
    const specific = (extensions ?? []).filter((e) => e !== "*");
    const format = specific.includes("docx") ? "docx" : specific.includes("csv") && !specific.includes("xlsx") ? "csv" : specific[0] ?? "pdf";
    const one = ["audio-tags", "archive-extract", "archive-test", "archive-convert", "file-split", "sheet-edit"].includes(tool);
    const two = ["file-compare", "video-add-audio"].includes(tool);
    let formats = one ? [format] : two ? [format, format] : [format, format, format];
    if (tool === "video-add-audio") formats = ["mp4", "mp3"];
    if (tool === "sheet-edit") formats = ["xlsx"];
    if (tool === "subtitle-add") formats = ["mkv", "srt", "vtt"];
    if (tool === "pdf-repair" || tool === "pdf-sheets") formats = ["pdf"];
    if (tool === "hash-verify") formats = ["sha256", "mp4", "zip"];
    if (tool === "file-join") formats = ["001", "002", "003"];
    if (tool === "data-convert" || tool === "data-format") formats = ["json", "json"];
    // check-file-manager.mjs sets window.__manyFiles to load hundreds of files.
    if (window.__manyFiles) formats = Array.from({ length: window.__manyFiles }, () => format);
    const files = formats.map((f, i) => ({
      id: `f${i}`,
      name: window.__manyFiles ? `scan-${String(i + 1).padStart(4, "0")}.${f}` : tool === "file-join" ? `holiday-film.mp4.${f}` : `${stems[i]}.${f}`,
      report: { family: family(f), format: f, bytes: [48_210_400, 912_000, 4_380_000][i % 3], details: details(family(f)), items: family(f) === "archive" ? ["photos/", "photos/harbour.jpg", "notes.txt"] : [] },
    }));
    window.__docList = files;
    return { files, rejected: [] };
  };
  const pdf = (id, name, pages) => ({ id, name, info: { pages, version: "1.7", bytes: 120_000 * pages, title: "Annual report 2026", author: "Alex Morgan", subject: null, keywords: null, creator: null, producer: "Example writer", xmp: false, outlines: true, forms: true, tagged: false, protected: false, links: true, chapters: pages > 4 ? [["Overview", 2], ["Accounts", 6]] : [], sizes: Array.from({ length: pages }, () => [595, 842, 0]) } });
  const pdfs = [pdf("p1", "annual-report-2026-with-appendices-and-signatures.pdf", 12), pdf("p2", "appendix.pdf", 2)];
  const widget = (y, option = null) => ({ page: 1, rect: { x: 0.1, y, width: 0.4, height: 0.03 }, option });
  const field = (name, kind, extra) => ({ name, kind, value: null, options: [], read_only: false, required: false, multiline: false, editable: false, multi_select: false, max_length: null, widgets: [widget(0.2)], ...extra });
  const fields = [
    field("Full name", "text", { required: true }),
    field("applicant.address.line_one_as_printed_on_the_statement", "text", { multiline: true, widgets: [widget(0.26)] }),
    field("I agree to the terms", "checkbox", { value: false, widgets: [widget(0.3)] }),
    field("Plan", "radio", { options: ["basic", "professional"], widgets: [widget(0.4, "basic")] }),
    field("Country", "combo", { options: ["India", "Kenya"], widgets: [widget(0.5)] }),
    field("Topics", "list", { options: ["billing", "support", "news"], multi_select: true, widgets: [widget(0.6)] }),
  ];

  const tool = () => window.__tool ?? "";
  const run = (args, result) => {
    if (native.mode === "fail") return Promise.reject("The disk is full. Free some space and run this again.");
    emit(args.progress, { stage: "working", completed: 1, total: 3, input_id: "a" });
    // Stays at work until Cancel, which ends it the way the engine does.
    if (native.mode === "hang") return new Promise((_, reject) => (native.stop = () => reject("This operation was cancelled.")));
    return result;
  };
  const choose = (result) => (native.choose === "hang" ? new Promise(() => {}) : result);
  const saved = { id: "o1", name: "annual-report-2026-copy.pdf", pages: 12, files: 1, bytes: 620_000, source_bytes: 1_440_000, images: 3, directory: false, protected: false, notes: ["1 attachment was not carried over."] };
  const output = (i, name) => ({ id: `o${i}`, name, bytes: 1_204_000 + i, directory: false });

  window.__TAURI_INTERNALS__ = {
    metadata: { currentWindow: { label: "studio" }, currentWebview: { label: "studio" } },
    transformCallback: (callback) => {
      callbacks.set(++nextCallback, callback);
      return nextCallback;
    },
    unregisterCallback: (id) => callbacks.delete(id),
    // FILEWIRL_PLAYABLE=1 (check-tool-screens) supplies a real, playable recording here.
    convertFileSrc: (id, scheme) => window.__playable?.(id) ?? `${scheme}://localhost/${encodeURIComponent(id)}`,
    invoke: async (command, args) => {
      native.calls.push(command);
      if (command === "cancel_job") { native.stop?.(); native.stop = null; return null; }
      if (command.startsWith("save_")) native.last = JSON.parse(JSON.stringify(args));
      if (command.startsWith("plugin:webview")) throw Error("no native zoom here");
      if (command === "subscribe_image_drop") native.drops.image = args.updates;
      if (command === "subscribe_file_drop") native.drops.file = args.updates;
      if (command === "subscribe_pdf_drop") native.drops.pdf = args.updates;
      if (command === "enable_image_drop") native.imageDrop = args.enabled;
      if (command === "enable_file_drop") native.fileDrop = args.enabled;
      if (command === "enable_pdf_drop") native.pdfDrop = args.enabled;
      if (command === "selection") return { files: [], smoke: false, checksum: false, host_settings: true };
      if (["file_selection", "pdf_selection", "utility_selection"].includes(command)) return [];
      if (command === "animation_selection") return null;
      if (command === "history_list") return { enabled: true, retention_days: 30, available: true, entries: [] };
      // `?open-formats` is a computer with no AAC or H.264, as Linux is.
      const open = location.search === "?open-formats";
      if (command === "audio_outputs") return open ? ["wav", "flac", "mp3", "opus", "alac", "aiff", "caf"] : ["wav", "flac", "mp3", "opus", "m4a", "alac", "aac", "aiff", "caf"];
      if (command === "video_outputs") return open ? ["webm", "mkv", "gif"] : ["mp4", "mov", "m4v", "webm", "mkv", "gif"];
      if (command === "system_video_outputs") return open ? [] : ["mp4", "mov", "m4v"];
      if (command === "ocr_languages") return ["en-US", "fr-FR", "ja-JP"];
      if (command === "video_codecs") return ["hevc", "prores"];
      if (command === "choose_images") return choose({ files: window.__tool === "split" ? images.slice(0, 1) : images, skipped: [] });
      // The host hands chosen files to the same route Wirl's More tools uses.
      if (command === "subscribe_handoff") { native.handoff = args.updates; return null; }
      if (command === "accept_handoff") { const next = native.pending ?? null; native.pending = null; return next; }
      if (command === "choose_any_files") {
        if (native.choose === "hang") return choose();
        native.pending = { tool: null, files: images, pdfs: 0, others: 0, skipped: [], inputs: images.map((f) => ({ name: f.name, format: f.info.format, category: "images" })), more: false };
        setTimeout(() => native.handoff?.onmessage(null));
        return { kind: "routed" };
      }
      if (command === "choose_watermark") return image("w", "studio-logo.png", "png", 480, 200);
      if (command === "compatible_image_tools") return ["convert", "compress", "resize", "crop", "rotate", "adjust", "enhance", "watermark", "canvas", "metadata", "redact", "palette", "icons", "combine", "split", "images-pdf"];
      if (command === "preview_image") return scene(args.id === "b" ? 450 : 800, args.id === "b" ? 600 : 533, args.id === "b" ? 1 : args.id === "c" ? 2 : 0);
      if (command === "preview_edits") return (native.previews = [...(native.previews ?? []), args]), run(args, { input_id: args.id, width: 1600, height: 1067, bytes: 812_000, image: scene(800, 533), metadata_retained: [] });
      if (command === "run_job")
        return run(args, { cancelled: false, failures: [{ name: "coast-road.webp", message: "This file changed after it was chosen." }], results: args.ids.slice(0, 2).map((id, i) => ({ id: `r${i}`, name: `harbour-at-dawn-${i + 1}.webp`, input_name: images[i].name, input_id: id, bytes: 412_000, width: 1600, height: 1067 })) });
      if (command === "inspect_image_metadata")
        return { total_fields: 4, has_gps: true, has_icc_profile: true, truncated: false, fields: [["Camera", "Example X100"], ["Date taken", "2026-05-02 06:12:44"], ["GPS position", "12.9716 N, 77.5946 E"], ["Software", "Example Editor 14.2 (Macintosh) with a long build name"]].map(([name, value], i) => ({ id: `m${i}`, name, value, group: "Exif", sensitive: i === 2 })) };
      if (command === "extract_palette") return run(args, { colour_space: "sRGB", pixel_count: 1_707_200, visible_pixels: 1_707_200, colours: [[30, 58, 110, 34], [240, 164, 92, 24], [35, 48, 63, 21], [255, 233, 176, 9], [247, 244, 238, 7], [192, 57, 43, 5]].map(([r, g, b, w]) => ({ rgb: [r, g, b], hex: "#" + [r, g, b].map((n) => n.toString(16).padStart(2, "0")).join(""), weight_percent: w })) });
      if (command === "image_pdf_layout") return args.items.map((_, i) => ({ width: 595.28, height: 841.89, placements: [{ input_index: i, x: 28, y: 250, width: 539, height: 340, clip: [28, 28, 539, 786] }] }));
      if (command === "create_image_pdf") return run(args, { id: "o1", name: "pictures.pdf", pages: 3, images: 3, bytes: 912_000, files: 1, directory: false });
      if (command === "combine_layout") return { width: 3200, height: 2134, columns: 2, rows: 2, label_height: 0, font_px: 24, size: 1600, reduced: false, cells: args.ids.map((_, i) => ({ x: (i % 2) * 1600, y: Math.floor(i / 2) * 1067, width: 1600, height: 1067, scaled_width: 1600, scaled_height: 1067, offset_x: 0, offset_y: 0 })) };
      if (command === "combine_images") return run(args, { id: "o1", name: "combined.png", width: 3200, height: 2134, images: 3, bytes: 3_120_000 });
      if (command === "split_layout") return { width: 1600, height: 1067, columns: 3, rows: 3, tiles: Array.from({ length: 9 }, (_, i) => ({ row: Math.floor(i / 3), column: i % 3, x: (i % 3) * 533, y: Math.floor(i / 3) * 355, width: 533, height: 355 })) };
      if (command === "split_image") return run(args, { id: "o1", name: "harbour-at-dawn-tiles", tiles: 9, columns: 3, rows: 3, bytes: 3_120_000 });
      if (command === "choose_animation") return choose({ id: "g", name: "loading-spinner-animation.gif", bytes: 840_000, info: { width: 480, height: 320, duration_ms: 1200, loop_count: null, frames: Array.from({ length: 12 }, (_, i) => ({ index: i, delay_ms: 100, width: 480, height: 320, left: 0, top: 0, disposal: "keep" })) } });
      if (command === "preview_animation") return scene(480, 320, args.index % 3);
      if (command === "save_animation_frame" || command === "save_animation_frames") return run(args, { id: "o1", name: "loading-spinner-frame-1.png", width: 480, height: 320, bytes: 90_000, index: 0, frames: 12, delay_ms: 100 });
      if (command === "choose_pdfs") return choose({ documents: ["pdf-merge", "pdf-organize"].includes(tool()) ? pdfs : tool() === "pdf-unlock" ? [{ ...pdfs[0], info: { ...pdfs[0].info, protected: true } }] : pdfs.slice(0, 1), rejected: [] });
      if (command === "pdf_pages") return args.pages.map((page) => ({ page, width: 595, height: 842, picture: sheetOfPaper(page) }));
      if (command === "pdf_edit_info") return { pages: Array.from({ length: 12 }, () => ({ width: 595, height: 842, rotate: 0 })), digitally_signed: true, protected: false, xfa: "none", fields };
      if (command === "pdf_edit_text") {
        const words = wordsOfPaper();
        if (args.page) return { words, matches: [], truncated: false, pages_without_text: [] };
        const wanted = args.find.kind === "email" ? ["alex.morgan@example.org"] : args.find.query.toLowerCase().split(" ");
        const hits = words.flatMap((_, i) => (wanted.every((w, n) => words[i + n]?.text.toLowerCase().startsWith(w)) ? [words.slice(i, i + wanted.length)] : []));
        return { words: [], truncated: false, pages_without_text: [12], matches: [1, 2, 3].flatMap((page) => hits.map((hit) => ({ page, text: hit.map((w) => w.text).join(" "), rects: [{ ...hit[0].rect, width: hit.at(-1).rect.x + hit.at(-1).rect.width - hit[0].rect.x }] }))) };
      }
      if (command === "signature_save") return (window.__kept = [{ id: "s1", kind: args.kind, data: args.data }]);
      if (command === "signature_list") return window.__kept ?? [];
      if (command === "save_pdf") return run(args, saved);
      if (command === "save_pdf_edit") return run(args, { saved, warnings: ["This PDF has a digital signature. The saved copy changes the document, so that signature will no longer verify."] });
      if (command === "remove_document") { window.__docList = (window.__docList ?? []).filter((f) => f.id !== args.id); return window.__docList; }
      if (command === "clear_pdfs") return null;
      if (command === "remove_pdf") return [];
      if (command === "clear_files") return null;
      if (command === "enable_page_drop") { if (args.enabled) native.drops[args.page] = args.updates; else delete native.drops[args.page]; }
      if (command === "clear_documents") { window.__docList = []; return null; }
      if (command === "choose_documents") return choose(chosen(tool(), args.extensions));
      if (command === "choose_document_folder") return choose(chosen(tool(), args.extensions));
      if (command === "document_layout") return Array.from({ length: window.__pageCount ?? 3 }, () => [595, 842]);
      if (command === "document_pages") return args.pages.map((page) => ({ page, width: 595, height: 842, picture: sheetOfPaper(page) }));
      if (command === "preview_bytes") throw "This preview needs the desktop app.";
      if (command === "preview_text") return { text: '{\n  "region": "North",\n  "revenue": 48210,\n  "channels": ["retail", "online", "partners"],\n  "note": "A long line that shows how the preview treats text that is wider than the panel it sits in"\n}', truncated: true };
      if (command === "preview_table") {
        const { sheet = "Sales" } = args.options ?? {}, view = args.view ?? { first_row: 0, max_rows: 200, max_columns: 100 };
        (native.views ??= []).push(view);
        const all = [["Region", "Channel", "Revenue", "Target", "Owner", "Updated", "Notes", "Status"], ...Array.from({ length: 1203 }, (_, i) => [["North", "South", "East"][i % 3], "Retail", `${48210 + i}`, "50000", "A. Rao", "2026-05-02", "Carried over", i === 900 ? "Overdue" : "Open"])];
        const find = view.find?.toLowerCase(), matches = find ? all.flatMap((row, r) => row.flatMap((v, c) => (v.toLowerCase().includes(find) ? [[r, c]] : []))) : [];
        const values = view.column === undefined ? [] : all.slice(view.header ? 1 : 0).map((row) => row[view.column]), numbers = values.map(Number).filter(Number.isFinite);
        const column = view.column === undefined ? null : { index: view.column, filled: values.length, empty: 0, distinct: new Set(values).size, numbers: numbers.length, sum: numbers.reduce((a, b) => a + b, 0), least: numbers.length ? Math.min(...numbers) : null, greatest: numbers.length ? Math.max(...numbers) : null };
        return { sheets: ["Sales", "Targets"], sheet, first_row: view.first_row, rows: all.slice(view.first_row, view.first_row + view.max_rows).map((row) => row.slice(0, view.max_columns)), total_rows: all.length, total_columns: 8, delimiter: null, notices: [], matches: matches.slice(0, 2000), match_count: matches.length, column };
      }
      if (command === "media_preview") return { seconds: 92.5, details: [["Duration", "01:32"], ["Picture", "1920 × 1080"], ["Frame rate", "30 fps"]], frame: scene(640, 360).split(",")[1], peaks: args.waveform === false ? [] : Array.from({ length: 200 }, (_, i) => 30 + ((i * 37) % 220)) };
      if (command === "run_file_tool") {
        if (!args.options.preview) native.ran = JSON.parse(JSON.stringify(args));
        const options = args.options ?? {};
        if (options.preview) {
          if (args.tool === "audio-tags") return { outputs: [], source_bytes: 0, notices: [], preview: [["title", "Harbour at dawn"], ["artist", "The Lighthouse Keepers"], ["album", "Coast"], ["date", "2026"], ["track", "3"]] };
          if (args.tool === "archive-extract") return { outputs: [], source_bytes: 0, notices: [], preview: [["photos/harbour.jpg", "2400000"], ["photos/coast-road.webp", "1100000"], ["documents/a-rather-long-folder-name/annual-report-2026-final.pdf", "900000"], ["notes.txt", "2000"]] };
          return { outputs: [], source_bytes: 0, notices: [], preview: args.ids.map((_, i) => [`${stems[i]}.pdf`, `${stems[i]}-01.pdf`]) };
        }
        // A batch in which one file is damaged: the others are saved, and it is named.
        if (native.mode === "partial") return run(args, { outputs: [output(1, "quarterly-sales-converted.pdf")], source_bytes: 1_200_000, notices: [], failures: [{ file: 1, name: "a-damaged-file-with-a-rather-long-name-2026-final-v3.docx", message: "This file isn't a readable document package." }] });
        return run(args, { outputs: [output(1, "quarterly-sales-by-region-and-channel-2026-final-v3-converted.pdf"), output(2, "meeting-notes-converted.pdf")], source_bytes: 53_500_000, notices: ["1 embedded font was replaced with a similar one."] });
      }
      if (command === "choose_files") return choose([{ id: "c1", name: "installer-image-2026.dmg", bytes: 812_000_000 }, { id: "c2", name: "annual-report-2026-with-appendices-and-signatures.pdf", bytes: 1_440_000 }]);
      if (command === "hash_files") return run(args, { cancelled: false, failures: [], results: [{ input_id: "c1", name: "installer-image-2026.dmg", bytes: 812_000_000, sha256: "9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08" }, { input_id: "c2", name: "annual-report-2026-with-appendices-and-signatures.pdf", bytes: 1_440_000, sha256: "60303ae22b998861bce3b28f33eec1be758a213c86c93c076dbe9f558c11c752" }] });
      if (command === "choose_output_directory") return { id: "d1", name: "Exports for the client, May 2026" };
      if (command === "plugin:window|is_focused") return true;
      if (command === "app_version") return "0.8.0";
      return null;
    },
  };
}
