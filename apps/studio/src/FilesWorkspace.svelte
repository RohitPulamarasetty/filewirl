<script lang="ts">
  import { invoke, Channel } from "@tauri-apps/api/core";
  import { onMount, tick, untrack } from "svelte";
  import OperationIcon from "./OperationIcon.svelte";
  import MediaPreview from "./MediaPreview.svelte";
  import TextPreview from "./TextPreview.svelte";
  import ArchiveTree from "./ArchiveTree.svelte";
  import registry from "./toolRegistry.json";
  import { formatBytes } from "./pdfPages";
  import { type FileFamily, familyForReport, formatLabel, parseTime } from "./files";

  type Report = { family: string; format: string; bytes: number; details: [string, string][]; items: string[] };
  export type OpenFile = { id: string; name: string; report: Report };
  type Rejected = { name: string; message: string };
  type Choice = { files: OpenFile[]; rejected: Rejected[] };
  type DropUpdate =
    | { state: "hover"; count: number }
    | { state: "leave" | "loading" }
    | { state: "accepted"; choice: Choice }
    | { state: "failed"; message: string };
  export type FileSaved = {
    outputs: { id: string; name: string; bytes: number; directory: boolean }[];
    source_bytes: number;
    notices: string[];
    preview?: [string, string][];
  };
  export type FileSaveRecord = { tool: string; title: string; files: OpenFile[]; saved: FileSaved };

  let {
    family,
    tool = $bindable(""),
    active = true,
    busy = $bindable(false),
    systemMedia = true,
    preset: request,
    onsaved,
    onfamily,
  }: {
    family: FileFamily;
    tool?: string;
    active?: boolean;
    busy?: boolean;
    /** The system audio and video encoders exist (macOS). */
    systemMedia?: boolean;
    /** Settings understood from a search, applied for review when the tool opens. */
    preset?: { format?: string; preset?: string; start?: number };
    onsaved?: (record: FileSaveRecord) => void;
    /** Files handed over from Home belong in another family. */
    onfamily?: (family: FileFamily) => void;
  } = $props();

  type Tool = (typeof registry)[number] & { output_formats?: string[] };
  const current = $derived((registry as Tool[]).find((t) => t.id === tool));

  let files = $state<OpenFile[]>([]);
  let choosing = $state(false);
  let dropHover = $state(0);
  let error = $state("");
  let notices = $state<string[]>([]);
  let status = $state("");
  let stage = $state("");
  let completed = $state(0);
  let total = $state(0);
  let saved = $state<FileSaved | null>(null);
  let savedCard = $state<HTMLElement | null>(null);
  let drops: Channel<DropUpdate> | undefined;

  // Settings ------------------------------------------------------------------------
  let to = $state("");
  let name = $state("");
  let combine = $state(false);
  let notes = $state(true);
  let page = $state<"a4" | "letter">("a4");
  let pretty = $state(true);
  let indent = $state(2);
  let header = $state(true);
  let rowsPerFile = $state(1000);
  let trim = $state(true);
  let dedupe = $state(true);
  let dropEmpty = $state(true);
  let encoding = $state("auto");
  // Spreadsheet and table settings.
  let sheetName = $state("");
  let inputDelim = $state("auto");
  let readEncoding = $state("auto");
  let outDelim = $state(",");
  let toTouched = $state(false);
  // Table editor settings; columns are referred to by position so repeated or blank headers work.
  let editDelim = $state("keep");
  let hiddenCols = $state<number[]>([]);
  let renames = $state<Record<number, string>>({});
  let edFind = $state("");
  let edReplace = $state("");
  let edFindCol = $state("");
  let edWhole = $state(false);
  let edCase = $state(false);
  let edFilterOn = $state(false);
  let edFilterCol = $state("#1");
  let edFilterOp = $state("equals");
  let edFilterValue = $state("");
  let edSortOn = $state(false);
  let edSortCol = $state("#1");
  let edSortDesc = $state(false);
  let edFill = $state("");
  let edFillOn = $state(false);
  let edEmptyCols = $state(false);
  let edTranspose = $state(false);
  let edProtect = $state(true);
  // Unlike cleaning, editing removes nothing unless asked.
  let edTrim = $state(false);
  let edDedupe = $state(false);
  let edDropEmpty = $state(false);
  type TablePreview = { sheets: string[]; sheet: string; rows: string[][]; total_rows: number; total_columns: number; delimiter: string | null; notices: string[] };
  let tablePreview = $state<TablePreview | null>(null);
  let tablePreviewError = $state("");
  let previewFileId = $state("");
  let previewSheet = $state("");
  let lineEndings = $state<"keep" | "lf" | "crlf">("lf");
  let level = $state(6);
  // Archive passwords live only in this view for one run; they are never saved.
  let protect = $state(false);
  let password = $state("");
  let confirmPassword = $state("");
  const lockable = $derived(tool === "archive-create" && (to === "zip" || to === "7z"));
  let base64Mode = $state<"encode" | "decode">("encode");
  let start = $state("");
  let end = $state("");
  let gain = $state(0);
  let normalize = $state(false);
  let channels = $state<"keep" | "1" | "2">("keep");
  let sampleRate = $state<"keep" | "44100" | "48000" | "22050" | "96000">("keep");
  let fadeIn = $state(0);
  let fadeOut = $state(0);
  let bitrate = $state(256);
  // "High" is 256 kbps, the quality audio tools have always saved at.
  let audioQuality = $state<"smaller" | "balanced" | "high" | "custom">("high");
  const audioBitrates = { smaller: 128, balanced: 192, high: 256 };
  let preset = $state("1080p");
  // Video settings the media engine understands.
  let videoSize = $state("best");
  let videoQuality = $state("balanced");
  let videoFps = $state("keep");
  let videoBitrate = $state("");
  let videoRotate = $state("0");
  let videoFlip = $state("none");
  let videoCrop = $state({ top: 0, right: 0, bottom: 0, left: 0 });
  let videoMute = $state(false);
  let advancedOpen = $state(false);
  let frameMode = $state<"one" | "many">("one");
  let framesPerSecond = $state(1);
  let similar = $state(true);
  let threshold = $state(6);
  let pattern = $state("{name}");
  let find = $state("");
  let replaceWith = $state("");
  let letterCase = $state<"keep" | "lower" | "upper" | "title">("keep");
  let startNumber = $state(1);
  let digits = $state(2);
  let inPlace = $state(false);
  let partMb = $state(100);
  let pageList = $state("");
  let cropMm = $state({ top: 0, right: 0, bottom: 0, left: 0 });
  let qrText = $state("");
  let qrSize = $state(1024);
  let qrLevel = $state<"low" | "medium" | "quartile" | "high">("medium");
  /** Old and new names, refreshed as the rename settings change. */
  let renamePreview = $state<[string, string][]>([]);
  let renameProblem = $state("");
  // Splitting, tags, GIFs and archive contents.
  let segment = $state("");
  let speed = $state("1");
  let removeSilence = $state(false);
  let silenceDb = $state(-45);
  let silenceSeconds = $state(0.7);
  let aspect = $state("keep");
  let aspectFit = $state<"crop" | "pad">("crop");
  let gifWidth = $state("keep");
  let gifSpeed = $state("1");
  let gifFps = $state("keep");
  let gifColors = $state(256);
  const tagNames = { title: "Title", artist: "Artist", album: "Album", date: "Year", track: "Track number", genre: "Genre", album_artist: "Album artist", composer: "Composer", comment: "Comment" };
  const mainTags = ["title", "artist", "album", "date", "track", "genre"] as const;
  const moreTags = ["album_artist", "composer", "comment"] as const;
  let tags = $state<Record<string, string>>({});
  /** What the one chosen file carries now; only differences are saved. */
  let savedTags = $state<Record<string, string>>({});
  let entries = $state<[string, string][]>([]);
  let picked = $state<string[]>([]);
  let listing = $state(false);
  let listProblem = $state("");
  let listNotices = $state<string[]>([]);
  const segmentDefault = $derived(tool === "audio-split" ? "10:00" : "1:00");
  const segmentSeconds = $derived(parseTime(segment || segmentDefault));
  let destination = $state<"originals" | "folder">("originals");
  let directory = $state<{ id: string; name: string } | null>(null);

  /** What this installation can write; the safe minimum until it answers. */
  let audioOutputs = $state<string[]>(["wav", "flac"]);
  void invoke<string[]>("audio_outputs").then((list) => { if (Array.isArray(list) && list.length) audioOutputs = list; }).catch(() => {});

  /** Video formats the engine says it can write; null until it answers. */
  let videoOutputs = $state<string[] | null>(null);
  void invoke<string[]>("video_outputs").then((list) => { if (Array.isArray(list) && list.length) videoOutputs = list; }).catch(() => {});

  const mediaTools = ["audio-convert", "audio-merge", "audio-split", "video-convert", "video-split", "video-merge", "video-audio"];
  const videoWriters = ["video-convert", "video-split", "video-merge"];
  /** The media engine is what writes MP3, so its presence means full video tools. */
  const engineReady = $derived(audioOutputs.includes("mp3"));
  /** Formats offered for the current tool, without those this computer can't encode. */
  const targets = $derived(
    (current?.output_formats ?? []).filter(
      (f) =>
        !mediaTools.includes(tool) ||
        (videoWriters.includes(tool)
          ? videoOutputs
            ? videoOutputs.includes(f)
            : engineReady || ["mp4", "mov", "m4v"].includes(f)
          : audioOutputs.includes(f)),
    ),
  );
  const defaults: Record<string, string> = {
    "document-convert": "pdf",
    "document-merge": "pdf",
    "slides-convert": "pdf",
    "ebook-convert": "pdf",
    "sheet-convert": "xlsx",
    "sheet-merge": "xlsx",
    "data-convert": "json",
    "archive-create": "zip",
    "archive-convert": "tar.gz",
    "audio-convert": "m4a",
    "qr-create": "png",
    "qr-read": "txt",
    "pdf-text": "txt",
    "audio-merge": "m4a",
    "video-convert": "mp4",
    "video-split": "mp4",
    "video-merge": "mp4",
    "audio-split": "m4a",
    "video-frames": "jpg",
    "video-audio": "m4a",
    "file-report": "csv",
    "file-hashes": "sha256",
  };
  // Each tool opens with its own sensible format.
  $effect(() => {
    const id = tool;
    const list = targets;
    if (!list.length) {
      to = "";
      return;
    }
    if (!list.includes(to)) to = list.includes(defaults[id]) ? defaults[id] : list[0];
  });
  const sheetFormats = ["xlsx", "xlsm", "xlsb", "xls", "ods"];
  const readsSettings = ["sheet-convert", "sheet-merge", "sheet-edit"];
  const previewTools = ["sheet-convert", "sheet-merge", "sheet-edit", "csv-clean", "csv-split", "csv-merge"];
  const csvLike = $derived(files.some((f) => ["csv", "tsv", "txt"].includes(f.report.format)));
  $effect(() => {
    if (files.length && !files.some((f) => f.id === previewFileId)) previewFileId = files[0].id;
  });
  const previewFile = $derived(files.find((f) => f.id === previewFileId) ?? files[0]);
  // A conversion should change something: Excel files open as CSV, tables as Excel.
  $effect(() => {
    if ((tool !== "sheet-convert" && tool !== "sheet-edit") || toTouched || !files.length) return;
    const own = files[0].report.format;
    // An edit saves in the file's own format when it can; a conversion changes it.
    const pick = tool === "sheet-edit" ? (targets.includes(own) ? own : "csv") : sheetFormats.includes(own) ? "csv" : "xlsx";
    if (targets.includes(pick) && to !== pick) to = pick;
  });
  // Merging and cleaning keep the input's format unless another is chosen.
  $effect(() => {
    if ((tool !== "csv-merge" && tool !== "csv-clean") || toTouched || !files.length) return;
    const pick = files[0].report.format === "tsv" ? "tsv" : "csv";
    if (targets.includes(pick) && to !== pick) to = pick;
  });
  /** Column names for the editor, from the first previewed row. */
  const editColumns = $derived.by(() => {
    const first = tablePreview?.rows[0] ?? [];
    return first.map((v, i) => (header && v.trim() ? v : `Column ${i + 1}`));
  });
  // A different table or sheet starts with every column kept.
  $effect(() => {
    void [previewFileId, tablePreview?.sheet, header];
    hiddenCols = [];
    renames = {};
    edFindCol = "";
  });
  /** The edit the settings describe, in the form the engine reads. */
  function editOptions() {
    const e: Record<string, unknown> = {};
    const kept = editColumns.map((_, i) => i).filter((i) => !hiddenCols.includes(i));
    if (hiddenCols.length) e.columns = kept.map((i) => `#${i + 1}`);
    const rn = kept.flatMap((i, n) => (renames[i]?.trim() && renames[i].trim() !== editColumns[i] ? [{ from: `#${n + 1}`, to: renames[i].trim() }] : []));
    if (rn.length) e.rename = rn;
    if (edFind) {
      e.find = edFind;
      e.replace = edReplace;
      if (edFindCol) e.find_column = edFindCol;
      if (edWhole) e.whole_cell = true;
      if (edCase) e.case_sensitive = true;
    }
    if (edFilterOn) e.filter = { column: edFilterCol, op: edFilterOp, value: edFilterValue };
    if (edSortOn) e.sort = { column: edSortCol, descending: edSortDesc };
    if (edFillOn) e.fill_missing = edFill;
    if (edEmptyCols) e.drop_empty_columns = true;
    if (edTranspose) e.transpose = true;
    if (!edProtect) e.protect_formulas = false;
    return e;
  }
  /** Settings that change how a table is read, shared by the preview and the run. */
  function readOptions(o: Record<string, unknown>) {
    if (csvLike) {
      if (inputDelim !== "auto") o.input_delimiter = inputDelim;
      if (readEncoding !== "auto") o.encoding = readEncoding;
    }
    return o;
  }
  // The preview reads with the settings on screen, so what is shown is what is converted.
  let tableTicket = 0;
  $effect(() => {
    if (!previewTools.includes(tool) || !previewFile || busy) {
      if (!previewFile || !previewTools.includes(tool)) { tablePreview = null; tablePreviewError = ""; }
      return;
    }
    const id = previewFile.id;
    const o: Record<string, unknown> = readsSettings.includes(tool) ? readOptions({}) : {};
    if (previewSheet) o.sheet = previewSheet;
    const ticket = ++tableTicket;
    const timer = setTimeout(() => {
      void invoke<TablePreview>("preview_table", { id, options: o })
        .then((r) => { if (ticket === tableTicket) { tablePreview = r; tablePreviewError = ""; } })
        .catch((e) => { if (ticket === tableTicket) { tablePreview = null; tablePreviewError = String(e); } });
    }, 150);
    return () => clearTimeout(timer);
  });
  // A result belongs to the settings that made it; changing them clears it.
  $effect(() => {
    void [tool, to, sheetName, inputDelim, readEncoding, outDelim, header, page, name, trim, dedupe, dropEmpty, rowsPerFile, hiddenCols, renames, edFind, edReplace, edFindCol, edWhole, edCase, edFilterOn, edFilterCol, edFilterOp, edFilterValue, edSortOn, edSortCol, edSortDesc, edFill, edFillOn, edEmptyCols, edTranspose, edProtect, edTrim, edDedupe, edDropEmpty, editDelim, combine, notes, pretty, indent, encoding, lineEndings, level, protect, base64Mode, similar, threshold, partMb, pageList, cropMm.top, cropMm.right, cropMm.bottom, cropMm.left, start, end, gain, normalize, channels, sampleRate, fadeIn, fadeOut, audioQuality, bitrate, videoSize, videoQuality, videoFps, videoBitrate, videoRotate, videoFlip, videoCrop.top, videoCrop.right, videoCrop.bottom, videoCrop.left, videoMute, frameMode, framesPerSecond, qrSize, qrLevel, pattern, find, replaceWith, letterCase, startNumber, digits, inPlace, segment, speed, removeSilence, silenceDb, silenceSeconds, aspect, aspectFit, gifWidth, gifSpeed, gifFps, gifColors, JSON.stringify(tags), picked];
    saved = null;
  });
  // Settings belong to the task they were set for. This runs before a search's
  // own settings are applied below.
  $effect(() => {
    void tool;
    untrack(() => {
      const keep = destination;
      resetSettings();
      destination = keep;
    });
  });
  // Search settings (“mp4 to m4a”, “720p”) are applied once per request.
  let appliedRequest: object | undefined;
  $effect(() => {
    if (!request || request === appliedRequest || !current) return;
    appliedRequest = request;
    if (request.format && targets.includes(request.format)) { to = request.format; toTouched = true; }
    if (request.preset) {
      preset = request.preset;
      if (["2160p", "1080p", "720p", "480p"].includes(request.preset)) videoSize = request.preset;
    }
    if (typeof request.start === "number") start = String(request.start);
  });
  const writesText = ["document-convert", "document-merge", "slides-convert", "ebook-convert", "sheet-convert", "data-convert"];
  const textTarget = $derived(to === "txt" || to === "md");
  /** Formats the engine writes either readable or compact; only JSON takes an indent. */
  const layoutFormats = $derived(tool === "data-format" ? files.map((f) => f.report.format) : [to]);
  const hasLayout = $derived(layoutFormats.some((f) => ["json", "toml", "xml"].includes(f)));
  const hasIndent = $derived(layoutFormats.includes("json"));
  /** TAR is a plain container with nothing to compress. */
  const compresses = $derived(to !== "tar");
  const startSeconds = $derived(parseTime(start));
  const endSeconds = $derived(parseTime(end));
  const multi = $derived(files.length > 1);
  const manyIntoOne = $derived(
    ["document-merge", "sheet-merge", "csv-merge", "audio-merge", "video-merge", "archive-create"].includes(tool) ||
      (combine && multi && ["document-convert", "slides-convert", "ebook-convert", "audio-convert"].includes(tool)),
  );
  const problem = $derived.by(() => {
    if (!current) return "Choose a tool.";
    if (!files.length && !(tool === "qr-create" && qrText.trim())) return "Choose files to start.";
    if (["csv-merge", "sheet-merge", "document-merge", "audio-merge", "video-merge", "file-join"].includes(tool) && files.length < 2)
      return "Add at least two files to combine.";
    if (tool === "duplicates" && files.length < 2) return "Add at least two files, or a folder, to look for duplicates.";
    if (tool === "file-compare" && files.length !== 2) return "Choose exactly two files to compare.";
    if (tool === "file-split" && files.length !== 1) return "Choose one file to split.";
    if (tool === "file-split" && (!Number.isFinite(partMb) || partMb <= 0)) return "Choose a part size.";
    if (tool === "batch-rename" && renameProblem) return renameProblem;
    if (tool === "sheet-edit" && files.length === 1 && (tablePreview?.sheets.length ?? 0) > 1 && !sheetName)
      return "Choose the sheet to edit.";
    if (tool === "sheet-edit" && editColumns.length && hiddenCols.length >= editColumns.length) return "Keep at least one column.";
    if (lockable && protect && !password) return "Enter a password, or turn protection off.";
    if (lockable && protect && password !== confirmPassword) return "The passwords don’t match.";
    if (startSeconds === "invalid" || endSeconds === "invalid") return "Write times as seconds or minutes:seconds, such as 1:30.";
    if (typeof startSeconds === "number" && typeof endSeconds === "number" && endSeconds <= startSeconds)
      return "The end time must come after the start.";
    if (tool === "pdf-crop") {
      const m = Object.values(cropMm);
      if (m.some((v) => !Number.isFinite(v) || v < 0 || v > 2000)) return "Margins are 0 to 2000 millimetres.";
      if (m.every((v) => v === 0)) return "Enter a margin to trim from at least one side.";
    }
    if (tool === "csv-split" && (!Number.isFinite(rowsPerFile) || rowsPerFile < 1)) return "Choose how many rows each part holds.";
    if (destination === "folder" && !directory) return "Choose an output folder.";
    if (["video-split", "video-merge", "audio-tags"].includes(tool) && !engineReady)
      return "This needs Filewirl's media engine, which this build doesn't include.";
    if ((tool === "audio-split" || tool === "video-split") && (typeof segmentSeconds !== "number" || segmentSeconds < 1 || segmentSeconds > 36000))
      return "Write the length of each part, such as 90 or 1:30.";
    if (tool === "audio-tags" && !Object.keys(tagChanges()).length) return "Change at least one tag.";
    if (tool === "archive-extract" && listing) return "Reading the archive…";
    if (tool === "video-convert" && engineReady && to !== "gif" && videoQuality === "custom") {
      const rate = Number(videoBitrate);
      if (!Number.isFinite(rate) || rate < 100 || rate > 100000) return "Enter a bitrate from 100 to 100,000 kbps under Advanced.";
    }
    if (tool === "video-convert" && !engineReady && !systemMedia)
      return "Video tools need Filewirl's media engine, which this build doesn't include.";
    if (tool === "video-frames" && !engineReady)
      return "Saving pictures from video needs Filewirl's media engine, which this build doesn't include.";
    return "";
  });

  /**
   * Merge and clean choose their output by delimiter, not by `to`. A CSV saved
   * as CSV keeps its own delimiter, such as a semicolon.
   */
  function tableTarget(o: Record<string, unknown>) {
    if (to === "tsv") o.delimiter = "tab";
    else if (files[0]?.report.format === "tsv") o.delimiter = ",";
    delete o.to;
  }

  function options() {
    const o: Record<string, unknown> = {};
    if (tool === "qr-create") {
      o.size = qrSize;
      o.error_correction = qrLevel;
      if (!files.length) o.text = qrText.trim();
    }
    if (to && tool !== "base64") o.to = to;
    if (name.trim()) o.name = name.trim();
    switch (tool) {
      case "document-convert":
      case "slides-convert":
      case "ebook-convert":
        if (multi && combine) o.combine = true;
        if (tool === "slides-convert") o.notes = notes;
        if (to === "pdf") o.page = page;
        if (textTarget) o.line_endings = lineEndings;
        break;
      case "document-merge":
        o.notes = notes;
        if (to === "pdf") o.page = page;
        if (textTarget) o.line_endings = lineEndings;
        break;
      case "sheet-convert":
        if (to === "pdf") o.page = page;
        if (textTarget) o.line_endings = lineEndings;
        if (to === "json") o.header = header;
        if (to === "csv" && outDelim !== ",") o.delimiter = outDelim;
        if (sheetName && files.length === 1) o.sheet = sheetName;
        readOptions(o);
        break;
      case "sheet-merge":
        readOptions(o);
        break;
      case "sheet-edit":
        o.header = header;
        o.trim = edTrim;
        o.dedupe = edDedupe;
        o.drop_empty = edDropEmpty;
        if (sheetName && files.length === 1) o.sheet = sheetName;
        if ((to === "csv" || to === "tsv") && editDelim !== "keep") o.delimiter = editDelim;
        readOptions(o);
        o.edit = editOptions();
        break;
      case "data-convert":
      case "data-format":
        if (hasLayout) o.pretty = pretty;
        if (hasIndent && pretty) o.indent = indent;
        if (tool === "data-convert" && textTarget) o.line_endings = lineEndings;
        break;
      case "csv-merge":
        o.header = header;
        tableTarget(o);
        break;
      case "csv-split":
        o.header = header;
        o.rows_per_file = Math.floor(rowsPerFile);
        // Each part keeps its file's own format.
        delete o.to;
        break;
      case "csv-clean":
        o.trim = trim;
        o.dedupe = dedupe;
        o.drop_empty = dropEmpty;
        tableTarget(o);
        break;
      case "text-encoding":
        if (encoding !== "auto") o.encoding = encoding;
        o.line_endings = lineEndings;
        break;
      case "base64":
        o.to = base64Mode === "decode" ? "decoded" : "txt";
        break;
      case "archive-create":
        o.level = level;
        if (lockable && protect && password) o.password = password;
        break;
      case "archive-convert":
        o.level = level;
        if (password) o.password = password;
        break;
      case "archive-extract":
        if (password) o.password = password;
        if (picked.length) o.entries = [...picked];
        break;
      case "archive-test":
        delete o.to;
        if (password) o.password = password;
        break;
      case "audio-split":
        o.segment = segmentSeconds;
        if (["m4a", "aac", "mp3", "opus"].includes(to)) o.bitrate = audioQuality === "custom" ? bitrate : audioBitrates[audioQuality];
        break;
      case "audio-tags":
        o.tags = tagChanges();
        break;
      case "video-split":
      case "video-merge":
        if (tool === "video-split") o.segment = segmentSeconds;
        o.preset = videoSize;
        o.quality = videoQuality === "custom" ? "balanced" : videoQuality;
        if (videoMute) o.mute = true;
        if (tool === "video-merge" && videoFps !== "keep") o.fps = Number(videoFps);
        break;
      case "video-gif-edit":
        delete o.to;
        if (gifWidth !== "keep") o.size = Number(gifWidth);
        if (gifSpeed !== "1") o.speed = Number(gifSpeed);
        if (gifFps !== "keep") o.fps = Number(gifFps);
        if (gifColors !== 256) o.colors = gifColors;
        break;
      case "pdf-text":
        if (pageList.trim()) o.pages = pageList.trim();
        if (password) o.password = password;
        break;
      case "pdf-crop":
        if (pageList.trim()) o.pages = pageList.trim();
        o.margins = [cropMm.top, cropMm.right, cropMm.bottom, cropMm.left];
        break;
      case "audio-convert":
      case "audio-merge":
      case "video-audio":
        if (typeof startSeconds === "number") o.start = startSeconds;
        if (typeof endSeconds === "number") o.end = endSeconds;
        if (gain) o.gain_db = gain;
        if (normalize) o.normalize = true;
        if (channels !== "keep") o.channels = Number(channels);
        if (sampleRate !== "keep") o.sample_rate = Number(sampleRate);
        if (fadeIn) o.fade_in = fadeIn;
        if (fadeOut) o.fade_out = fadeOut;
        if (["m4a", "aac", "mp3", "opus"].includes(to)) o.bitrate = audioQuality === "custom" ? bitrate : audioBitrates[audioQuality];
        if (tool === "audio-convert" && multi && combine) o.combine = true;
        if (!manyIntoOne) {
          if (engineReady && speed !== "1") o.speed = Number(speed);
          if (removeSilence) {
            o.remove_silence = true;
            o.silence_db = silenceDb;
            o.silence_seconds = silenceSeconds;
          }
        }
        if (tool === "audio-merge") {
          delete o.start;
          delete o.end;
          delete o.fade_in;
          delete o.fade_out;
          delete o.normalize;
        }
        break;
      case "file-hashes":
        o.algorithm = to;
        delete o.to;
        break;
      case "duplicates":
        o.similar = similar;
        o.threshold = threshold;
        break;
      case "batch-rename":
        Object.assign(o, renameOptions());
        delete o.to;
        break;
      case "file-split":
        o.part_bytes = Math.round(partMb * 1024 * 1024);
        break;
      case "video-frames":
        o.preset = videoSize;
        if (typeof startSeconds === "number") o.start = startSeconds;
        if (frameMode === "many") {
          o.fps = Math.min(30, Math.max(1, Math.floor(framesPerSecond || 1)));
          if (typeof endSeconds === "number") o.end = endSeconds;
        }
        break;
      case "video-convert":
        if (engineReady) {
          o.preset = videoSize;
          if (to !== "gif") {
            // A custom bitrate sets the picture; the sound stays at high quality.
            o.quality = videoQuality === "custom" ? "high" : videoQuality;
            if (videoMute) o.mute = true;
            if (videoQuality === "custom") o.video_bitrate = Math.round(Number(videoBitrate));
          }
          if (videoFps !== "keep") o.fps = Number(videoFps);
          if (videoRotate !== "0") o.rotate = Number(videoRotate);
          if (videoFlip !== "none") o.flip = videoFlip;
          if (aspect !== "keep") { o.aspect = aspect; o.fit = aspectFit; }
          const c = [videoCrop.top, videoCrop.right, videoCrop.bottom, videoCrop.left].map((v) => Math.max(0, Math.floor(v || 0)));
          if (c.some((v) => v > 0)) o.crop = c;
        } else o.preset = preset;
        if (typeof startSeconds === "number") o.start = startSeconds;
        if (typeof endSeconds === "number") o.end = endSeconds;
        break;
    }
    return o;
  }

  /** Tags to write: edits to one file, or the filled fields for several. */
  function tagChanges() {
    return Object.fromEntries(
      Object.keys(tagNames)
        .map((k) => [k, (tags[k] ?? "").trim()] as const)
        .filter(([k, v]) => (files.length === 1 ? v !== (savedTags[k] ?? "") : v !== "")),
    );
  }
  /** Ask the engine about the one chosen file without writing anything. */
  const inspectWith = (id: string, options: Record<string, unknown>) =>
    invoke<FileSaved>("run_file_tool", { tool, ids: [id], options: { ...options, preview: true }, outputDirectoryId: null, progress: new Channel() });
  let tagTicket = 0;
  $effect(() => {
    const only = tool === "audio-tags" && files.length === 1 ? files[0].id : "";
    const ticket = ++tagTicket;
    savedTags = {};
    tags = {};
    if (!only) return;
    void untrack(() => inspectWith(only, {}))
      .then((r) => {
        if (ticket !== tagTicket) return;
        savedTags = Object.fromEntries(r.preview ?? []);
        tags = { ...savedTags };
      })
      .catch((e) => { if (ticket === tagTicket) error = String(e); });
  });
  // The contents of one archive, listed so a few files can be taken out.
  const browsable = $derived(tool === "archive-extract" && files.length === 1 && ["zip", "7z", "tar", "tar.gz", "tar.bz2", "tar.xz"].includes(files[0].report.format) ? files[0].id : "");
  let listTicket = 0;
  $effect(() => {
    const id = browsable;
    const secret = password;
    const ticket = ++listTicket;
    listProblem = "";
    listNotices = [];
    entries = [];
    picked = [];
    listing = false;
    // Running forgets the password, which must not read the archive again.
    if (!id || untrack(() => busy)) return;
    listing = true;
    const timer = setTimeout(() => {
      void inspectWith(id, secret ? { password: secret } : {})
        .then((r) => { if (ticket === listTicket) { entries = r.preview ?? []; listNotices = r.notices; listing = false; } })
        .catch((e) => { if (ticket === listTicket) { listProblem = String(e); listing = false; } });
    }, 350);
    return () => clearTimeout(timer);
  });

  const plural = (n: number, word: string) => `${n} ${word}${n === 1 ? "" : "s"}`;
  function renameOptions() {
    const o: Record<string, unknown> = { pattern, case: letterCase, start_number: Math.max(0, Math.floor(startNumber)), digits: Math.max(0, Math.min(9, Math.floor(digits))) };
    if (find) { o.find = find; o.replace = replaceWith; }
    if (inPlace) o.in_place = true;
    return o;
  }
  // The engine plans every rename, so the preview is exactly what will happen.
  let previewTicket = 0;
  $effect(() => {
    if (tool !== "batch-rename" || !files.length || busy) { renamePreview = []; renameProblem = ""; return; }
    const ticket = ++previewTicket;
    const ids = files.map((f) => f.id);
    const opts = { ...renameOptions(), preview: true };
    const timer = setTimeout(() => {
      void invoke<FileSaved>("run_file_tool", { tool, ids, options: opts, outputDirectoryId: null, progress: new Channel() })
        .then((r) => { if (ticket === previewTicket) { renamePreview = r.preview ?? []; renameProblem = ""; } })
        .catch((e) => { if (ticket === previewTicket) { renamePreview = []; renameProblem = String(e); } });
    }, 180);
    return () => clearTimeout(timer);
  });
  async function confirmRun() {
    if (tool === "batch-rename" && inPlace) {
      const ok = window.confirm(`Rename ${plural(files.length, "file")} in place? Their contents stay the same; only the names change.`);
      if (!ok) return;
    }
    await run();
  }

  // Files ---------------------------------------------------------------------------
  function accept(choice: Choice) {
    files = choice.files;
    saved = null;
    sheetName = "";
    previewSheet = "";
    previewFileId = "";
    notices = choice.rejected.map((r) => `${r.name}: ${r.message}`);
    status = files.length ? `${files.length} ${files.length === 1 ? "file" : "files"} ready.` : "";
    // Files from Home pick their own family when none is open yet.
    if (family.id !== "utilities" && files.length && !files.some((f) => familyForReport(f.report.family).id === family.id || current?.input_formats.includes(f.report.format))) {
      onfamily?.(familyForReport(files[0].report.family));
    }
  }
  async function choose(append: boolean) {
    if (busy || choosing) return;
    choosing = true;
    error = "";
    notices = [];
    status = "Reading your files…";
    try {
      accept(await invoke<Choice>("choose_documents", { append, extensions: tool === "video-gif-edit" ? ["gif"] : family.extensions }));
    } catch (e) {
      error = String(e);
      status = "";
    } finally {
      choosing = false;
    }
  }
  async function chooseFolder(append: boolean) {
    if (busy || choosing) return;
    choosing = true;
    error = "";
    notices = [];
    status = "Reading the folder…";
    try {
      accept(await invoke<Choice>("choose_document_folder", { append }));
    } catch (e) {
      error = String(e);
      status = "";
    } finally {
      choosing = false;
    }
  }
  async function remove(id: string) {
    try {
      files = await invoke<OpenFile[]>("remove_document", { id });
      saved = null;
      sheetName = "";
      previewSheet = "";
    } catch (e) {
      error = String(e);
    }
  }
  async function clearAll() {
    try {
      await invoke("clear_documents");
      files = [];
      saved = null;
      sheetName = "";
      previewSheet = "";
      toTouched = false;
      notices = [];
      status = "Selection cleared. Your files are unchanged.";
    } catch (e) {
      error = String(e);
    }
  }
  function move(id: string, by: number) {
    const from = files.findIndex((f) => f.id === id);
    const to_ = from + by;
    if (from < 0 || to_ < 0 || to_ >= files.length) return;
    const next = [...files];
    next.splice(to_, 0, ...next.splice(from, 1));
    files = next;
  }
  /** Every setting back to how the tool opens; the chosen files stay. */
  function resetSettings() {
    combine = false;
    notes = true;
    page = "a4";
    pretty = true;
    indent = 2;
    header = true;
    rowsPerFile = 1000;
    trim = true;
    dedupe = true;
    dropEmpty = true;
    encoding = "auto";
    sheetName = "";
    inputDelim = "auto";
    readEncoding = "auto";
    outDelim = ",";
    editDelim = "keep";
    edFind = "";
    edReplace = "";
    edFindCol = "";
    edWhole = false;
    edCase = false;
    edFilterOn = false;
    edFilterCol = "#1";
    edFilterOp = "equals";
    edFilterValue = "";
    edSortOn = false;
    edSortCol = "#1";
    edSortDesc = false;
    edFill = "";
    edFillOn = false;
    edEmptyCols = false;
    edTranspose = false;
    edProtect = true;
    edTrim = false;
    edDedupe = false;
    edDropEmpty = false;
    lineEndings = "lf";
    level = 6;
    protect = false;
    password = "";
    confirmPassword = "";
    base64Mode = "encode";
    start = "";
    end = "";
    gain = 0;
    normalize = false;
    channels = "keep";
    sampleRate = "keep";
    fadeIn = 0;
    fadeOut = 0;
    bitrate = 256;
    audioQuality = "high";
    advancedOpen = false;
    preset = "1080p";
    videoSize = "best";
    videoQuality = "balanced";
    videoFps = "keep";
    videoBitrate = "";
    videoRotate = "0";
    videoFlip = "none";
    videoCrop = { top: 0, right: 0, bottom: 0, left: 0 };
    videoMute = false;
    frameMode = "one";
    framesPerSecond = 1;
    similar = true;
    threshold = 6;
    pattern = "{name}";
    find = "";
    replaceWith = "";
    letterCase = "keep";
    startNumber = 1;
    digits = 2;
    inPlace = false;
    partMb = 100;
    pageList = "";
    qrSize = 1024;
    qrLevel = "medium";
    name = "";
    hiddenCols = [];
    renames = {};
    cropMm = { top: 0, right: 0, bottom: 0, left: 0 };
    segment = "";
    speed = "1";
    removeSilence = false;
    silenceDb = -45;
    silenceSeconds = 0.7;
    aspect = "keep";
    aspectFit = "crop";
    gifWidth = "keep";
    gifSpeed = "1";
    gifFps = "keep";
    gifColors = 256;
    tags = { ...savedTags };
    picked = [];
    destination = "originals";
    previewSheet = "";
    toTouched = false;
    to = targets.includes(defaults[tool]) ? defaults[tool] : (targets[0] ?? "");
  }
  /** Save a QR code from typed text: there are no originals to save beside. */
  async function saveTypedQr() {
    if (!qrText.trim() || busy) return;
    await folder();
    if (!directory) return;
    destination = "folder";
    await tick();
    await run();
  }
  async function folder() {
    try {
      directory = await invoke("choose_output_directory");
    } catch (e) {
      error = String(e);
    }
  }

  onMount(() => {
    void invoke<OpenFile[]>("file_selection").then((list) => (files = list)).catch(() => {});
    drops = new Channel<DropUpdate>();
    drops.onmessage = (update) => {
      if (update.state === "hover") dropHover = Math.max(1, update.count);
      else if (update.state === "leave") dropHover = 0;
      else if (update.state === "loading") {
        dropHover = 0;
        choosing = true;
        status = "Reading the dropped files…";
      } else if (update.state === "accepted") {
        choosing = false;
        accept(update.choice);
      } else if (update.state === "failed") {
        choosing = false;
        error = update.message;
        status = "";
      }
    };
    void invoke("subscribe_file_drop", { updates: drops }).catch(() => {});
    return () => void invoke("enable_file_drop", { enabled: false }).catch(() => {});
  });
  $effect(() => {
    const enabled = active && !busy && !choosing;
    if (!drops) return;
    void invoke("enable_file_drop", { enabled }).catch(() => {});
    if (!enabled) dropHover = 0;
  });

  // Running -------------------------------------------------------------------------
  async function run() {
    if (problem || busy || !current) return;
    busy = true;
    error = "";
    saved = null;
    completed = 0;
    total = 0;
    stage = "waiting";
    status = "Starting…";
    const progress = new Channel<{ stage: string; completed?: number; total?: number }>();
    progress.onmessage = (p) => {
      stage = p.stage;
      completed = p.completed ?? completed;
      total = p.total ?? total;
      status =
        stage === "waiting" ? "Waiting for another job…"
        : stage === "encoding" ? "Encoding…"
        : stage === "decoding" ? "Reading audio…"
        : stage === "extracting" ? "Extracting…"
        : stage === "packing" ? "Packing…"
        : "Working…";
    };
    const used = files;
    try {
      saved = await invoke<FileSaved>("run_file_tool", {
        tool,
        ids: files.map((f) => f.id),
        options: options(),
        outputDirectoryId: destination === "folder" ? directory?.id : null,
        progress,
      });
      onsaved?.({ tool, title: current.title, files: used, saved });
      // Forget an archive password once it has been used.
      password = "";
      confirmPassword = "";
      const n = saved.outputs.length;
      if (tool === "batch-rename" && inPlace) {
        // The chosen files now have new names; choose them again to continue.
        status = `Renamed ${plural(n, "file")}. Their contents are unchanged.`;
        await invoke("clear_documents").catch(() => {});
        files = [];
      } else status = `${n === 1 ? saved.outputs[0].name : `${n} results`} ready. Originals unchanged.`;
      await tick();
      savedCard?.scrollIntoView({ block: "nearest" });
    } catch (e) {
      error = String(e);
      status = "Nothing was saved. Your originals are unchanged.";
    } finally {
      busy = false;
      stage = "";
    }
  }
  async function cancel() {
    status = "Stopping at a safe point…";
    await invoke("cancel_job");
  }
  async function access(action: "open_result" | "reveal_result", id: string) {
    try {
      await invoke(action, { id });
    } catch (e) {
      error = String(e);
    }
  }
  const runLabel = $derived(
    !current ? "Run"
    : tool === "archive-extract" ? (multi ? `Extract ${files.length} archives` : picked.length ? `Extract ${plural(picked.length, "chosen item")}` : "Extract everything")
    : tool === "archive-test" ? "Check for damage"
    : tool === "audio-split" || tool === "video-split" ? "Split into parts"
    : tool === "video-merge" ? "Join videos"
    : tool === "video-gif-edit" ? "Save new GIF"
    : tool === "audio-tags" ? "Save tagged copies"
    : tool === "archive-create" ? `Create ${formatLabel(to)}`
    : tool === "office-media" ? "Extract media"
    : tool === "pdf-text" ? `Save text as ${formatLabel(to)}`
    : tool === "pdf-crop" ? "Crop PDF"
    : tool === "video-mute" ? "Remove sound"
    : manyIntoOne ? `Combine into ${formatLabel(to || "one file")}`
    : tool === "csv-split" ? "Split"
    : tool === "csv-clean" ? "Clean"
    : tool === "sheet-edit" ? "Save edited table"
    : tool === "data-format" ? (pretty || !hasLayout ? "Format" : "Minify")
    : tool === "text-encoding" ? "Convert to UTF-8"
    : tool === "base64" ? (base64Mode === "encode" ? "Encode" : "Decode")
    : tool === "batch-rename" ? (inPlace ? `Rename ${plural(files.length, "file")}` : `Copy with new names`)
    : tool === "duplicates" ? "Find duplicates"
    : tool === "file-compare" ? "Compare"
    : tool === "hash-verify" ? "Verify"
    : tool === "file-split" ? "Split"
    : tool === "qr-create" ? "Make QR codes"
    : tool === "qr-read" ? "Read QR codes"
    : tool === "file-join" ? "Join parts"
    : tool === "file-report" ? `Save report as ${formatLabel(to)}`
    : tool === "file-hashes" ? `Save ${formatLabel(to)} list`
    : to ? `Save as ${formatLabel(to)}`
    : "Run",
  );
  // Media preview ---------------------------------------------------------------
  const previewKinds = ["audio-convert", "audio-merge", "audio-split", "audio-tags", "video-audio", "video-convert", "video-split", "video-merge", "video-gif-edit", "video-frames", "video-mute"];
  let mediaId = $state("");
  const mediaFile = $derived(
    previewKinds.includes(tool)
      ? (files.find((f) => f.id === mediaId && ["audio", "video"].includes(f.report.family)) ??
          files.find((f) => ["audio", "video"].includes(f.report.family)))
      : undefined,
  );
  const mediaMode = $derived(
    tool === "video-frames" && frameMode === "one" ? "frame"
    : ["audio-convert", "video-audio", "video-convert", "video-frames"].includes(tool) ? "trim"
    : "play",
  );
  const pictureOutput = /\.(gif|png|jpe?g)$/i;
  const videoOutput = /\.(mp4|mov|m4v|3gp|mkv|webm|avi)$/i;
  const audioOutput = /\.(mp3|m4a|aac|wav|flac|ogg|opus|aiff|caf)$/i;
  /** The one saved file, when it can be played or shown. */
  const resultMedia = $derived.by(() => {
    if (!previewKinds.includes(tool) || saved?.outputs.length !== 1) return null;
    const out = saved.outputs[0];
    const picture = pictureOutput.test(out.name), video = videoOutput.test(out.name);
    return !out.directory && (picture || video || audioOutput.test(out.name)) ? { ...out, picture, video } : null;
  });
  /** Measured against the originals, never estimated. */
  const sizeChange = $derived.by(() => {
    if (!saved?.source_bytes || !["audio-convert", "audio-merge", "video-convert", "video-mute", "video-merge", "video-gif-edit"].includes(tool)) return "";
    const after = saved.outputs.reduce((s, o) => s + o.bytes, 0);
    const percent = Math.round((after / saved.source_bytes - 1) * 100);
    return `${percent === 0 ? "about the same as" : `${Math.abs(percent)}% ${percent < 0 ? "smaller" : "larger"} than`} the original ${formatBytes(saved.source_bytes)}`;
  });
  /** Tools whose outputs are named after their sources. */
  const namesItself = $derived(["audio-split", "video-split", "archive-extract"].includes(tool));
  const hasAdvanced = $derived(
    manyIntoOne || (files.length === 1 && !namesItself) ||
      (readsSettings.includes(tool) && csvLike) ||
      (tool === "sheet-edit" && (to === "csv" || to === "tsv")) ||
      tool === "text-encoding" || (textTarget && writesText.includes(tool)) ||
      (tool === "video-convert" && engineReady) ||
      ["audio-convert", "audio-merge", "video-audio", "qr-create", "batch-rename", "audio-tags", "video-merge", "video-gif-edit"].includes(tool) ||
      (tool === "audio-split" && audioQuality === "custom"),
  );
  // Text preview ------------------------------------------------------------------
  const textInputs = ["json", "xml", "yaml", "yml", "toml", "txt", "md", "markdown", "html", "csv", "tsv", "rtf", "srt", "vtt", "log"];
  const textOutput = /\.(json|xml|ya?ml|toml|txt|md|html|csv|tsv|sha1|sha256|sha512|md5)$/i;
  let textId = $state("");
  const readable = $derived(
    previewTools.includes(tool) || previewKinds.includes(tool)
      ? []
      : files.filter((f) => textInputs.includes(f.report.format)),
  );
  const textFile = $derived(readable.find((f) => f.id === textId) ?? readable[0]);
  const resultText = $derived(
    saved?.outputs.length === 1 && !saved.outputs[0].directory && textOutput.test(saved.outputs[0].name)
      ? saved.outputs[0]
      : null,
  );
  const ordered = $derived(["document-merge", "sheet-merge", "csv-merge", "audio-merge", "video-merge"].includes(tool) || (combine && multi));
  const takesFolders = $derived(family.id === "utilities" || tool === "archive-create");
</script>

{#if current}
  <section class="heading">
    <div>
      <span class="heading-icon"><OperationIcon kind={current.icon} size={36} /></span>
      <h1 tabindex="-1">{current.title}</h1>
      <p>{current.description}</p>
    </div>
    {#if files.length}<div class="selection-bar">
      <span class="selection-count">{plural(files.length, "file")} selected</span>
      <button class="text-link" onclick={clearAll} disabled={busy || choosing}>Clear</button>
      <button class="choose" onclick={() => choose(true)} disabled={busy || choosing}>+ Add files</button>
      {#if takesFolders}<button class="choose secondary" onclick={() => chooseFolder(true)} disabled={busy || choosing}>+ Add folder</button>{/if}
    </div>{/if}
  </section>
  {#if error}<div class="error" role="alert">{error}</div>{/if}
  {#each notices as notice}<div class="error" role="alert">{notice}</div>{/each}

  {#if !files.length && tool === "qr-create"}
    <section class="tool-empty pdf-start qr-start" aria-label="Make a QR code">
      <div class="empty-drop">
        <OperationIcon kind={current.icon} size={64} />
        <h2>Make a QR code</h2>
        <p>Type a link or any text. Phones scan it offline; nothing is sent anywhere.</p>
        <label class="qr-text">Text or link<textarea bind:value={qrText} rows="3" maxlength="2900" placeholder="https://example.com" disabled={busy}></textarea></label>
        <div class="qr-options">
          <label class="input-row">Save as<select bind:value={to} disabled={busy}>{#each targets as f}<option value={f}>{formatLabel(f)}</option>{/each}</select></label>
          <label class="input-row">Size<select bind:value={qrSize} disabled={busy}><option value={512}>512 px</option><option value={1024}>1024 px</option><option value={2048}>2048 px (print)</option></select></label>
          <label class="input-row">Error correction<select bind:value={qrLevel} disabled={busy}><option value="low">Low (most text)</option><option value="medium">Medium</option><option value="quartile">Quartile</option><option value="high">High (survives damage or a logo)</option></select></label>
        </div>
        <div class="empty-actions">
          <button class="choose" onclick={saveTypedQr} disabled={!qrText.trim() || busy}>{busy ? "Saving…" : "Choose a folder and save"}</button>
          <button class="choose secondary" onclick={() => choose(false)} disabled={choosing || busy}>Use a list of lines</button>
        </div>
        <small>A list makes one QR code per line, saved together in a new folder.</small>
        {#if saved}<p class="help" role="status">Saved {saved.outputs[0]?.name}. <button class="link-button" onclick={() => access("reveal_result", saved!.outputs[0].id)}>Show in folder</button></p>{/if}
      </div>
    </section>
  {:else if !files.length}
    <section class="tool-empty pdf-start" class:hovering={dropHover} aria-label="Choose files">
      <div class="empty-drop">
        <OperationIcon kind={current.icon} size={64} />
        <h2>{dropHover ? "Drop to add" : "Drop files here"}</h2>
        <p>or choose from your computer. Everything happens offline, and originals are never changed.</p>
        <div class="empty-actions">
          <button class="choose" onclick={() => choose(false)} disabled={choosing}>{choosing ? "Reading…" : "Choose files"}</button>
          {#if takesFolders}<button class="choose secondary" onclick={() => chooseFolder(false)} disabled={choosing}>Choose a folder</button>{/if}
        </div>
        <small>Opens {current.input_formats.includes("any_regular_file") ? "any file" : current.input_formats.map((f) => f.toUpperCase()).join(", ")}</small>
      </div>
    </section>
  {:else}
    <div class="pdf-tools files-tools" class:hovering={dropHover}>
      {#if dropHover}<div class="pdf-drop-veil" aria-hidden="true"><span>Drop to add {dropHover > 1 ? `${dropHover} files` : "the file"}</span></div>{/if}
      <section class="pdf-documents files-list" aria-label="Chosen files">
        <div class="section-title">Files · {files.length}</div>
        {#if ordered}<p class="help">Combined from top to bottom.</p>{/if}
        <ul>
          {#each files as file, i (file.id)}
            <li class="pdf-document file-entry">
              <span class="pdf-document-name">{file.name}</span>
              <small>{file.report.format.toUpperCase()} · {formatBytes(file.report.bytes)}</small>
              <div class="pdf-document-actions">
                {#if ordered}
                  <button aria-label={`Move ${file.name} earlier`} title="Move earlier" disabled={busy || i === 0} onclick={() => move(file.id, -1)}>↑</button>
                  <button aria-label={`Move ${file.name} later`} title="Move later" disabled={busy || i === files.length - 1} onclick={() => move(file.id, 1)}>↓</button>
                {/if}
                <button aria-label={`Remove ${file.name}`} title="Remove from this task" disabled={busy} onclick={() => remove(file.id)}>×</button>
              </div>
              {#if file.report.details.length}
                <dl class="file-facts">
                  {#each file.report.details as [label, value]}<div><dt>{label}</dt><dd>{value}</dd></div>{/each}
                </dl>
              {/if}
              {#if file.report.items.length}
                <details class="file-items">
                  <summary>{plural(file.report.items.length, "item")}</summary>
                  <ul>{#each file.report.items.slice(0, 200) as item}<li>{item}</li>{/each}</ul>
                </details>
              {/if}
            </li>
          {/each}
        </ul>
        {#if browsable}
          <div class="table-preview">
            <div class="section-title">Contents</div>
            {#if listing}<p class="help" role="status">Reading the archive…</p>
            {:else if listProblem}<p class="help" role="status">{listProblem}</p>
            {:else if entries.length}<ArchiveTree {entries} bind:picked disabled={busy} />{/if}
            {#each listNotices as n}<p class="help">{n}</p>{/each}
          </div>
        {/if}
        {#if mediaFile}
          <div class="table-preview">
            <div class="section-title">Preview</div>
            {#if files.length > 1}
              <label class="input-row">File<select value={mediaFile.id} onchange={(e) => (mediaId = e.currentTarget.value)}>{#each files as f}<option value={f.id}>{f.name}</option>{/each}</select></label>
              {#if mediaMode !== "play"}<p class="help">The times you set apply to every chosen file.</p>{/if}
            {/if}
            {#key mediaFile.id}
              <MediaPreview id={mediaFile.id} name={mediaFile.name} video={mediaFile.report.family === "video"} mode={mediaMode} bind:start bind:end {active} disabled={busy} />
            {/key}
          </div>
        {/if}
        {#if textFile}
          <div class="table-preview">
            <div class="section-title">Preview</div>
            {#if readable.length > 1}
              <label class="input-row">File<select value={textFile.id} onchange={(e) => (textId = e.currentTarget.value)}>{#each readable as f}<option value={f.id}>{f.name}</option>{/each}</select></label>
            {/if}
            <TextPreview id={textFile.id} name={textFile.name} />
          </div>
        {/if}
        {#if previewTools.includes(tool)}
          <div class="table-preview">
            <div class="section-title">Preview</div>
            {#if files.length > 1}
              <label class="input-row">File<select bind:value={previewFileId} onchange={() => (previewSheet = "")}>{#each files as f}<option value={f.id}>{f.name}</option>{/each}</select></label>
            {/if}
            {#if tablePreviewError}
              <p class="help" role="status">{tablePreviewError}</p>
            {:else if tablePreview}
              {#if tablePreview.sheets.length > 1}
                <div class="sheet-tabs" role="group" aria-label="Sheets">
                  {#each tablePreview.sheets as s}
                    <button class:on={s === tablePreview.sheet} aria-pressed={s === tablePreview.sheet} onclick={() => (previewSheet = s)}>{s}</button>
                  {/each}
                </div>
              {/if}
              <p class="help">{plural(tablePreview.total_rows, "row")} × {plural(tablePreview.total_columns, "column")}{tablePreview.delimiter ? ` · split by ${tablePreview.delimiter === "tab" ? "tab" : tablePreview.delimiter}` : ""}{tablePreview.total_rows > tablePreview.rows.length || tablePreview.total_columns > (tablePreview.rows[0]?.length ?? 0) ? ` · first ${tablePreview.rows.length} rows shown` : ""}</p>
              {#if tablePreview.rows.length}
                <!-- A scrollable table must be reachable by keyboard so it can be scrolled without a mouse. -->
                <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
                <div class="table-scroll" role="region" aria-label="First rows of the table" tabindex="0">
                  <table>
                    <tbody>
                      {#each tablePreview.rows as row, r}
                        <tr>{#each row as cell}{#if r === 0 && header && tool !== "sheet-merge"}<th scope="col">{cell}</th>{:else}<td>{cell}</td>{/if}{/each}</tr>
                      {/each}
                    </tbody>
                  </table>
                </div>
              {:else}
                <p class="help">This table has no rows.</p>
              {/if}
              {#each tablePreview.notices as n}<p class="help">{n}</p>{/each}
            {:else}
              <p class="help" role="status">Reading the table…</p>
            {/if}
          </div>
        {/if}
      </section>

      <section class="pdf-settings" aria-label="Settings">
        <div class="settings-head">
          <h2 class="inspector-title">Settings</h2>
          <button class="text-link" onclick={resetSettings} disabled={busy}>Reset</button>
        </div>
        <fieldset disabled={busy}>
          {#if targets.length && !["base64", "csv-split", "video-gif-edit", "archive-test"].includes(tool)}
            <label class="input-row">{tool === "file-hashes" ? "Checksum" : "Save as"}<select bind:value={to} onchange={() => (toTouched = true)}>{#each targets as f}<option value={f}>{formatLabel(f)}</option>{/each}</select></label>
          {/if}
          {#if (tool === "sheet-convert" || tool === "sheet-edit") && files.length === 1 && (tablePreview?.sheets.length ?? 0) > 1}
            <label class="input-row">Sheets<select bind:value={sheetName} onchange={() => (previewSheet = sheetName)}>
              <option value="">{tool === "sheet-edit" ? "Choose a sheet…" : `All sheets (${tablePreview?.sheets.length})`}</option>
              {#each tablePreview?.sheets ?? [] as s}<option value={s}>{s}</option>{/each}
            </select></label>
            {#if tool === "sheet-convert" && !sheetName && (to === "csv" || to === "tsv")}<p class="help">Each sheet is saved as its own file in a new folder.</p>{/if}
          {/if}
          {#if tool === "sheet-edit"}
            <label class="check"><input type="checkbox" bind:checked={header} /> First row names the columns</label>
            {#if editColumns.length}
              <fieldset class="edit-group"><legend>Columns</legend>
                {#each editColumns as c, i}
                  <div class="edit-col">
                    <label class="check"><input type="checkbox" checked={!hiddenCols.includes(i)} onchange={(e) => (hiddenCols = e.currentTarget.checked ? hiddenCols.filter((x) => x !== i) : [...hiddenCols, i])} /><span class="sr-only">Keep </span>{c}</label>
                    {#if !hiddenCols.includes(i)}<input aria-label={`New name for ${c}`} placeholder="Rename" bind:value={renames[i]} />{/if}
                  </div>
                {/each}
                {#if (tablePreview?.total_columns ?? 0) > editColumns.length}<p class="help">Showing the first {editColumns.length} of {tablePreview?.total_columns} columns; the others are kept.</p>{/if}
              </fieldset>
            {/if}
            <fieldset class="edit-group"><legend>Find and replace</legend>
              <label class="input-row">Find<input bind:value={edFind} /></label>
              <label class="input-row">Replace with<input bind:value={edReplace} placeholder="Nothing" /></label>
              {#if edFind}
                <label class="input-row">In<select bind:value={edFindCol}><option value="">Every column</option>{#each editColumns as c, i}<option value={`#${i + 1}`}>{c}</option>{/each}</select></label>
                <label class="check"><input type="checkbox" bind:checked={edWhole} /> Whole cell only</label>
                <label class="check"><input type="checkbox" bind:checked={edCase} /> Match capitals</label>
              {/if}
            </fieldset>
            <fieldset class="edit-group"><legend>Rows</legend>
              <label class="check"><input type="checkbox" bind:checked={edFilterOn} /> Keep only rows where…</label>
              {#if edFilterOn}
                <label class="input-row">Column<select bind:value={edFilterCol}>{#each editColumns as c, i}<option value={`#${i + 1}`}>{c}</option>{/each}</select></label>
                <label class="input-row">Condition<select bind:value={edFilterOp}>
                  <option value="equals">is</option><option value="not_equals">is not</option>
                  <option value="contains">contains</option><option value="not_contains">doesn’t contain</option>
                  <option value="starts_with">starts with</option><option value="ends_with">ends with</option>
                  <option value="greater">is greater than</option><option value="greater_or_equal">is at least</option>
                  <option value="less">is less than</option><option value="less_or_equal">is at most</option>
                  <option value="is_empty">is empty</option><option value="is_not_empty">isn’t empty</option>
                </select></label>
                {#if edFilterOp !== "is_empty" && edFilterOp !== "is_not_empty"}<label class="input-row">Value<input bind:value={edFilterValue} /></label>{/if}
              {/if}
              <label class="check"><input type="checkbox" bind:checked={edSortOn} /> Sort rows</label>
              {#if edSortOn}
                <label class="input-row">By<select bind:value={edSortCol}>{#each editColumns as c, i}<option value={`#${i + 1}`}>{c}</option>{/each}</select></label>
                <label class="check"><input type="checkbox" bind:checked={edSortDesc} /> Largest or last first</label>
              {/if}
            </fieldset>
            <fieldset class="edit-group"><legend>Tidy up</legend>
              <label class="check"><input type="checkbox" bind:checked={edTrim} /> Trim spaces around values</label>
              <label class="check"><input type="checkbox" bind:checked={edDropEmpty} /> Remove empty rows</label>
              <label class="check"><input type="checkbox" bind:checked={edDedupe} /> Remove duplicate rows</label>
              <label class="check"><input type="checkbox" bind:checked={edEmptyCols} /> Remove empty columns</label>
              <label class="check"><input type="checkbox" bind:checked={edFillOn} /> Fill empty cells with…</label>
              {#if edFillOn}<label class="input-row">Fill with<input bind:value={edFill} /></label>{/if}
              <label class="check"><input type="checkbox" bind:checked={edTranspose} /> Swap rows and columns</label>
            </fieldset>
            {#if to === "csv" || to === "tsv"}
              <label class="check"><input type="checkbox" bind:checked={edProtect} /> Protect against formulas</label>
              <p class="help">Cells starting with = or @ get an apostrophe so Excel and Numbers show them as text instead of running them. Turn off only for data you trust. Values are saved exactly as written (1.50 stays 1.50). The preview shows the table before editing.</p>
            {:else}
              <p class="help">Values are saved as written; numbers and dates are recognised only when you save as Excel. The preview shows the table before editing.</p>
            {/if}
          {/if}
          {#if ["document-convert", "slides-convert", "ebook-convert", "audio-convert"].includes(tool) && multi}
            <label class="check"><input type="checkbox" bind:checked={combine} /> Combine into one file</label>
          {/if}
          {#if tool === "slides-convert" || tool === "document-merge"}
            <label class="check"><input type="checkbox" bind:checked={notes} /> Include speaker notes</label>
          {/if}
          {#if to === "pdf"}
            <label class="input-row">Page size<select bind:value={page}><option value="a4">A4</option><option value="letter">US Letter</option></select></label>
          {/if}
          {#if (tool === "data-convert" || tool === "data-format") && hasLayout}
            <div class="segmented" role="radiogroup" aria-label="Layout">
              <label><input type="radio" name="data-pretty" value={true} bind:group={pretty} />Readable</label>
              <label><input type="radio" name="data-pretty" value={false} bind:group={pretty} />Compact</label>
            </div>
          {/if}
          {#if ["csv-merge", "csv-split"].includes(tool) || (tool === "sheet-convert" && to === "json")}
            <label class="check"><input type="checkbox" bind:checked={header} /> First row names the columns</label>
          {/if}
          {#if tool === "csv-split"}
            <label class="input-row">Rows per file<input type="number" min="1" max="100000000" step="1" bind:value={rowsPerFile} /></label>
          {/if}
          {#if tool === "csv-clean"}
            <label class="check"><input type="checkbox" bind:checked={trim} /> Trim spaces around values</label>
            <label class="check"><input type="checkbox" bind:checked={dropEmpty} /> Remove empty rows</label>
            <label class="check"><input type="checkbox" bind:checked={dedupe} /> Remove duplicate rows</label>
          {/if}
          {#if tool === "text-encoding"}
            <label class="input-row">Original encoding<select bind:value={encoding}>
              <option value="auto">Detect automatically</option>
              <option value="windows-1252">Windows (Western)</option>
              <option value="iso-8859-1">Latin-1</option>
              <option value="utf-16le">UTF-16</option>
              <option value="shift_jis">Shift JIS</option>
              <option value="gbk">GBK</option>
              <option value="big5">Big5</option>
              <option value="euc-kr">EUC-KR</option>
              <option value="windows-1251">Windows (Cyrillic)</option>
            </select></label>
          {/if}
          {#if tool === "base64"}
            <div class="segmented" role="radiogroup" aria-label="Direction">
              <label><input type="radio" name="b64" value="encode" bind:group={base64Mode} />Encode</label>
              <label><input type="radio" name="b64" value="decode" bind:group={base64Mode} />Decode</label>
            </div>
            <p class="help">{base64Mode === "encode" ? "Saves each file as Base64 text." : "Turns Base64 text back into a file; its type is detected."}</p>
          {/if}
          {#if (tool === "archive-create" || tool === "archive-convert") && compresses}
            <label class="input-row">Compression<select bind:value={level}><option value={0}>None (fastest)</option><option value={3}>Fast</option><option value={6}>Balanced</option><option value={9}>Smallest</option></select></label>
          {/if}
          {#if lockable}
            <label class="check"><input type="checkbox" bind:checked={protect} />Protect with a password</label>
            {#if protect}
              <label class="input-row">Password<input type="password" autocomplete="new-password" bind:value={password} /></label>
              <label class="input-row">Confirm<input type="password" autocomplete="new-password" bind:value={confirmPassword} /></label>
              <p class="help">AES-256. File contents are encrypted{to === "7z" ? ", and so are file names" : "; ZIP keeps file names readable"}. Filewirl doesn’t store the password, and it can’t be recovered.</p>
            {/if}
          {/if}
          {#if tool === "archive-extract" || tool === "archive-convert" || tool === "archive-test"}
            <label class="input-row">Password<input type="password" autocomplete="off" placeholder="Only for protected archives" bind:value={password} /></label>
          {/if}
          {#if tool === "archive-extract"}
            <p class="help">Each archive opens into a new folder beside it. Links and paths that would leave the folder are skipped. RAR isn’t supported.</p>
          {/if}
          {#if tool === "archive-convert"}
            <p class="help">The new archive isn’t password-protected.</p>
          {/if}
          {#if tool === "archive-test"}
            <p class="help">Reads every file without unpacking it, and saves a short text report. The archive isn’t changed or repaired.</p>
          {/if}
          {#if tool === "audio-split" || tool === "video-split"}
            <label class="input-row">Length of each part<input bind:value={segment} placeholder={segmentDefault} inputmode="decimal" /></label>
            <p class="help">Seconds or minutes:seconds. The last part holds what remains, and all parts go in a new folder.{tool === "video-split" ? " The video is re-encoded so cuts fall exactly on time." : ""}</p>
          {/if}
          {#if tool === "video-split" || tool === "video-merge"}
            <label class="input-row">Quality<select bind:value={videoQuality}>
              <option value="smaller">Smaller file</option>
              <option value="balanced">Balanced</option>
              <option value="high">High quality</option>
            </select></label>
            <label class="check-row"><input type="checkbox" bind:checked={videoMute} /> Remove sound</label>
            <label class="input-row">Resolution<select bind:value={videoSize}>
              <option value="best">{tool === "video-merge" ? "Same as the first video" : "Keep original"}</option>
              {#each ["2160p", "1080p", "720p", "480p"] as size}<option value={size}>Up to {size === "2160p" ? "4K" : size}</option>{/each}
            </select></label>
            {#if tool === "video-merge"}<p class="help">Videos are fitted into the first one’s shape, with black bars where they differ.</p>{/if}
          {/if}
          {#if tool === "video-gif-edit"}
            <label class="input-row">Width<select bind:value={gifWidth}>
              <option value="keep">Keep original</option>
              {#each [800, 640, 480, 320, 240] as w}<option value={String(w)}>Up to {w} px</option>{/each}
            </select></label>
            <label class="input-row">Speed<select bind:value={gifSpeed}>
              {#each ["0.5", "0.75", "1", "1.5", "2", "3"] as x}<option value={x}>{x === "1" ? "Unchanged" : `${x}×`}</option>{/each}
            </select></label>
          {/if}
          {#if tool === "audio-tags"}
            {#each mainTags as key}<label class="input-row">{tagNames[key]}<input bind:value={tags[key]} placeholder={multi ? "Keep" : ""} /></label>{/each}
            <p class="help">{multi ? "Filled fields are set on every file; empty ones are left as they are." : "Empty a field to remove that tag."} Copies are saved and the sound isn’t re-encoded.</p>
          {/if}
          {#if tool === "audio-convert" || tool === "video-audio" || tool === "video-convert"}
            <div class="files-times">
              <label class="input-row">Start<input placeholder="0:00" bind:value={start} inputmode="decimal" /></label>
              <label class="input-row">End<input placeholder="End" bind:value={end} inputmode="decimal" /></label>
            </div>
          {/if}
          {#if tool === "video-convert" && engineReady}
            {#if to !== "gif"}
              <label class="input-row">Quality<select bind:value={videoQuality} onchange={() => { if (videoQuality === "custom") advancedOpen = true; }}>
                <option value="smaller">Smaller file</option>
                <option value="balanced">Balanced</option>
                <option value="high">High quality</option>
                <option value="custom">Custom bitrate</option>
              </select></label>
              <label class="check-row"><input type="checkbox" bind:checked={videoMute} /> Remove sound</label>
            {:else}
              <p class="help">GIFs are saved up to 480p at 12 frames per second unless you change it under Advanced.</p>
            {/if}
            <label class="input-row">Resolution<select bind:value={videoSize}>
              <option value="best">{to === "gif" ? "Up to 480p" : "Keep original"}</option>
              {#each ["2160p", "1080p", "720p", "480p"] as size}<option value={size}>Up to {size === "2160p" ? "4K" : size}</option>{/each}
            </select></label>
            <p class="help">Sizes are limits: a video is never enlarged.</p>
          {/if}
          {#if tool === "video-frames"}
            <label class="input-row">Save<select bind:value={frameMode}>
              <option value="one">One picture</option>
              <option value="many">A series of pictures</option>
            </select></label>
            <div class="files-times">
              <label class="input-row">{frameMode === "one" ? "At" : "From"}<input placeholder="0:00" bind:value={start} inputmode="decimal" /></label>
              {#if frameMode === "many"}<label class="input-row">To<input placeholder="End" bind:value={end} inputmode="decimal" /></label>{/if}
            </div>
            {#if frameMode === "many"}<label class="input-row">Pictures per second<input type="number" min="1" max="30" bind:value={framesPerSecond} /></label>{/if}
            <label class="input-row">Size<select bind:value={videoSize}>
              <option value="best">Keep original</option>
              {#each ["1080p", "720p", "480p"] as size}<option value={size}>Up to {size}</option>{/each}
            </select></label>
          {/if}
          {#if tool === "video-convert" && !engineReady}
            <label class="input-row">Quality<select bind:value={preset}>
              <option value="2160p">4K (H.264)</option>
              <option value="1080p">1080p (H.264)</option>
              <option value="720p">720p (H.264)</option>
              <option value="540p">540p (H.264)</option>
              <option value="480p">480p (H.264)</option>
              <option value="hevc-1080p">1080p HEVC (smaller)</option>
              <option value="hevc-2160p">4K HEVC (smaller)</option>
              <option value="hevc-best">Best HEVC</option>
              <option value="best">Best quality</option>
              <option value="medium">Medium quality</option>
              <option value="small">Smallest file</option>
              {#if to === "mov"}<option value="prores">ProRes 422</option>{/if}
            </select></label>
            <p class="help">Sizes are limits: a video is never enlarged.</p>
          {/if}
          {#if tool === "audio-convert" || tool === "audio-merge" || tool === "audio-split" || tool === "video-audio"}
            {#if ["m4a", "aac", "mp3", "opus"].includes(to)}
              <label class="input-row">Quality<select bind:value={audioQuality} onchange={() => { if (audioQuality === "custom") advancedOpen = true; }}>
                <option value="smaller">Smaller file (128 kbps)</option>
                <option value="balanced">Balanced (192 kbps)</option>
                <option value="high">High quality (256 kbps)</option>
                <option value="custom">Custom</option>
              </select></label>
            {/if}
            {#if !audioOutputs.includes("mp3")}<p class="help">MP3 and Opus need Filewirl’s media engine, which this build doesn’t include.</p>{/if}
          {/if}
          {#if tool === "file-hashes" || tool === "hash-verify"}
            <p class="help">{tool === "file-hashes" ? "Saves a list that shasum, sha256sum and Filewirl can check later. SHA-256 is the safest choice; MD5 and SHA-1 only match older lists." : "Choose a .sha256, .md5 or SHA256SUMS list. The files it names are checked in the same folder."}</p>
          {/if}
          {#if tool === "duplicates"}
            <label class="check"><input type="checkbox" bind:checked={similar} /> Also find pictures that look alike</label>
            {#if similar}<label class="input-row">Likeness<select bind:value={threshold}><option value={2}>Nearly identical</option><option value={6}>Very similar</option><option value={10}>Similar</option></select></label>{/if}
            <p class="help">Saves a list of duplicate groups. Nothing is deleted or moved.</p>
          {/if}
          {#if tool === "file-compare"}
            <p class="help">Checks every byte. Text files also get a line-by-line list of changes.</p>
          {/if}
          {#if tool === "file-split"}
            <label class="input-row">Part size<select bind:value={partMb}><option value={10}>10 MB</option><option value={25}>25 MB (email)</option><option value={100}>100 MB</option><option value={650}>650 MB (CD)</option><option value={2000}>2 GB</option><option value={4000}>4 GB (FAT32)</option></select></label>
          {/if}
          {#if tool === "qr-create"}
            <label class="input-row">Size<select bind:value={qrSize}><option value={512}>512 px</option><option value={1024}>1024 px</option><option value={2048}>2048 px (print)</option></select></label>
            <p class="help">Each non-empty line becomes its own QR code. Wi-Fi codes are named after the network, never the password.</p>
          {/if}
          {#if tool === "pdf-text"}
            <label class="input-row">Pages<input bind:value={pageList} placeholder="All pages, or 1-3, 5" spellcheck="false" inputmode="numeric" /></label>
            <label class="input-row">Password<input type="password" autocomplete="off" placeholder="Only for protected PDFs" bind:value={password} /></label>
            <p class="help">Saves the text that is stored in the PDF. Scanned pages hold pictures, not text, and are reported as empty.</p>
          {/if}
          {#if tool === "pdf-crop"}
            <div class="files-times">
              <label class="input-row">Top<input type="number" min="0" max="2000" step="1" bind:value={cropMm.top} /><span class="value">mm</span></label>
              <label class="input-row">Bottom<input type="number" min="0" max="2000" step="1" bind:value={cropMm.bottom} /><span class="value">mm</span></label>
            </div>
            <div class="files-times">
              <label class="input-row">Left<input type="number" min="0" max="2000" step="1" bind:value={cropMm.left} /><span class="value">mm</span></label>
              <label class="input-row">Right<input type="number" min="0" max="2000" step="1" bind:value={cropMm.right} /><span class="value">mm</span></label>
            </div>
            <label class="input-row">Pages<input bind:value={pageList} placeholder="All pages, or 1-3, 5" spellcheck="false" inputmode="numeric" /></label>
            <p class="help">Margins are measured on the page as you see it. Cropping hides the trimmed edges but doesn’t delete what’s in them, so don’t use it to remove private content. Protected PDFs need unlocking first.</p>
          {/if}
          {#if tool === "video-mute"}
            <p class="help">Saves a silent copy beside the original. The picture isn’t re-encoded, so quality is unchanged and it’s quick. Works on MP4, MOV, M4V and 3GP on every computer; the sound is removed from the file, not just switched off.</p>
          {/if}
          {#if tool === "qr-read"}
            <p class="help">Finds every QR code in each picture and saves the text. Works best with sharp, straight shots.</p>
          {/if}
          {#if tool === "file-join"}
            <p class="help">Choose every numbered part (.001, .002…). If Split's .sha256 list is beside them, the result is checked against it.</p>
          {/if}
          {#if tool === "batch-rename"}
            <label class="input-row">Pattern<input bind:value={pattern} spellcheck="false" aria-describedby="rename-tokens" /></label>
            <p class="help" id="rename-tokens">Use {"{name}"}, {"{n}"} for a number, {"{date}"} for the modified date and {"{folder}"}.</p>
            <div class="files-times">
              <label class="input-row">Find<input bind:value={find} spellcheck="false" /></label>
              <label class="input-row">Replace with<input bind:value={replaceWith} spellcheck="false" /></label>
            </div>
            <div class="segmented" role="radiogroup" aria-label="How to rename">
              <label><input type="radio" name="rename-mode" value={false} bind:group={inPlace} />Make renamed copies</label>
              <label><input type="radio" name="rename-mode" value={true} bind:group={inPlace} />Rename originals</label>
            </div>
            {#if renamePreview.length}
              <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
              <div class="rename-preview" role="region" aria-label="Preview of new names" tabindex="0">
                <table>
                  <thead><tr><th scope="col">Now</th><th scope="col">Becomes</th></tr></thead>
                  <tbody>{#each renamePreview.slice(0, 200) as [before, after]}<tr class:same={before === after}><td>{before}</td><td>{after}</td></tr>{/each}</tbody>
                </table>
                {#if renamePreview.length > 200}<p class="help">And {renamePreview.length - 200} more.</p>{/if}
              </div>
            {/if}
          {/if}
          {#if !(tool === "batch-rename" && inPlace)}
          <label class="input-row">Save to<select bind:value={destination}><option value="originals">Beside the original</option><option value="folder">A folder you choose</option></select></label>
          {#if destination === "folder"}<button class="crop-reset" onclick={folder}>{directory ? `Change ${directory.name}` : "Choose output folder"}</button>{/if}
          {/if}
          {#if hasAdvanced}
            <details class="edit-disclosure" bind:open={advancedOpen}>
              <summary>Advanced</summary>
          {#if readsSettings.includes(tool) && csvLike}
            <label class="input-row">Columns split by<select bind:value={inputDelim}>
              <option value="auto">Automatic{tablePreview?.delimiter ? ` (${tablePreview.delimiter === "tab" ? "tab" : tablePreview.delimiter})` : ""}</option>
              <option value=",">Comma ,</option><option value=";">Semicolon ;</option><option value="tab">Tab</option><option value="|">Pipe |</option>
            </select></label>
            <label class="input-row">Text encoding<select bind:value={readEncoding}>
              <option value="auto">Automatic</option>
              <option value="utf-8">UTF-8</option>
              <option value="windows-1252">Windows (Western)</option>
              <option value="iso-8859-1">Latin-1</option>
              <option value="utf-16le">UTF-16</option>
              <option value="shift_jis">Shift JIS</option>
              <option value="gbk">GBK</option>
              <option value="big5">Big5</option>
              <option value="euc-kr">EUC-KR</option>
              <option value="windows-1251">Windows (Cyrillic)</option>
            </select></label>
          {/if}
            {#if tool === "sheet-edit" && (to === "csv" || to === "tsv")}
              <label class="input-row">Separate with<select bind:value={editDelim}><option value="keep">Same as the original</option><option value=",">Comma ,</option><option value=";">Semicolon ;</option><option value="tab">Tab</option><option value="|">Pipe |</option></select></label>
            {/if}
          {#if tool === "sheet-convert" && to === "csv"}
            <label class="input-row">Separate with<select bind:value={outDelim}><option value=",">Comma ,</option><option value=";">Semicolon ;</option><option value="|">Pipe |</option></select></label>
          {/if}
          {#if (tool === "data-convert" || tool === "data-format") && hasLayout}
            {#if pretty && hasIndent}<label class="input-row">Indent<select bind:value={indent}>{#each [2, 4, 8] as n}<option value={n}>{n} spaces</option>{/each}</select></label>{/if}
          {/if}
          {#if tool === "text-encoding" || (textTarget && writesText.includes(tool))}
            <label class="input-row">Line endings<select bind:value={lineEndings}><option value="lf">macOS and Linux (LF)</option><option value="crlf">Windows (CRLF)</option>{#if tool === "text-encoding"}<option value="keep">Keep</option>{/if}</select></label>
          {/if}
          {#if (tool === "video-convert" && engineReady) || tool === "video-merge"}
              <label class="input-row">Frame rate<select bind:value={videoFps}>
                <option value="keep">{to === "gif" ? "12 per second" : tool === "video-merge" ? "Same as the first video" : "Keep original"}</option>
                {#each [10, 15, 24, 30, 60] as rate}<option value={String(rate)}>{rate} per second</option>{/each}
              </select></label>
          {/if}
          {#if tool === "video-convert" && engineReady}
              {#if to !== "gif"}
                {#if videoQuality === "custom"}<label class="input-row">Bitrate (kbps)<input bind:value={videoBitrate} inputmode="numeric" placeholder="Such as 4000" /></label>{/if}
                <p class="help">The codec follows the format you save as. The result lists the codecs that were written.</p>
              {/if}
              <label class="input-row">Aspect ratio<select bind:value={aspect}>
                <option value="keep">Keep original</option>
                {#each ["16:9", "9:16", "1:1", "4:3", "4:5", "21:9"] as shape}<option value={shape}>{shape}</option>{/each}
              </select></label>
              {#if aspect !== "keep"}
                <label class="input-row">Fit by<select bind:value={aspectFit}><option value="crop">Cropping the edges</option><option value="pad">Adding black bars</option></select></label>
              {/if}
              <label class="input-row">Rotate<select bind:value={videoRotate}>
                <option value="0">No</option><option value="90">90° right</option><option value="180">180°</option><option value="270">90° left</option>
              </select></label>
              <label class="input-row">Flip<select bind:value={videoFlip}>
                <option value="none">No</option><option value="horizontal">Left to right</option><option value="vertical">Top to bottom</option>
              </select></label>
              <p class="help">Crop, in pixels from each edge</p>
              <div class="files-times">
                <label class="input-row">Top<input type="number" min="0" bind:value={videoCrop.top} /></label>
                <label class="input-row">Bottom<input type="number" min="0" bind:value={videoCrop.bottom} /></label>
                <label class="input-row">Left<input type="number" min="0" bind:value={videoCrop.left} /></label>
                <label class="input-row">Right<input type="number" min="0" bind:value={videoCrop.right} /></label>
              </div>
          {/if}
          {#if tool === "video-gif-edit"}
            <label class="input-row">Frame rate<select bind:value={gifFps}>
              <option value="keep">Keep original</option>
              {#each [5, 10, 15, 24] as rate}<option value={String(rate)}>At most {rate} per second</option>{/each}
            </select></label>
            <label class="input-row">Colours<select bind:value={gifColors}>{#each [256, 128, 64, 32] as n}<option value={n}>{n}</option>{/each}</select></label>
          {/if}
          {#if tool === "audio-tags"}
            {#each moreTags as key}<label class="input-row">{tagNames[key]}<input bind:value={tags[key]} placeholder={multi ? "Keep" : ""} /></label>{/each}
          {/if}
          {#if tool === "audio-split" && audioQuality === "custom" && ["m4a", "aac", "mp3", "opus"].includes(to)}
            <label class="input-row">Bitrate<select bind:value={bitrate}>{#each [64, 96, 128, 160, 192, 256, 320] as b}<option value={b}>{b} kbps</option>{/each}</select></label>
          {/if}
          {#if (tool === "audio-convert" || tool === "video-audio") && !manyIntoOne}
            {#if engineReady}
              <label class="input-row">Speed<select bind:value={speed}>
                {#each ["0.5", "0.75", "1", "1.25", "1.5", "2", "3"] as x}<option value={x}>{x === "1" ? "Unchanged" : `${x}×, same pitch`}</option>{/each}
              </select></label>
            {/if}
            <label class="check"><input type="checkbox" bind:checked={removeSilence} /> Shorten silences</label>
            {#if removeSilence}
              <label class="input-row">Silence is below<select bind:value={silenceDb}><option value={-60}>-60 dB (near silent)</option><option value={-45}>-45 dB (quiet room)</option><option value={-30}>-30 dB (noisy room)</option></select></label>
              <label class="input-row">Pauses longer than<select bind:value={silenceSeconds}>{#each [0.3, 0.7, 1.5, 3] as n}<option value={n}>{n} s</option>{/each}</select></label>
            {/if}
          {/if}
          {#if tool === "audio-convert" || tool === "audio-merge" || tool === "video-audio"}
            {#if ["m4a", "aac", "mp3", "opus"].includes(to)}
              {#if audioQuality === "custom"}
                                  <label class="input-row">Bitrate<select bind:value={bitrate}>{#each [64, 96, 128, 160, 192, 256, 320] as b}<option value={b}>{b} kbps</option>{/each}</select></label>
              {/if}
            {/if}
              {#if tool !== "audio-merge"}
                <label class="check"><input type="checkbox" bind:checked={normalize} /> Normalise loudest peak to -1 dB</label>
              {/if}
              <label class="input-row">Volume<input type="range" min="-30" max="20" step="1" bind:value={gain} disabled={normalize} /><span class="value">{gain > 0 ? "+" : ""}{gain} dB</span></label>
              <label class="input-row">Channels<select bind:value={channels}><option value="keep">Keep</option><option value="1">Mono</option><option value="2">Stereo</option></select></label>
              <label class="input-row">Sample rate<select bind:value={sampleRate}><option value="keep">Keep</option><option value="22050">22.05 kHz</option><option value="44100">44.1 kHz</option><option value="48000">48 kHz</option><option value="96000">96 kHz</option></select></label>
              {#if tool !== "audio-merge"}
                <label class="input-row">Fade in<input type="number" min="0" max="600" step="0.5" bind:value={fadeIn} /><span class="value">s</span></label>
                <label class="input-row">Fade out<input type="number" min="0" max="600" step="0.5" bind:value={fadeOut} /><span class="value">s</span></label>
              {/if}
          {/if}
          {#if tool === "qr-create"}
            <label class="input-row">Error correction<select bind:value={qrLevel}><option value="low">Low (most text)</option><option value="medium">Medium</option><option value="quartile">Quartile</option><option value="high">High</option></select></label>
          {/if}
          {#if tool === "batch-rename"}
              <label class="input-row">Start at<input type="number" min="0" max="999999" step="1" bind:value={startNumber} /></label>
              <label class="input-row">Digits<select bind:value={digits}>{#each [0, 2, 3, 4] as d}<option value={d}>{d === 0 ? "As needed" : `${d} (${"0".repeat(d - 1)}1)`}</option>{/each}</select></label>
              <label class="input-row">Letter case<select bind:value={letterCase}><option value="keep">Keep</option><option value="lower">lower case</option><option value="upper">UPPER CASE</option><option value="title">Title Case</option></select></label>
          {/if}
          {#if manyIntoOne || (files.length === 1 && !namesItself)}
              <label class="input-row">File name<input bind:value={name} placeholder="Automatic" maxlength="200" /></label>
          {/if}
            </details>
          {/if}
        </fieldset>
        <div class="run-bar">
          {#if problem && files.length}<p class="help pdf-problem">{problem}</p>{/if}
          <button class="run" disabled={!!problem || busy} onclick={confirmRun}>{busy ? "Working…" : runLabel}</button>
          {#if busy}<button class="cancel" onclick={cancel}>Cancel</button>{/if}
          {#if busy && total > 1}<progress value={completed} max={total} aria-label="Progress"></progress>{#if stage === "encoding" && previewKinds.includes(tool) && total === 1000}<span class="help">{Math.floor(completed / 10)}%</span>{/if}{/if}
        </div>
        {#if saved}
          <div class="pdf-saved" bind:this={savedCard}>
            <strong>{saved.outputs.length === 1 ? saved.outputs[0].name : `${saved.outputs.length} results`}</strong>
            <p>{formatBytes(saved.outputs.reduce((s, o) => s + o.bytes, 0))}{saved.outputs.some((o) => o.directory) ? " · folder" : ""}{sizeChange ? ` · ${sizeChange}` : ""}</p>
            {#if resultMedia}
              {#key resultMedia.id}
                <MediaPreview id={resultMedia.id} name={resultMedia.name} video={resultMedia.video} picture={resultMedia.picture} mode="result" {active} />
              {/key}
            {/if}
            {#if resultText}<TextPreview id={resultText.id} name={resultText.name} />{/if}
            {#each saved.notices as notice}<p class="help">{notice}</p>{/each}
            {#if saved.preview?.length && (tool === "duplicates" || tool === "archive-test")}
              <ul class="files-results duplicates-list">{#each saved.preview.slice(0, 100) as [file, note]}<li><span>{file}</span><small>{note}</small></li>{/each}</ul>
            {/if}
            {#if saved.outputs.length === 1}
              <button onclick={() => access("open_result", saved!.outputs[0].id)}>{saved.outputs[0].directory ? "Open folder" : "Open"}</button>
              <button onclick={() => access("reveal_result", saved!.outputs[0].id)}>Show in folder</button>
            {:else}
              <ul class="files-results">
                {#each saved.outputs.slice(0, 50) as output (output.id)}
                  <li><span>{output.name}</span><button onclick={() => access("open_result", output.id)}>Open</button><button onclick={() => access("reveal_result", output.id)}>Show</button></li>
                {/each}
              </ul>
            {/if}
          </div>
        {/if}
      </section>
    </div>
  {/if}
{/if}
<p class="pdf-status" role="status" aria-live="polite">{status}</p>
