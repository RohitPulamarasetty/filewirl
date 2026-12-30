<script lang="ts">
  import { MAX_SIDE } from "./limits";
  import ToolWorkspace from "./workspace/ToolWorkspace.svelte";
  import ToolHeader from "./workspace/ToolHeader.svelte";
  import type { SelectedItem } from "./SelectionBar.svelte";
  import FileTray from "./workspace/FileTray.svelte";
  import PreviewStage from "./workspace/PreviewStage.svelte";
  import SettingsPanel from "./workspace/SettingsPanel.svelte";
  import ResultView from "./workspace/ResultView.svelte";
  import { intoView } from "./intoView";
  import { outputDefault, startDestination } from "./outputDefault.svelte";
  import SliderField from "./SliderField.svelte";
  import Toggle from "./controls/Toggle.svelte";
  import Segmented from "./controls/Segmented.svelte";
  import PresetCards from "./controls/PresetCards.svelte";
  import Stepper from "./controls/Stepper.svelte";
  import SizeField from "./controls/SizeField.svelte";
  import TextField from "./controls/TextField.svelte";
  import AspectPicker from "./controls/AspectPicker.svelte";
  import Advanced from "./controls/Advanced.svelte";
  import DropStart from "./DropStart.svelte";
  import { ended, explain } from "./errors";
  import { ask } from "./dialog.svelte";
  import ChoiceSelect from "./ChoiceSelect.svelte";
  import { invoke, Channel } from "@tauri-apps/api/core";
  import { onMount, tick, untrack } from "svelte";
  import OperationIcon from "./OperationIcon.svelte";
  import MediaPreview from "./MediaPreview.svelte";
  import SheetGrid from "./SheetGrid.svelte";
  import { type TablePreview, type TableView } from "./sheetGrid";
  import TextPreview from "./TextPreview.svelte";
  import PicturePreview from "./PicturePreview.svelte";
  import PreviewProblem from "./PreviewProblem.svelte";
  import { requestPreview } from "./previewClient";
  import { ToolMemory } from "./toolMemory";
  import DiffView from "./DiffView.svelte";
  import DuplicateGroups from "./DuplicateGroups.svelte";
  import DocumentPreview from "./DocumentPreview.svelte";
  import CropFrame, { type Edges } from "./CropFrame.svelte";
  import { MM, leastWhite, toEdges, toMargins, whiteMargins, type Margins } from "./pageCrop";
  import ArchiveTree from "./ArchiveTree.svelte";
  import type { ManagerItem } from "./FileManager.svelte";
  import ToolActionBar from "./ToolActionBar.svelte";
  import registry from "./toolRegistry.json";
  import { formatBytes, parseRanges } from "./pdfPages";
  import { type FileFamily, clockTime, exactTime, extensionsFor, familyForReport, formatLabel, parseTime } from "./files";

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
    groups?: { identical: boolean; files: number[]; folders?: string[] }[];
    /** Files of a batch that could not be processed; the others were. */
    failures?: { file: number; name: string; message: string }[];
    /** Stopped part way: the results listed were finished before that. */
    stopped?: boolean;
  };
  export type FileSaveRecord = { tool: string; title: string; files: OpenFile[]; saved: FileSaved };

  let {
    family,
    tool: asked = $bindable(""),
    active = true,
    busy = $bindable(false),
    systemMedia = true,
    preset: request,
    onsaved,
    onfamily,
    arriving = $bindable(false),
    selection = $bindable([]),
    landing = $bindable({ problems: [], choosing: false }),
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
    /** The next files come from outside this workspace. */
    arriving?: boolean;
    /** The chosen files, so a category page can show them before a tool is picked. */
    selection?: (SelectedItem & { format: string })[];
    /** What a category page says while files are added: the chooser is open, or a file was refused. */
    landing?: { problems: string[]; choosing: boolean };
  } = $props();

  // Named again without a change, as when the same tool is picked twice, it stays the same tool.
  const tool = $derived(asked);
  type Tool = (typeof registry)[number] & { output_formats?: string[] };
  const current = $derived((registry as Tool[]).find((t) => t.id === tool));

  /** Everything chosen; each tool works only on what it can read. */
  let opened = $state<OpenFile[]>([]);
  $effect(() => {
    selection = opened.map((f) => ({ ...managerItem(f), format: f.report.format }));
  });
  const readsAll = $derived(!current || current.input_formats.includes("any_regular_file"));
  const files = $derived(opened.filter((f) => readsAll || current!.input_formats.includes(f.report.format)));
  const setAside = $derived(opened.filter((f) => !files.includes(f)));
  /** "PDF" or "DOCX, ODT, RTF": what the open tool reads. */
  const readsLabel = $derived(readsAll ? "" : current!.input_formats.map((f) => f.toUpperCase()).join(", "));
  let choosing = $state(false);
  let dropHover = $state(0);
  let error = $state("");
  let notices = $state<string[]>([]);
  let status = $state("");
  $effect(() => { if (!tool) landing = { problems: [...(error ? [error] : []), ...notices], choosing }; });
  let stage = $state("");
  let completed = $state(0);
  let total = $state(0);
  let saved = $state<FileSaved | null>(null);
  let savedCard = $state<HTMLElement | null>(null);
  let filesExpanded = $state(false);
  let drops: Channel<DropUpdate> | undefined;
  let listening = $state(false);

  // Settings ------------------------------------------------------------------------
  let to = $state("");
  let name = $state("");
  let combine = $state(false);
  let notes = $state(true);
  let page = $state<"a4" | "letter">("a4");
  // Pages per sheet.
  let sheetLayout = $state<"sheet" | "booklet">("sheet");
  let perSheet = $state(2);
  let sheetPaper = $state<"a4" | "a3" | "letter">("a4");
  let sheetGap = $state(5);
  let sheetBorder = $state(false);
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
  /** Choices about the contents of one file. They wait here until that file has been read again. */
  let bound: Partial<Left["bound"]> = {};
  let toTouched = $state(false);
  let sizeUnit = $state<string>(), partUnit = $state<string>();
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
  let videoCodec = $state<"h264" | "hevc" | "prores">("h264");
  let videoQuality = $state("balanced");
  let videoFps = $state("keep");
  let videoBitrate = $state("");
  let videoRotate = $state("0");
  let videoFlip = $state("none");
  let videoCrop = $state({ top: 0, right: 0, bottom: 0, left: 0 });
  let videoCropOn = $state(false);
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
  let numberStep = $state(1);
  let numberOrder = $state<"list" | "name" | "date">("list");
  let nameSpaces = $state<"keep" | "dash" | "underscore" | "remove">("keep");
  let dropStart = $state(0);
  let dropEnd = $state(0);
  let findAnyCase = $state(false);
  let compareSpace = $state(false);
  let compareCase = $state(false);
  let inPlace = $state(false);
  let partMb = $state(100);
  /** The largest common part size that still splits the file; about half of a smaller file. */
  const usualPart = () => {
    const mb = (files[0]?.report.bytes ?? Infinity) / 1_000_000;
    return [100, 25, 10].find((size) => size < mb) ?? Math.max(0.001, Math.ceil(mb * 500) / 1000);
  };
  let partFor = "";
  let pageList = $state("");
  let cropMm = $state({ top: 0, right: 0, bottom: 0, left: 0 });
  /** Every page of the PDF being cropped, in points. */
  let cropSizes = $state.raw<[number, number][]>([]);
  let measuring = $state(false);
  /** Pages measured for white edges; a longer PDF is measured evenly through it. */
  const MEASURED = 400;
  async function cropWhite() {
    const doc = textFile, sizes = cropSizes, secret = password;
    if (!doc || measuring || !sizes.length) return;
    const chosen = pageList.trim() ? parseRanges(pageList, sizes.length) : null;
    const all = Array.isArray(chosen) ? [...new Set(chosen.flatMap(([a, b]) => Array.from({ length: b - a + 1 }, (_, i) => a + i)))] : sizes.map((_, i) => i + 1);
    const pages = all.length <= MEASURED ? all : Array.from({ length: MEASURED }, (_, i) => all[Math.floor((i * all.length) / MEASURED)]);
    measuring = true;
    let least: Margins | null = null;
    try {
      for (let i = 0; i < pages.length; ) {
        if (textFile?.id !== doc.id || !current || tool !== "pdf-crop") return;
        status = `Measuring white edges, page ${i + 1} of ${pages.length}`;
        let drawn: { page: number; width: number; height: number; picture: string }[];
        try {
          drawn = await invoke("document_pages", { id: doc.id, pages: pages.slice(i, i + 8), maxEdge: 480, password: secret || null });
        } catch (e) {
          if (!String(e).includes("still drawing")) throw e;
          await new Promise((r) => setTimeout(r, 150));
          continue;
        }
        if (!drawn.length) throw new Error("No page was drawn.");
        least = await leastWhite(drawn.map((p) => ({ ...p, points: sizes[p.page - 1] })), least);
        i += drawn.length;
      }
      const found = least && whiteMargins(least);
      if (found && Object.values(found).some((v) => v > 0)) {
        cropMm = found;
        status = all.length > pages.length ? `White edges measured on ${pages.length} of ${all.length.toLocaleString()} pages. Check the others before saving.` : `White edges measured on ${pages.length === 1 ? "the page" : `all ${pages.length} pages`}.`;
      } else status = "These pages have no white edge in common to trim.";
    } catch {
      status = "The white edges couldn’t be measured. Set the margins by hand.";
    } finally {
      measuring = false;
    }
  }
  let qrText = $state("");
  let qrSize = $state(1024);
  let qrLevel = $state<"low" | "medium" | "quartile" | "high">("medium");
  let symbology = $state("code128");
  let barcodeText = $state(true);
  let subtitleLanguage = $state("");
  const symbologies = [
    { value: "code128", label: "Code 128 (letters and digits)" },
    { value: "code39", label: "Code 39 (capitals and digits)" },
    { value: "ean13", label: "EAN-13 (12 or 13 digits)" },
    { value: "ean8", label: "EAN-8 (7 or 8 digits)" },
    { value: "upca", label: "UPC-A (11 or 12 digits)" },
    { value: "itf", label: "ITF (even number of digits)" },
    { value: "datamatrix", label: "Data Matrix" },
    { value: "pdf417", label: "PDF417" },
  ];
  /** Codes made from typed text as well as from lists. */
  const typedCodes = $derived(tool === "qr-create" || tool === "barcode-create");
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
  let splitBy = $state<"length" | "parts" | "points">("length");
  let equalParts = $state(2);
  /** Times where a new part starts. */
  let cuts = $state<number[]>([]);
  let cutText = $state("");
  /** How long the file in the preview is; 0 until known. */
  let mediaLength = $state(0);
  const splitTool = $derived(tool === "audio-split" || tool === "video-split");
  /** Where the parts begin, drawn on the timeline. */
  const splitMarks = $derived.by((): number[] => {
    if (!splitTool || !mediaLength) return [];
    if (splitBy === "points") return cuts.filter((t) => t < mediaLength);
    if (splitBy === "parts") return Array.from({ length: Math.max(0, equalParts - 1) }, (_, i) => ((i + 1) * mediaLength) / equalParts);
    if (typeof segmentSeconds !== "number" || segmentSeconds < 1) return [];
    const count = Math.ceil((mediaLength - 0.1) / segmentSeconds) - 1;
    return count > 200 ? [] : Array.from({ length: Math.max(0, count) }, (_, i) => (i + 1) * segmentSeconds);
  });
  /** Adds a split point; false when it is too near the start, the end or another. */
  function addCut(t: number) {
    if (!(t >= 0.1) || (mediaLength && t > mediaLength - 0.1) || cuts.some((c) => Math.abs(c - t) < 0.1) || cuts.length >= 499) return false;
    cuts = [...cuts, t].sort((a, b) => a - b);
    return true;
  }
  function typeCut() {
    const t = parseTime(cutText);
    if (typeof t === "number" && addCut(t)) cutText = "";
    else status = "Write a time inside the recording, away from the other split points.";
  }
  // Loudness, metadata removal, added audio and PDF size targets.
  let loudness = $state<"off" | "-14" | "-16" | "-23" | "custom">("off");
  let loudnessCustom = $state(-18);
  let keepTitleArtist = $state(false);
  let keepCover = $state(false);
  let audioMode = $state<"replace" | "mix">("replace");
  let addedGain = $state(0);
  let originalGain = $state(0);
  let offset = $state(0);
  let loopAudio = $state(false);
  let targetKB = $state(1000);
  /** The largest size of a converted video, in megabytes. */
  let videoTargetMB = $state(25);
  let minQuality = $state(30);
  const targetBytes = $derived(Math.round(targetKB * 1000));
  const loudnessTools = ["audio-convert", "audio-merge", "video-audio"];
  const loudnessValue = $derived(loudness === "off" ? undefined : loudness === "custom" ? loudnessCustom : Number(loudness));
  let destination = $state<"originals" | "folder">(startDestination());
  let directory = $state<{ id: string; name: string } | null>(outputDefault.folder);

  /** What this installation can write; the safe minimum until it answers. */
  let audioOutputs = $state<string[]>(["wav", "flac"]);
  /** The engine has said what it can write. Until then only a guess is offered, and nothing is decided by it. */
  let knowsOutputs = $state(false);
  const askedAudio = invoke<string[]>("audio_outputs").then((list) => { if (Array.isArray(list) && list.length) audioOutputs = list; }).catch(() => {});

  /** The only bitrates M4A and AAC can have here; empty when any will do. */
  let aacLists = $state<number[][]>([]);
  void invoke<number[][]>("aac_bitrates").then((lists) => { if (Array.isArray(lists)) aacLists = lists; }).catch(() => {});
  /** In mono the list is shorter. Kept channels are mono when every file is. */
  const savesMono = $derived(
    channels === "1" || (channels === "keep" && files.length > 0 && files.every((f) => f.report.details.find(([name]) => name === "Audio")?.[1].endsWith("mono"))),
  );
  const aacBitrates = $derived(aacLists[savesMono ? 0 : 1] ?? []);

  /** Video formats the engine says it can write; null until it answers. */
  let videoOutputs = $state<string[] | null>(null);
  const askedVideo = invoke<string[]>("video_outputs").then((list) => { if (Array.isArray(list) && list.length) videoOutputs = list; }).catch(() => {});
  void Promise.all([askedAudio, askedVideo]).then(() => {
    // A media tool opened in the meantime picked from the guess: choose its usual format now.
    if (!toTouched && mediaTools.includes(tool)) to = "";
    knowsOutputs = true;
  });

  const mediaTools = ["audio-convert", "audio-merge", "audio-split", "video-convert", "video-split", "video-merge", "video-audio", "video-add-audio"];
  const videoWriters = ["video-convert", "video-split", "video-merge", "video-add-audio"];
  /** The media engine is what writes MP3, so its presence means full video tools. */
  const engineReady = $derived(audioOutputs.includes("mp3"));
  /** Formats macOS's own converter writes because the engine can't. */
  let systemVideo = $state<string[]>([]);
  void invoke<string[]>("system_video_outputs").then((list) => { if (Array.isArray(list)) systemVideo = list; }).catch(() => {});
  /** HEVC and ProRes, where an encoder on this computer can save them. */
  let videoCodecs = $state<string[]>([]);
  void invoke<string[]>("video_codecs").then((list) => { if (Array.isArray(list)) videoCodecs = list; }).catch(() => {});
  /** Whether the engine writes this format itself, so quality and size can be set.
   *  Crop, rotate and the like work either way: a Mac's converter is handed the edited picture. */
  const fullVideo = $derived(engineReady && !systemVideo.includes(to));
  /** The languages this computer can read in pictures; null until it answers, empty where it can't. */
  let ocrLanguages = $state<string[] | null>(null);
  let ocrLanguage = $state("auto");
  void invoke<string[]>("ocr_languages").then((list) => { if (Array.isArray(list)) ocrLanguages = list; }).catch(() => (ocrLanguages = []));
  const languageNames = new Intl.DisplayNames(["en"], { type: "language" });
  const languageName = (code: string) => {
    // Apple lists Vietnamese with a region that doesn't exist.
    const tag = code.replace(/^vi-VT$/, "vi");
    try { return languageNames.of(tag.replace(/_.*/, "")) + (tag.includes("_") ? ` (${tag.replace(/^[^_]*_/, "").replace(/_/g, " ")})` : ""); } catch { return tag; }
  };
  const ocrChoices = $derived([{ value: "auto", label: "Automatic" }, ...(ocrLanguages ?? []).map((l) => ({ value: l, label: languageName(l) })).sort((a, b) => a.label.localeCompare(b.label))]);
  const codecChoices = $derived([
    { value: "h264", label: "H.264", title: "Plays everywhere" },
    ...(videoCodecs.includes("hevc") ? [{ value: "hevc", label: "HEVC", title: "Smaller files for newer devices" }] : []),
    ...(videoCodecs.includes("prores") && to === "mov" ? [{ value: "prores", label: "ProRes", title: "Large files for editing" }] : []),
  ]);
  const choosesCodec = $derived(fullVideo && ["mp4", "mov", "m4v"].includes(to) && codecChoices.length > 1);
  const codec = $derived(choosesCodec && codecChoices.some((c) => c.value === videoCodec) ? videoCodec : "h264");
  const videoSizes = $derived(codec === "hevc" ? ["2160p", "1080p"] : ["2160p", "1080p", "720p", "480p"]);
  /** Whether a container holds the film's picture as it is, for the tools that copy it. The same rule as the engine's. */
  const holdsFilm = (container: string) => {
    if (container === "mkv") return true;
    const film = files.find((f) => f.report.family === "video");
    const said = (label: string) => film?.report.details.find(([name]) => name === label)?.[1].toLowerCase().split(" · ") ?? [];
    const picture = said("Video").at(-1), sound = said("Audio")[0];
    if (!picture) return true;
    if (container === "webm") return ["vp8", "vp9", "av1"].includes(picture) && (tool !== "subtitle-add" || !sound || ["opus", "vorbis"].includes(sound));
    return (container === "mov" ? ["h264", "hevc", "mpeg4", "mjpeg", "prores"] : ["h264", "hevc", "mpeg4", "vp9", "av1"]).includes(picture);
  };
  /** Formats offered for the current tool, without those this computer can't encode. */
  /** Without the engine, macOS converts only MP4, MOV and M4V, so other videos can't use its formats. */
  const systemCannotRead = $derived(
    tool === "video-convert" && !engineReady && systemVideo.length > 0 && files.some((f) => !["mp4", "mov", "m4v"].includes(f.report.format)),
  );
  const targets = $derived(
    (current?.output_formats ?? []).filter(
      (f) =>
        !(systemCannotRead && systemVideo.includes(f)) &&
        // Converting every file to the format it already has would do nothing.
        !(pureConverters.includes(tool) && files.length > 0 && files.every((file) => file.report.format === f)) &&
        // The bundled engine has no MP4 subtitle encoder, so only the containers it can write are offered.
        !(tool === "subtitle-add" && !["mkv", "webm"].includes(f)) &&
        !(["subtitle-add", "video-add-audio"].includes(tool) && !holdsFilm(f)) &&
        (!mediaTools.includes(tool) ||
          (videoWriters.includes(tool)
            ? videoOutputs
              ? videoOutputs.includes(f)
              : engineReady || ["mp4", "mov", "m4v"].includes(f)
            : audioOutputs.includes(f))),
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
    "barcode-create": "png",
    "barcode-read": "txt",
    "subtitle-convert": "srt",
    "subtitle-extract": "srt",
    "subtitle-add": "mkv",
    "pdf-text": "txt",
    "ocr": "pdf",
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
  const pureConverters = ["document-convert", "sheet-convert", "data-convert", "archive-convert", "subtitle-convert"];
  /** What a tool opens with and Reset goes back to. Where the usual format can't be written
   *  (the open-formats engine has no AAC or H.264), the most widely playable one that can. */
  function usualFormat(id: string, list: string[]) {
    const fallbacks = id.startsWith("audio") || id === "video-audio" ? ["mp3", "opus", "flac", "wav"] : id.startsWith("video") ? ["webm", "mkv"] : [];
    return [defaults[id], ...fallbacks].find((f) => f && list.includes(f)) ?? list[0] ?? "";
  }
  // Each tool opens with its own sensible format.
  $effect(() => {
    const id = tool;
    const list = targets;
    if (!list.length) {
      to = "";
      return;
    }
    if (!list.includes(to)) {
      to = usualFormat(id, list);
    }
  });
  // Pick an actual conversion when all selected sources share a format.
  $effect(() => {
    if (!pureConverters.includes(tool) || toTouched || !files.length || !targets.length) return;
    const source = files[0].report.format;
    if (!files.every((file) => file.report.format === source) || to !== source) return;
    const alternate = targets.find((format) => format !== source);
    if (alternate) to = alternate;
  });
  // Added audio keeps the video's own container when it can be written.
  $effect(() => {
    if (tool !== "video-add-audio" || (toTouched && targets.includes(to)) || !files.length) return;
    const own = files.find((f) => f.report.family === "video")?.report.format;
    const pick = own && targets.includes(own) ? own : "mkv";
    if (targets.includes(pick) && to !== pick) to = pick;
  });
  // Subtitles added to WebM keep it WebM; every other video becomes MKV.
  $effect(() => {
    if (tool !== "subtitle-add" || (toTouched && targets.includes(to)) || !files.length) return;
    const pick = files.some((f) => f.report.format === "webm") ? "webm" : "mkv";
    if (targets.includes(pick) && to !== pick) to = pick;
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
  /** Another sheet was chosen and is still being read: the table on screen is not the one to edit. */
  const sheetComing = $derived(tool === "sheet-edit" && !!previewSheet && !!tablePreview && tablePreview.sheet !== previewSheet);
  /** Column names for the editor, from the first previewed row. */
  const editColumns = $derived.by(() => {
    if (sheetComing) return [];
    const first = (tablePreview?.rows[0] ?? []).slice(0, 20);
    return first.map((v, i) => (header && v.trim() ? v : `Column ${i + 1}`));
  });
  // A different table or sheet starts with every column kept.
  // Values typed into the table, keyed "row:column" (both counted from 1). They belong to one file and sheet.
  let cellEdits = $state<Record<string, string>>({});
  const canEditCells = $derived(tool === "sheet-edit" && files.length === 1 && !sheetComing);
  const tableKey = $derived(`${previewFile?.id ?? ""}|${tablePreview?.sheet ?? ""}`);
  $effect(() => {
    cellEdits = bound.tableKey === tableKey ? (bound.cellEdits ?? {}) : {};
    if (bound.tableKey === tableKey) bound.tableKey = undefined;
  });
  const changedCells = $derived(Object.keys(cellEdits).length);
  /** Changes belong to one sheet, so leaving it with some unsaved asks first. */
  async function chooseSheet(next: string) {
    const from = tablePreview?.sheet ?? "";
    if (next === from && !sheetComing) return;
    const renamed = Object.values(renames).filter((name) => name?.trim()).length;
    const lost = [changedCells && plural(changedCells, "changed cell"), hiddenCols.length && plural(hiddenCols.length, "removed column"), renamed && plural(renamed, "renamed column")].filter(Boolean);
    if (tool === "sheet-edit" && lost.length && !(await ask({ title: `Leave “${from}” without saving?`, body: `Each sheet is saved on its own. This undoes ${lost.join(", ")} in “${from}”.`, action: "Undo and switch", danger: true }))) return;
    previewSheet = next;
  }
  /** Another part of the table on screen, read the same way. */
  function loadTable(view: TableView) {
    const o: Record<string, unknown> = readsSettings.includes(tool) ? readOptions({}) : {};
    if (previewSheet) o.sheet = previewSheet;
    return invoke<TablePreview>("preview_table", { id: previewFile!.id, options: o, view });
  }
  // Reading the same sheet again, as after every run, keeps them.
  const columnsKey = $derived(`${tableKey}|${header}`);
  $effect(() => {
    const same = bound.columnsKey === columnsKey;
    hiddenCols = (same && bound.hiddenCols) || [];
    renames = (same && bound.renames) || {};
    edFindCol = (same && bound.edFindCol) || "";
    if (same) bound.columnsKey = undefined;
  });
  /** The edit the settings describe, in the form the engine reads. */
  function editOptions() {
    const e: Record<string, unknown> = {};
    if (canEditCells && changedCells)
      e.cells = Object.entries(cellEdits).map(([key, value]) => {
        const [row, column] = key.split(":").map(Number);
        return { row, column, value };
      });
    const kept = editColumns.map((_, i) => i).filter((i) => !hiddenCols.includes(i));
    // Named by what to leave out: the editor lists only the first columns.
    if (hiddenCols.length) e.drop_columns = hiddenCols.map((i) => `#${i + 1}`);
    const rn = !header ? [] : kept.flatMap((i, n) => (renames[i]?.trim() && renames[i].trim() !== editColumns[i] ? [{ from: `#${n + 1}`, to: renames[i].trim() }] : []));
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
  let tableTicket = 0, tableAttempt = $state(0);
  $effect(() => {
    void tableAttempt;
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
        .catch((e) => { if (ticket === tableTicket) { tablePreview = null; tablePreviewError = explain(e); } });
    }, 150);
    return () => clearTimeout(timer);
  });
  // A result belongs to the settings that made it; changing them clears it. They
  // are compared by value: a preview that arrives after a run sets some of them
  // again to what they were. The sheet an edit saves follows the preview, so the
  // person's own choice of sheet counts there.
  const settingsKey = $derived(JSON.stringify([tool, to, tool === "sheet-edit" ? previewSheet : sheetName, inputDelim, readEncoding, outDelim, header, page, name, trim, dedupe, dropEmpty, rowsPerFile, hiddenCols, renames, edFind, edReplace, edFindCol, edWhole, edCase, edFilterOn, edFilterCol, edFilterOp, edFilterValue, edSortOn, edSortCol, edSortDesc, edFill, edFillOn, edEmptyCols, edTranspose, edProtect, edTrim, edDedupe, edDropEmpty, editDelim, combine, notes, pretty, indent, encoding, lineEndings, level, protect, base64Mode, similar, threshold, partMb, pageList, sheetLayout, perSheet, sheetPaper, sheetGap, sheetBorder, cropMm.top, cropMm.right, cropMm.bottom, cropMm.left, start, end, gain, normalize, channels, sampleRate, fadeIn, fadeOut, audioQuality, bitrate, videoSize, videoQuality, videoFps, videoBitrate, videoRotate, videoFlip, videoCropOn, videoCrop.top, videoCrop.right, videoCrop.bottom, videoCrop.left, videoMute, frameMode, framesPerSecond, qrSize, qrLevel, symbology, barcodeText, subtitleLanguage, ocrLanguage, pattern, find, replaceWith, letterCase, startNumber, digits, numberStep, numberOrder, nameSpaces, dropStart, dropEnd, findAnyCase, compareSpace, compareCase, inPlace, segment, speed, removeSilence, silenceDb, silenceSeconds, aspect, aspectFit, loudness, loudnessCustom, keepTitleArtist, keepCover, audioMode, addedGain, originalGain, offset, loopAudio, targetKB, minQuality, gifWidth, gifSpeed, gifFps, gifColors, tags, picked, splitBy, equalParts, cuts, videoTargetMB, cellEdits]));
  // Each file to split starts with a size that suits it.
  $effect(() => {
    const id = tool === "file-split" && files[0] ? `${files[0].id} ${files[0].report.bytes}` : "";
    if (!id || id === partFor) return;
    partFor = id;
    partMb = untrack(usualPart);
  });
  $effect(() => {
    void settingsKey;
    saved = null;
  });
  // Search settings (“mp4 to m4a”, “720p”) are applied once per request.
  let appliedRequest: object | undefined;
  $effect(() => {
    if (!request || request === appliedRequest || !current) return;
    // "wav to mp3" must wait for the engine to say it writes MP3.
    if (mediaTools.includes(tool) && !knowsOutputs) return;
    appliedRequest = request;
    if (request.format && targets.includes(request.format)) { to = request.format; toTouched = true; }
    if (request.preset) {
      preset = request.preset;
      if (request.preset.startsWith("hevc")) { videoCodec = "hevc"; videoSize = "1080p"; }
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
  /** TAR.BZ2 and TAR.XZ have no stored mode. */
  const canStore = $derived(to !== "tar.bz2" && to !== "tar.xz");
  /** Sample rates the chosen audio format writes as asked. AAC from macOS and Windows holds at most 48 kHz, and Windows' encoder, the only one with a list of bitrates, starts at 44.1. */
  const sampleRates = $derived(
    to === "opus" ? ["48000"] : ["m4a", "aac"].includes(to) && aacBitrates.length ? ["44100", "48000"] : ["mp3", "m4a", "aac"].includes(to) ? ["22050", "44100", "48000"] : ["22050", "44100", "48000", "96000"],
  );
  // A choice the new format can't honour goes back to one it can.
  $effect(() => {
    if (!canStore && level === 0) level = 3;
    if (sampleRate !== "keep" && !sampleRates.includes(sampleRate)) sampleRate = "keep";
    if (to && to !== "mov" && preset === "prores") preset = "1080p";
    if (codec === "hevc" && videoSize !== "best" && !videoSizes.includes(videoSize)) videoSize = "1080p";
  });
  const startSeconds = $derived(parseTime(start));
  const qualityCards = [
    { value: "smaller", label: "Smaller file" },
    { value: "balanced", label: "Balanced" },
    { value: "high", label: "High quality" },
  ];
  /** The bitrate that will be used: the one asked for, or the nearest this computer has for the format. */
  const bitrateFor = (asked: number) => (["m4a", "aac"].includes(to) ? aacBitrates : [])
    .reduce((best, b) => (Math.abs(b - asked) <= Math.abs(best - asked) ? b : best), aacBitrates.length && ["m4a", "aac"].includes(to) ? aacBitrates[0] : asked);
  const audioCards = $derived([
    { value: "smaller", label: "Smaller file", note: `${bitrateFor(audioBitrates.smaller)} kbps` },
    { value: "balanced", label: "Balanced", note: `${bitrateFor(audioBitrates.balanced)} kbps` },
    { value: "high", label: "High quality", note: `${bitrateFor(audioBitrates.high)} kbps` },
    { value: "custom", label: "Custom", note: "Choose the bitrate" },
  ]);
  const saveTo = [
    { value: "originals", label: "Beside the original" },
    { value: "folder", label: "A folder you choose" },
  ];
  const delimiters = [{ value: ",", label: "Comma ," }, { value: ";", label: "Semicolon ;" }, { value: "|", label: "Pipe |" }];
  const encodings = [{ value: "utf-8", label: "UTF-8" }, { value: "windows-1252", label: "Windows (Western)" }, { value: "iso-8859-1", label: "Latin-1" }, { value: "utf-16le", label: "UTF-16" }, { value: "shift_jis", label: "Shift JIS" }, { value: "gbk", label: "GBK" }, { value: "big5", label: "Big5" }, { value: "euc-kr", label: "EUC-KR" }, { value: "windows-1251", label: "Windows (Cyrillic)" }];
  const shapes: [string, number, number][] = [["16:9", 16, 9], ["9:16", 9, 16], ["1:1", 1, 1], ["4:3", 4, 3], ["4:5", 4, 5], ["21:9", 21, 9]];
  const bitrates = $derived([64, 96, 128, 160, 192, 256, 320].filter((b) => bitrateFor(b) === b).map((b) => ({ value: b, label: `${b} kbps` })));
  const endSeconds = $derived(parseTime(end));
  const multi = $derived(files.length > 1);
  const hasPdf = $derived(files.some((f) => f.report.format === "pdf"));
  const manyIntoOne = $derived(
    ["document-merge", "sheet-merge", "csv-merge", "audio-merge", "video-merge", "archive-create"].includes(tool) ||
      (combine && multi && tool === "ocr" && !(to === "pdf" && hasPdf)) ||
      (combine && multi && ["document-convert", "slides-convert", "ebook-convert", "audio-convert"].includes(tool)),
  );
  const problem = $derived.by(() => {
    if (!current) return "Choose a tool.";
    if (!files.length && !(typedCodes && qrText.trim())) return "Choose files to start.";
    if (pureConverters.includes(tool) && files.length && files.every((file) => file.report.format === to))
      return `Choose a different output format to convert ${files.length === 1 ? "this file" : "these files"}.`;
    if (["csv-merge", "sheet-merge", "document-merge", "audio-merge", "video-merge", "file-join"].includes(tool) && files.length < 2)
      return "Add at least two files to combine.";
    if (tool === "duplicates" && files.length < 2) return "Add at least two files, or a folder, to look for duplicates.";
    if (tool === "file-compare" && files.length !== 2) return "Choose exactly two files to compare.";
    if (tool === "file-split" && files.length !== 1) return "Choose one file to split.";
    if (tool === "file-split" && !(typeof partMb === "number" && partMb >= 0.001 && partMb <= 1_000_000)) return "Choose a part size.";
    if (tool === "file-split" && partMb * 1_000_000 >= files[0].report.bytes) return `${files[0].name} is smaller than one part. Choose a smaller part size.`;
    if (tool === "batch-rename" && renameProblem) return renameProblem;
    if (sheetComing) return "Reading the sheet…";
    if (tool === "sheet-edit" && editColumns.length && hiddenCols.length >= (tablePreview?.total_columns ?? editColumns.length)) return "Keep at least one column.";
    if (tool === "subtitle-add") {
      const videos = files.filter((f) => f.report.family === "video").length;
      if (videos !== 1 || files.length < 2) return "Choose one video and at least one subtitle file.";
    }
    if (["subtitle-add", "subtitle-extract"].includes(tool) && !engineReady)
      return "This needs Filewirl's media engine, which this build doesn't include.";
    if (["subtitle-add", "subtitle-convert"].includes(tool) && !(typeof offset === "number" && Math.abs(offset) <= 86400))
      return "Move the times by at most 24 hours.";
    if (tool === "subtitle-add" && subtitleLanguage && !/^[a-z]{3}$/.test(subtitleLanguage))
      return "Write the language as three small letters, such as eng.";
    if (tool === "ocr" && ocrLanguages?.length === 0)
      return navigator.userAgent.includes("Linux") ? "The text recogniser that comes with Filewirl is missing. Install Filewirl again, or install Tesseract with your package manager, then reopen Filewirl."
        : navigator.userAgent.includes("Windows") ? "Windows has no text recognition for your languages yet. Add it in Settings, Time & language, Language & region, under a language’s options."
        : "Text recognition isn’t available on this computer.";
    if (lockable && protect && !password) return "Enter a password, or turn protection off.";
    if (lockable && protect && password !== confirmPassword) return "The passwords don’t match.";
    if (startSeconds === "invalid" || endSeconds === "invalid") return "Write times as seconds or minutes:seconds, such as 1:30.";
    if (typeof startSeconds === "number" && typeof endSeconds === "number" && endSeconds <= startSeconds)
      return "The end time must come after the start.";
    if (tool === "pdf-crop") {
      const m = Object.values(cropMm);
      if (m.some((v) => !Number.isFinite(v) || v < 0 || v > 2000)) return "Margins are 0 to 2000 millimetres.";
      if (m.every((v) => v === 0)) return "Enter a margin to trim from at least one side.";
      const page = pageList.trim() ? 0 : cropSizes.findIndex(([w, h]) => w - (cropMm.left + cropMm.right) * MM < 14 || h - (cropMm.top + cropMm.bottom) * MM < 14) + 1;
      if (page) return `Those margins leave nothing of page ${page}. Trim less.`;
    }
    if (tool === "csv-split" && (!Number.isFinite(rowsPerFile) || rowsPerFile < 1)) return "Choose how many rows each part holds.";
    if (tool === "video-frames" && frameMode === "many" && !(framesPerSecond >= 1 && framesPerSecond <= 30))
      return "Choose 1 to 30 pictures per second.";
    if (tool === "batch-rename" && !(Number.isInteger(startNumber) && startNumber >= 0))
      return "Start numbering at 0 or a higher whole number.";
    if (tool === "video-add-audio" && (files.length !== 2 || !files.some((f) => f.report.family === "video")))
      return "Choose one video and one recording to add to it.";
    if (tool === "video-add-audio" && !engineReady) return "This needs Filewirl's media engine, which this build doesn't include.";
    if (tool === "video-add-audio" && !(typeof offset === "number" && Math.abs(offset) <= 21600)) return "Write the start in seconds.";
    if (tool === "pdf-target-size" && !(targetBytes >= 1000 && targetBytes <= 1_000_000_000)) return "Choose a size from 1 KB to 1,000 MB.";
    if (loudnessTools.includes(tool) && loudness === "custom" && !(typeof loudnessCustom === "number" && loudnessCustom >= -36 && loudnessCustom <= -8))
      return "Choose a loudness from -36 to -8 LUFS.";
    if (destination === "folder" && !directory) return "Choose an output folder.";
    if (["video-split", "video-merge", "audio-tags"].includes(tool) && !engineReady)
      return "This needs Filewirl's media engine, which this build doesn't include.";
    if (splitTool && splitBy === "points" && !cuts.length) return "Add at least one split point.";
    if (splitTool && splitBy === "points" && files.length === 1 && mediaLength && cuts.some((t) => t >= mediaLength)) return "Remove the split points past the end.";
    if (splitTool && splitBy === "length" && (typeof segmentSeconds !== "number" || segmentSeconds < 1 || segmentSeconds > 36000))
      return "Write the length of each part, such as 90 or 1:30.";
    if (tool === "audio-tags" && !Object.keys(tagChanges()).length) return "Change at least one tag.";
    if (tool === "archive-extract" && listing) return "Reading the archive…";
    if (tool === "video-convert" && fullVideo && to !== "gif" && codec !== "prores" && videoQuality === "custom") {
      const rate = Number(videoBitrate);
      if (!Number.isFinite(rate) || rate < 100 || rate > 100000) return "Enter a bitrate from 100 to 100,000 kbps under Advanced.";
    }
    if (tool === "video-convert" && fullVideo && to !== "gif" && codec !== "prores" && videoQuality === "size" && !(videoTargetMB >= 0.1 && videoTargetMB <= 100_000)) return "Choose a size from 100 KB to 100 GB.";
    if (tool === "video-convert" && !engineReady && !systemMedia)
      return "Video tools need Filewirl's media engine, which this build doesn't include.";
    if (tool === "video-convert" && engineReady && videoCropOn) {
      const cut = files.find((f) => {
        const size = f.report.details.find(([label]) => label === "Video")?.[1].match(/(\d+) × (\d+)/);
        return size && (videoCrop.left + videoCrop.right > +size[1] - 2 || videoCrop.top + videoCrop.bottom > +size[2] - 2);
      });
      if (cut) return `That crop leaves nothing of ${cut.name}. Cut less from its edges.`;
    }
    if (tool === "video-frames" && !engineReady)
      return "Saving pictures from video needs Filewirl's media engine, which this build doesn't include.";
    return "";
  });

  function splitOptions(o: Record<string, unknown>) {
    if (splitBy === "points") o.cuts = [...cuts];
    else if (splitBy === "parts") o.parts = equalParts;
    else o.segment = segmentSeconds;
  }
  function options() {
    const o: Record<string, unknown> = {};
    if (tool === "qr-create") {
      o.size = qrSize;
      o.error_correction = qrLevel;
      if (!files.length) o.text = qrText.trim();
    }
    if (tool === "barcode-create") {
      o.size = qrSize;
      o.symbology = symbology;
      o.show_text = barcodeText;
      if (!files.length) o.text = qrText.trim();
    }
    if (to && tool !== "base64") o.to = to;
    if (nameShown && name.trim()) o.name = name.trim();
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
        // The edit belongs to the sheet on screen, so that is the sheet that gets saved.
        if (files.length === 1 && tablePreview && tablePreview.sheets.length > 1) o.sheet = tablePreview.sheet;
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
        splitOptions(o);
        if (["m4a", "aac", "mp3", "opus"].includes(to)) o.bitrate = bitrateFor(audioQuality === "custom" ? bitrate : audioBitrates[audioQuality]);
        break;
      case "audio-tags":
        o.tags = tagChanges();
        break;
      case "video-split":
      case "video-merge":
        if (tool === "video-split") splitOptions(o);
        o.preset = videoSize;
        // A Mac's own converter has no quality setting and refuses one.
        if (fullVideo) o.quality = ["custom", "size"].includes(videoQuality) ? "balanced" : videoQuality;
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
      case "ocr":
        if (ocrLanguage !== "auto") o.language = ocrLanguage;
        if (hasPdf && pageList.trim()) o.pages = pageList.trim();
        if (hasPdf && password) o.password = password;
        if (manyIntoOne) o.combine = true;
        break;
      case "pdf-sheets":
        delete o.to;
        if (sheetLayout === "booklet") o.booklet = true;
        else o.per_sheet = perSheet;
        o.page = sheetPaper;
        o.gap_mm = sheetGap;
        if (sheetBorder) o.border = true;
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
        if (loudnessValue !== undefined) o.loudness = loudnessValue;
        else {
          if (gain) o.gain_db = gain;
          if (normalize) o.normalize = true;
        }
        if (channels !== "keep") o.channels = Number(channels);
        if (sampleRate !== "keep") o.sample_rate = Number(sampleRate);
        if (fadeIn) o.fade_in = fadeIn;
        if (fadeOut) o.fade_out = fadeOut;
        if (["m4a", "aac", "mp3", "opus"].includes(to)) o.bitrate = bitrateFor(audioQuality === "custom" ? bitrate : audioBitrates[audioQuality]);
        if (tool === "audio-convert" && multi && combine) o.combine = true;
        if (!manyIntoOne) {
          if (engineReady && speed !== "1") o.speed = Number(speed);
          if (removeSilence) {
            o.remove_silence = true;
            o.silence_db = silenceDb;
            o.silence_seconds = silenceSeconds;
          }
        }
        // A join has no single recording to trim, fade or normalise.
        if (manyIntoOne) {
          delete o.start;
          delete o.end;
          delete o.fade_in;
          delete o.fade_out;
          delete o.normalize;
        }
        break;
      case "subtitle-convert":
        if (offset) o.offset = offset;
        if (encoding !== "auto") o.encoding = encoding;
        break;
      case "subtitle-add":
        if (offset) o.offset = offset;
        if (encoding !== "auto") o.encoding = encoding;
        if (subtitleLanguage) o.language = subtitleLanguage;
        break;
      case "pdf-repair":
        delete o.to;
        if (password) o.password = password;
        break;
      case "media-strip":
        delete o.to;
        o.keep_title_artist = keepTitleArtist;
        o.keep_cover = keepCover;
        break;
      case "video-add-audio":
        o.audio_mode = audioMode;
        if (addedGain) o.gain_db = addedGain;
        if (audioMode === "mix" && originalGain) o.original_gain_db = originalGain;
        if (offset) o.offset = offset;
        if (loopAudio) o.loop_audio = true;
        break;
      case "pdf-target-size":
        delete o.to;
        o.target_bytes = targetBytes;
        o.min_quality = minQuality;
        if (password) o.password = password;
        break;
      case "file-hashes":
        o.algorithm = to;
        delete o.to;
        break;
      case "file-compare":
        if (compareSpace) o.ignore_space = true;
        if (compareCase) o.ignore_case = true;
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
        o.part_bytes = Math.round(partMb * 1_000_000);
        break;
      case "video-frames":
        o.preset = videoSize;
        if (typeof startSeconds === "number") o.start = startSeconds;
        if (frameMode === "many") {
          o.fps = framesPerSecond;
          if (typeof endSeconds === "number") o.end = endSeconds;
        }
        break;
      case "video-convert":
        if (fullVideo) {
          o.preset = codec === "hevc" ? `hevc-${videoSize}` : codec === "prores" ? "prores" : videoSize;
          if (codec === "prores") {
            if (videoMute) o.mute = true;
          } else if (to !== "gif") {
            // A custom bitrate sets the picture; the sound stays at high quality.
            if (videoQuality === "size") o.target_bytes = Math.round(videoTargetMB * 1_000_000);
            else o.quality = videoQuality === "custom" ? "high" : videoQuality;
            if (videoMute) o.mute = true;
            if (videoQuality === "custom") o.video_bitrate = Math.round(Number(videoBitrate));
          }
        } else {
          o.preset = preset;
          if (engineReady && videoMute) o.mute = true;
        }
        if (engineReady) {
          if (videoFps !== "keep") o.fps = Number(videoFps);
          if (speed !== "1" && to !== "gif") o.speed = Number(speed);
          if (videoRotate !== "0") o.rotate = Number(videoRotate);
          if (videoFlip !== "none") o.flip = videoFlip;
          if (aspect !== "keep") { o.aspect = aspect; o.fit = aspectFit; }
          const c = [videoCrop.top, videoCrop.right, videoCrop.bottom, videoCrop.left].map((v) => Math.max(0, Math.floor(v || 0)));
          if (videoCropOn && c.some((v) => v > 0)) o.crop = c;
        }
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
  /** The file the tags on screen came from; empty for several files. */
  let tagged: string | undefined;
  $effect(() => {
    const only = tool === "audio-tags" && files.length === 1 ? files[0].id : "";
    tagged = tool === "audio-tags" ? only : undefined;
    const ticket = ++tagTicket;
    savedTags = {};
    tags = !only && tool === "audio-tags" && bound.tagged === "" ? (bound.tags ?? {}) : {};
    if (!only) return;
    void untrack(() => inspectWith(only, {}))
      .then((r) => {
        if (ticket !== tagTicket) return;
        savedTags = Object.fromEntries(r.preview ?? []);
        tags = { ...savedTags, ...(bound.tagged === only && bound.tags) };
        bound.tagged = undefined;
      })
      .catch((e) => { if (ticket === tagTicket) error = explain(e); });
  });
  // The contents of one archive, listed so a few files can be taken out.
  const browsable = $derived(tool === "archive-extract" && files.length === 1 && ["zip", "7z", "tar", "tar.gz", "tar.bz2", "tar.xz"].includes(files[0].report.format) ? files[0].id : "");
  let listTicket = 0;
  /** The archive the chosen items belong to. */
  let pickedFrom = "";
  $effect(() => {
    const id = browsable;
    const secret = password;
    // A run forgets the password once it is used. What is listed and chosen stays,
    // and the archive is not read again.
    if (id && untrack(() => busy)) {
      listing = false;
      return;
    }
    const ticket = ++listTicket;
    listProblem = "";
    listNotices = [];
    entries = [];
    picked = (id && bound.pickedFrom === id && bound.picked) || [];
    if (id) bound.pickedFrom = undefined;
    pickedFrom = id;
    listing = false;
    if (!id) return;
    listing = true;
    const timer = setTimeout(() => {
      void inspectWith(id, secret ? { password: secret } : {})
        .then((r) => { if (ticket === listTicket) { entries = r.preview ?? []; listNotices = r.notices; listing = false; } })
        .catch((e) => { if (ticket === listTicket) { listProblem = explain(e); listing = false; } });
    }, 350);
    return () => clearTimeout(timer);
  });

  const plural = (n: number, word: string) => `${n} ${word}${n === 1 ? "" : "s"}`;
  function renameOptions() {
    const o: Record<string, unknown> = { pattern, case: letterCase, start_number: Math.max(0, Math.floor(startNumber)), digits: Math.max(0, Math.min(9, Math.floor(digits))) };
    if (find) { o.find = find; o.replace = replaceWith; if (findAnyCase) o.ignore_case = true; }
    if (nameSpaces !== "keep") o.spaces = nameSpaces;
    if (dropStart) o.drop_start = dropStart;
    if (dropEnd) o.drop_end = dropEnd;
    if (pattern.includes("{n}")) {
      if (numberOrder !== "list") o.order = numberOrder;
      if (numberStep > 1) o.number_step = numberStep;
    }
    if (inPlace) o.in_place = true;
    return o;
  }
  // The engine plans every rename, so the preview is exactly what will happen.
  let previewTicket = 0;
  $effect(() => {
    if (tool !== "batch-rename" || !files.length) { renamePreview = []; renameProblem = ""; return; }
    // The list stays up during a run, so nothing jumps when it ends.
    if (busy) return;
    const ticket = ++previewTicket;
    const ids = files.map((f) => f.id);
    const opts = { ...renameOptions(), preview: true };
    const timer = setTimeout(() => {
      void invoke<FileSaved>("run_file_tool", { tool, ids, options: opts, outputDirectoryId: null, progress: new Channel() })
        .then((r) => { if (ticket === previewTicket) { renamePreview = r.preview ?? []; renameProblem = ""; } })
        .catch((e) => { if (ticket === previewTicket) { renamePreview = []; renameProblem = explain(e); } });
    }, 180);
    return () => clearTimeout(timer);
  });
  async function confirmRun() {
    if (tool === "batch-rename" && inPlace) {
      const ok = await ask({ title: `Rename ${plural(files.length, "file")} in place?`, body: "Their contents stay the same. Only the names change.", action: "Rename files", danger: true });
      if (!ok) return;
    }
    await run();
  }

  // Files ---------------------------------------------------------------------------
  function accept(choice: Choice) {
    opened = choice.files;
    saved = null;
    sheetName = "";
    previewSheet = "";
    previewFileId = "";
    notices = choice.rejected.map((r) => `${r.name}: ${r.message}`);
    status = files.length ? `${files.length} ${files.length === 1 ? "file" : "files"} ready.` : "";
    // Files from Home or the file manager pick their own family. Slides open
    // in Presentations even though the document tools read them too.
    const slides = arriving && family.id === "documents" && files.length > 0 && files.every((f) => familyForReport(f.report.family).id === "presentations");
    arriving = false;
    // A tool that reads any file stays where it was opened.
    // On the Archives page any file can be packed, so files added there stay too.
    if (slides || (family.id !== "utilities" && !(family.id === "archives" && !current) && !(current && readsAll) && files.length && !files.some((f) => familyForReport(f.report.family).id === family.id
      || (family.id === "video" && ["srt", "vtt", "ass", "ssa"].includes(f.report.format))
      || current?.input_formats.includes(f.report.format)))) {
      onfamily?.(familyForReport(files[0].report.family));
    }
  }
  export async function choose(append: boolean) {
    if (busy || choosing) return;
    choosing = true;
    error = "";
    notices = [];
    status = "Reading your files…";
    try {
      accept(await invoke<Choice>("choose_documents", { append, extensions: current ? extensionsFor(current.input_formats) : family.extensions }));
    } catch (e) {
      error = explain(e);
      status = "";
    } finally {
      choosing = false;
    }
  }
  export async function chooseFolder(append: boolean) {
    if (busy || choosing) return;
    choosing = true;
    error = "";
    notices = [];
    status = "Reading the folder…";
    try {
      accept(await invoke<Choice>("choose_document_folder", { append }));
    } catch (e) {
      error = explain(e);
      status = "";
    } finally {
      choosing = false;
    }
  }
  export async function remove(id: string) {
    try {
      opened = await invoke<OpenFile[]>("remove_document", { id });
      saved = null;
      sheetName = "";
      previewSheet = "";
    } catch (e) {
      error = explain(e);
    }
  }
  export async function clearAll() {
    try {
      await invoke("clear_documents");
      opened = [];
      saved = null;
      sheetName = "";
      previewSheet = "";
      toTouched = false;
      notices = [];
      status = "Selection cleared. Your files are unchanged.";
    } catch (e) {
      error = explain(e);
    }
  }
  const pictureInputs = ["png", "jpg", "jpeg", "webp", "heic", "heif", "avif", "tiff", "tif", "bmp", "gif", "ico", "svg", "jxl", "jp2"];
  const isPicture = (f: { report: { format: string } }) => pictureInputs.includes(f.report.format);
  /** Small pictures for the tray, for as many files as it shows at a glance. */
  let thumbs = $state<Record<string, string>>({});
  const thumbIds = $derived(files.filter(isPicture).slice(0, 24).map((f) => f.id).join("|"));
  $effect(() => {
    const wait = new AbortController();
    for (const id of thumbIds ? thumbIds.split("|") : [])
      if (!untrack(() => thumbs[id])) void requestPreview(id, 192, wait.signal, true).then((made) => { if (made && !wait.signal.aborted) thumbs[id] = made; });
    return () => wait.abort();
  });
  const managerItems = $derived<ManagerItem[]>(files.map(managerItem));
  function managerItem(f: OpenFile): ManagerItem { return {
    id: f.id,
    thumb: thumbs[f.id],
    name: f.name,
    kind: f.report.format.toUpperCase(),
    meta: `${f.report.format.toUpperCase()} · ${formatBytes(f.report.bytes)}${f.report.items.length ? ` · ${plural(f.report.items.length, "item")}` : ""}`,
  }; }
  async function removeMany(ids: string[]) { for (const id of ids) await remove(id); }
  function moveTo(id: string, to: number) {
    const from = files.findIndex((f) => f.id === id);
    if (from < 0 || to < 0 || to >= files.length || from === to) return;
    const next = [...files];
    next.splice(to, 0, ...next.splice(from, 1));
    opened = [...next, ...setAside];
  }
  async function replaceFile(id: string) {
    const at = files.findIndex((f) => f.id === id);
    const before = new Set(files.map((f) => f.id));
    await choose(true);
    const added = files.find((f) => !before.has(f.id));
    if (!added || at < 0) return;
    await remove(id);
    moveTo(added.id, at);
  }
  /** Counts resets, so a control with a state of its own, such as a unit, starts over too. */
  let resets = $state(0);
  /** Every setting back to how the tool opens; the chosen files stay. */
  function resetSettings() {
    resets++;
    bound = {};
    sizeUnit = partUnit = undefined;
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
    videoCodec = "h264";
    videoFps = "keep";
    videoBitrate = "";
    videoRotate = "0";
    videoFlip = "none";
    videoCrop = { top: 0, right: 0, bottom: 0, left: 0 };
    videoCropOn = false;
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
    numberStep = 1;
    numberOrder = "list";
    nameSpaces = "keep";
    dropStart = dropEnd = 0;
    findAnyCase = compareSpace = compareCase = false;
    inPlace = false;
    partMb = usualPart();
    pageList = "";
    sheetLayout = "sheet";
    perSheet = 2;
    sheetPaper = "a4";
    sheetGap = 5;
    sheetBorder = false;
    qrSize = 1024;
    qrLevel = "medium";
    symbology = "code128";
    barcodeText = true;
    subtitleLanguage = "";
    ocrLanguage = "auto";
    name = "";
    hiddenCols = [];
    renames = {};
    cropMm = { top: 0, right: 0, bottom: 0, left: 0 };
    segment = "";
    splitBy = "length";
    equalParts = 2;
    cuts = [];
    cutText = "";
    videoTargetMB = 25;
    loudness = "off";
    loudnessCustom = -18;
    keepTitleArtist = false;
    keepCover = false;
    audioMode = "replace";
    addedGain = 0;
    originalGain = 0;
    offset = 0;
    loopAudio = false;
    targetKB = 1000;
    minQuality = 30;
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
    destination = startDestination();
    previewSheet = "";
    toTouched = false;
    to = usualFormat(tool, targets);
  }
  /** The Reset button: a finished result makes way for the settings. */
  function resetTool() {
    resetSettings();
    directory = outputDefault.folder ?? directory;
    saved = null;
    error = "";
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
      directory = (await invoke<typeof directory>("choose_output_directory")) ?? directory;
    } catch (e) {
      error = explain(e);
    }
  }

  onMount(() => {
    // A handed or dropped file can arrive first; this older list must not wipe it.
    void invoke<OpenFile[]>("file_selection").then((list) => { if (!opened.length) opened = list; }).catch(() => {});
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
    // Commands can overtake each other, and files sent before this one arrives have no listener.
    void invoke("subscribe_file_drop", { updates: drops }).then(() => (listening = true)).catch(() => {});
    return () => void invoke("enable_file_drop", { enabled: false }).catch(() => {});
  });
  $effect(() => {
    const enabled = active && !busy && !choosing;
    // A section page keeps what belongs to it; the rest goes to its own tools. Archives and utilities take any file.
    const own = family.extensions.filter((e) => e !== "*");
    const takes = tool || !own.length ? null : own;
    if (!listening) return;
    void invoke("enable_file_drop", { enabled, takes }).catch(() => {});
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
    // The system prepares its recogniser on first use, which can take a while.
    const preparing = tool === "ocr" ? setTimeout(() => { if (busy && !completed) status = "Preparing the text reader. Only the first time takes this long."; }, 3000) : undefined;
    // The video goes first, whatever order the two were chosen in.
    const used = tool === "video-add-audio" ? [...files].sort((a, b) => Number(b.report.family === "video") - Number(a.report.family === "video")) : files;
    try {
      saved = await invoke<FileSaved>("run_file_tool", {
        tool,
        ids: used.map((f) => f.id),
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
        opened = [];
      } else {
        const made = n === 1 ? saved.outputs[0].name : `${n} results`;
        const left = saved.failures?.length ?? 0;
        status = saved.stopped ? `Stopped. ${made} saved before that. Originals unchanged.`
          : `${made} ready${left ? `; ${plural(left, "file")} could not be processed` : ""}. Originals unchanged.`;
      }
      await tick();
      savedCard?.scrollIntoView({ block: "nearest" });
    } catch (e) {
      [error, status] = ended(e, "Nothing was saved. Your originals are unchanged.");
    } finally {
      clearTimeout(preparing);
      busy = false;
      stage = "";
    }
  }
  async function cancel() {
    status = "Stopping at a safe point…";
    await invoke("cancel_job");
  }
  async function access(action: "open_result" | "reveal_result" | "reveal_chosen", id: string) {
    try {
      await invoke(action, { id });
    } catch (e) {
      error = explain(e);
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
    : tool === "ocr" ? manyIntoOne ? `Combine into ${to === "pdf" ? "one searchable PDF" : formatLabel(to)}` : to === "pdf" ? multi ? `Make ${files.length} searchable PDFs` : "Make searchable PDF" : `Save text as ${formatLabel(to)}`
    : tool === "pdf-text" ? to === "txt" ? "Save as plain text" : `Save as ${formatLabel(to)}`
    : tool === "pdf-sheets" ? sheetLayout === "booklet" ? "Make booklet" : `Put ${perSheet} pages on each sheet`
    : tool === "pdf-crop" ? "Crop PDF"
    : tool === "video-mute" ? "Remove sound"
    : tool === "media-strip" ? "Save copies without metadata"
    : tool === "video-add-audio" ? (audioMode === "mix" ? "Mix in the audio" : "Replace the sound")
    : tool === "pdf-target-size" ? "Compress to size"
    : manyIntoOne ? `Combine into ${formatLabel(to || "one file")}`
    : tool === "csv-split" ? "Split CSV"
    : tool === "csv-clean" ? "Clean CSV"
    : tool === "sheet-edit" ? "Save edited table"
    : tool === "data-format" ? (pretty || !hasLayout ? "Format" : "Minify")
    : tool === "text-encoding" ? "Convert to UTF-8"
    : tool === "base64" ? (base64Mode === "encode" ? "Encode" : "Decode")
    : tool === "batch-rename" ? (inPlace ? `Rename ${plural(files.length, "file")}` : `Copy with new names`)
    : tool === "duplicates" ? "Find duplicates"
    : tool === "file-compare" ? "Compare"
    : tool === "hash-verify" ? "Verify"
    : tool === "file-split" ? "Split file"
    : tool === "qr-create" ? "Make QR codes"
    : tool === "qr-read" ? "Read QR codes"
    : tool === "barcode-create" ? "Make barcodes"
    : tool === "barcode-read" ? "Read barcodes"
    : tool === "subtitle-add" ? "Add subtitles"
    : tool === "subtitle-extract" ? `Extract as ${formatLabel(to)}`
    : tool === "pdf-repair" ? "Repair PDF"
    : tool === "file-join" ? "Join parts"
    : tool === "file-report" ? `Save report as ${formatLabel(to)}`
    : tool === "file-hashes" ? `Save ${formatLabel(to)} list`
    : to ? `Save as ${formatLabel(to)}`
    : "Run",
  );
  // Media preview ---------------------------------------------------------------
  const previewKinds = ["audio-convert", "audio-merge", "audio-split", "audio-tags", "video-audio", "video-convert", "video-split", "video-merge", "video-gif-edit", "video-frames", "video-mute", "video-add-audio", "subtitle-extract", "subtitle-add"];
  let mediaId = $state("");
  /** A subtitle file chosen beside its video is shown as text. */
  const wordsPicked = $derived(tool === "subtitle-add" ? files.find((f) => f.id === mediaId && ["srt", "vtt", "ass", "ssa"].includes(f.report.format)) : undefined);
  const mediaFile = $derived(
    previewKinds.includes(tool) && !wordsPicked
      ? (files.find((f) => f.id === mediaId && ["audio", "video"].includes(f.report.family)) ??
          files.find((f) => ["audio", "video"].includes(f.report.family)))
      : undefined,
  );
  const mediaMode = $derived(
    tool === "video-frames" && frameMode === "one" ? "frame"
    : !manyIntoOne && ["audio-convert", "video-audio", "video-convert", "video-frames"].includes(tool) ? "trim"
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
    if (!saved?.source_bytes || !["audio-convert", "audio-merge", "video-convert", "video-mute", "video-merge", "video-gif-edit", "media-strip", "pdf-target-size", "video-add-audio"].includes(tool)) return "";
    const after = saved.outputs.reduce((s, o) => s + o.bytes, 0);
    const percent = Math.max(-99, Math.round((after / saved.source_bytes - 1) * 100));
    return `${percent === 0 ? "about the same as" : `${Math.abs(percent)}% ${percent < 0 ? "smaller" : "larger"} than`} the original ${formatBytes(saved.source_bytes)}`;
  });
  /** Tools whose outputs are named after their sources. */
  const namesItself = $derived(["audio-split", "video-split", "archive-extract", "hash-verify", "file-join"].includes(tool));
  const nameShown = $derived(manyIntoOne || tool === "video-add-audio" || tool === "subtitle-add" || (files.length === 1 && !namesItself && !(tool === "batch-rename" && inPlace)));
  const hasAdvanced = $derived(
    nameShown ||
      (readsSettings.includes(tool) && csvLike) ||
      (tool === "sheet-edit" && (to === "csv" || to === "tsv")) ||
      tool === "text-encoding" || (textTarget && writesText.includes(tool)) ||
      (tool === "video-convert" && engineReady) ||
      ["audio-convert", "audio-merge", "video-audio", "qr-create", "barcode-create", "batch-rename", "audio-tags", "video-merge", "video-gif-edit"].includes(tool) ||
      (tool === "audio-split" && audioQuality === "custom"),
  );
  // Text preview ------------------------------------------------------------------
  const textInputs = ["json", "xml", "yaml", "yml", "toml", "txt", "md", "markdown", "html", "csv", "tsv", "rtf", "srt", "vtt", "ass", "ssa", "log", "docx", "docm", "odt", "epub", "pptx", "pptm", "odp", "pdf"];
  /** Shown as pages or slides rather than as their words. */
  const layoutInputs = ["pdf", "docx", "docm", "pptx", "pptm", "odt", "odp", "rtf", "epub"];
  const drawn = (format: string) =>
    layoutInputs.includes(format) ||
    (["md", "markdown", "html", "txt"].includes(format) && ["documents", "presentations"].includes(family.id));
  const textOutput = /\.(json|xml|ya?ml|toml|txt|md|html|csv|tsv|sha1|sha256|sha512|md5)$/i;
  let textId = $state("");
  // Tools that only list, rename, hash or cut files never need the contents drawn.
  const namesOnly = ["archive-create", "batch-rename", "duplicates", "file-report", "file-hashes", "hash-verify", "file-split", "file-join", "checksum"];
  const readable = $derived(
    previewTools.includes(tool) || previewKinds.includes(tool) || namesOnly.includes(tool)
      ? []
      : files.filter((f) => textInputs.includes(f.report.format) || isPicture(f)),
  );
  const textFile = $derived(wordsPicked ?? readable.find((f) => f.id === textId) ?? readable[0]);
  /** The file the preview shows; the tray highlights it and a click on another file chip switches to it. */
  const selectable = $derived(!!mediaFile || !!textFile || previewTools.includes(tool));
  const activePreviewId = $derived(mediaFile?.id ?? textFile?.id ?? (previewTools.includes(tool) ? previewFile?.id : undefined));
  function pickPreview(id: string) {
    mediaId = id;
    textId = id;
    if (previewTools.includes(tool)) { previewFileId = id; previewSheet = ""; }
  }
  const resultText = $derived(
    saved?.outputs.length === 1 && !saved.outputs[0].directory && textOutput.test(saved.outputs[0].name)
      ? saved.outputs[0]
      : null,
  );
  const resultDocument = $derived(
    saved?.outputs.length === 1 && !saved.outputs[0].directory ? saved.outputs.map((o) => ({ ...o, format: /\.(pdf|docx|pptx|odt|rtf)$/i.exec(o.name)?.[1].toLowerCase() ?? "" }))[0] : null,
  );
  const ordered = $derived(["document-merge", "sheet-merge", "csv-merge", "audio-merge", "video-merge", "video-add-audio"].includes(tool) || (combine && multi));
  const takesFolders = $derived(family.id === "utilities" || tool === "archive-create");
  const realStage = $derived(!!(browsable || mediaFile || textFile || previewTools.includes(tool)));
  const crops = $derived(tool === "video-convert" && engineReady && videoCropOn);
  /** Pixels as fractions of the video, and back. */
  const videoEdges = (w: number, h: number): Edges => ({ top: (Number(videoCrop.top) || 0) / h, right: (Number(videoCrop.right) || 0) / w, bottom: (Number(videoCrop.bottom) || 0) / h, left: (Number(videoCrop.left) || 0) / w });
  // Tools with nothing to draw still get a stage: an overview of what will be processed.
  const hasStage = true;
  // Answers are read in the wide part of the window, not in the settings column.
  const answers = $derived(!!saved && saved.outputs.length === 1 && (tool === "file-compare" || tool === "duplicates" || !!resultText));
  let stageShows = $state<"result" | "original">("result");
  $effect(() => { void saved; stageShows = "result"; });
  const resultOnStage = $derived(answers && (!realStage || stageShows === "result"));
  const resultIsTable = $derived(/\.(csv|tsv)$/i.test(resultText?.name ?? ""));
  const loadResultTable = (id: string) => (view: TableView) => invoke<TablePreview>("preview_table", { id, options: {}, view });
  const duplicateItems = $derived(files.map((f, i) => ({ id: f.id, name: f.name, bytes: f.report.bytes, kind: f.report.format.toUpperCase(), thumb: managerItems[i]?.thumb })));
  /** How a file will be cut, before anything is written. */
  const splitPlan = $derived.by(() => {
    const bytes = files[0]?.report.bytes ?? 0, part = partMb * 1_000_000;
    if (tool !== "file-split" || !(part > 0) || !bytes) return null;
    const count = Math.ceil(bytes / part);
    return { count, part, last: bytes - (count - 1) * part };
  });
  const stageTitle = $derived(resultOnStage ? "Result" : browsable ? "Contents" : realStage ? "Preview" : "Overview");
  const stageMeta = $derived(resultOnStage ? (saved?.outputs[0].name ?? "") : browsable ? (files[0]?.name ?? "") : realStage ? (mediaFile?.name ?? textFile?.name ?? previewFile?.name ?? "") : "");

  /** Every setting of a tool, without passwords: those are for one visit. */
  function leave() {
    return $state.snapshot({
      combine, notes, page, pretty, indent, header, rowsPerFile, trim, dedupe, dropEmpty, encoding, sheetName, inputDelim,
      readEncoding, outDelim, editDelim, edFind, edReplace, edWhole, edCase, edFilterOn, edFilterCol, edFilterOp, edFilterValue,
      edSortOn, edSortCol, edSortDesc, edFill, edFillOn, edEmptyCols, edTranspose, edProtect, edTrim, edDedupe, edDropEmpty,
      lineEndings, level, protect, base64Mode, start, end, gain, normalize, channels, sampleRate, fadeIn, fadeOut, bitrate,
      audioQuality, advancedOpen, preset, videoSize, videoQuality, videoCodec, videoFps, videoBitrate, videoRotate, videoFlip,
      videoCrop, videoCropOn, videoMute, frameMode, framesPerSecond, similar, threshold, pattern, find, replaceWith, letterCase,
      startNumber, digits, numberStep, numberOrder, nameSpaces, dropStart, dropEnd, findAnyCase, compareSpace, compareCase,
      inPlace, partMb, pageList, sheetLayout, perSheet, sheetPaper, sheetGap, sheetBorder, qrSize, qrLevel, symbology, barcodeText,
      subtitleLanguage, ocrLanguage, name, cropMm, segment, splitBy, equalParts, cuts, cutText, videoTargetMB, loudness,
      loudnessCustom, keepTitleArtist, keepCover, audioMode, addedGain, originalGain, offset, loopAudio, targetKB, minQuality,
      speed, removeSilence, silenceDb, silenceSeconds, aspect, aspectFit, gifWidth, gifSpeed, gifFps, gifColors, previewSheet,
      toTouched, to, sizeUnit, partUnit, qrText,
      bound: { tableKey, cellEdits, columnsKey, hiddenCols, renames, edFindCol, tagged, tags, pickedFrom, picked },
    });
  }
  type Left = ReturnType<typeof leave>;
  const memory = new ToolMemory<Left>();
  let openTool: string | undefined;
  const openedKey = $derived(opened.map((f) => f.id).join());
  // Settings belong to the task they were set for, and wait there for the way back. This runs
  // before a tool's usual choices are made and before a search's own settings are applied.
  $effect.pre(() => {
    const next = tool;
    untrack(() => {
      if (openTool) memory.keep(openTool, openedKey, leave());
      openTool = next;
      const left = memory.recall(next, openedKey), kept = destination;
      resetSettings();
      destination = kept;
      if (!left) return;
      ({
      combine, notes, page, pretty, indent, header, rowsPerFile, trim, dedupe, dropEmpty, encoding, sheetName, inputDelim,
      readEncoding, outDelim, editDelim, edFind, edReplace, edWhole, edCase, edFilterOn, edFilterCol, edFilterOp, edFilterValue,
      edSortOn, edSortCol, edSortDesc, edFill, edFillOn, edEmptyCols, edTranspose, edProtect, edTrim, edDedupe, edDropEmpty,
      lineEndings, level, protect, base64Mode, start, end, gain, normalize, channels, sampleRate, fadeIn, fadeOut, bitrate,
      audioQuality, advancedOpen, preset, videoSize, videoQuality, videoCodec, videoFps, videoBitrate, videoRotate, videoFlip,
      videoCrop, videoCropOn, videoMute, frameMode, framesPerSecond, similar, threshold, pattern, find, replaceWith, letterCase,
      startNumber, digits, numberStep, numberOrder, nameSpaces, dropStart, dropEnd, findAnyCase, compareSpace, compareCase,
      inPlace, partMb, pageList, sheetLayout, perSheet, sheetPaper, sheetGap, sheetBorder, qrSize, qrLevel, symbology, barcodeText,
      subtitleLanguage, ocrLanguage, name, cropMm, segment, splitBy, equalParts, cuts, cutText, videoTargetMB, loudness,
      loudnessCustom, keepTitleArtist, keepCover, audioMode, addedGain, originalGain, offset, loopAudio, targetKB, minQuality,
      speed, removeSilence, silenceDb, silenceSeconds, aspect, aspectFit, gifWidth, gifSpeed, gifFps, gifColors, previewSheet,
      toTouched, to, sizeUnit, partUnit, qrText,
      } = left as any);
      bound = { ...left.bound };
    });
  });
</script>

{#snippet pageFrame(points: [number, number], page?: number)}
  <CropFrame edges={toEdges(cropMm, points)} stepX={MM / points[0]} stepY={MM / points[1]} describe={(side) => `${cropMm[side] || 0} mm`} of={page ? ` of page ${page}` : ""} disabled={busy}
    onchange={(next) => (cropMm = toMargins(next, points))} />
{/snippet}
{#snippet videoFrame(w: number, h: number)}
  <CropFrame edges={videoEdges(w, h)} stepX={1 / w} stepY={1 / h} describe={(side) => `${videoCrop[side] || 0} pixels`} disabled={busy}
    onchange={(next) => (videoCrop = { top: Math.round(next.top * h), right: Math.round(next.right * w), bottom: Math.round(next.bottom * h), left: Math.round(next.left * w) })} />
{/snippet}

{#if current}
  {#if !files.length && !typedCodes}
  <section class="heading">
    <div>
      <span class="heading-icon"><OperationIcon kind={current.icon} size={36} /></span>
      <h1 tabindex="-1">{current.title}</h1>
      <p>{current.description}</p>
    </div>
  </section>
  {/if}
  {#if !files.length}
  {#if error}<div class="error" role="alert" use:intoView>{error}</div>{/if}
  {#each notices as notice}<div class="error" role="alert">{notice}</div>{/each}
  {#if setAside.length}
    <div class="set-aside" role="status">
      <span>{setAside.length === 1 ? `${setAside[0].name} isn’t` : `${setAside.length} files aren’t`} a format this tool reads ({readsLabel}).</span>
      {#each setAside.slice(0, 5) as file (file.id)}<button class="text-link" onclick={() => remove(file.id)} disabled={busy || choosing} title="Remove from the list; the file stays on your computer">Remove {file.name}</button>{/each}
    </div>
  {/if}

  {/if}
  {#if !files.length && typedCodes}
    <ToolWorkspace hasStage={true} hovering={!!dropHover} hoverCount={dropHover}>
      {#snippet wsHeader()}
        <ToolHeader icon={current.icon} title={current.title} description={current.description} />
      {/snippet}
      {#snippet wsStage()}
        <PreviewStage title="Content" meta={tool === "qr-create" ? "Link or text" : "Text or number"}>
          <div class="qr-editor">
            <label for="qr-text-input">{tool === "qr-create" ? "Text or link" : "Text or number"}</label>
            <textarea id="qr-text-input" bind:value={qrText} rows="8" maxlength={tool === "qr-create" ? 2900 : 1000} placeholder={tool === "qr-create" ? "https://example.com" : "4006381333931"} disabled={busy}></textarea>
            <div class="qr-editor-foot">
              <span class="qr-count" aria-live="polite">{qrText.length.toLocaleString()} / {(tool === "qr-create" ? 2900 : 1000).toLocaleString()} characters</span>
              <button class="text-link" onclick={() => choose(false)} disabled={choosing || busy}>Use a list of lines instead</button>
            </div>
            <p class="qr-hint">{tool === "qr-create" ? "Phones scan it offline; nothing is sent anywhere." : "Nothing is sent anywhere."} A list makes one {tool === "qr-create" ? "QR code" : "barcode"} per line, saved together in a new folder.</p>
            {#if saved}<p class="help" role="status">Saved {saved.outputs[0]?.name}. <button class="link-button" onclick={() => access("reveal_result", saved!.outputs[0].id)}>Show in folder</button></p>{/if}
          </div>
        </PreviewStage>
      {/snippet}
      {#snippet wsSettings()}
        <SettingsPanel onreset={resetTool} {busy}>
        <div class="qr-options">
          <Segmented label="Save as" bind:value={to} disabled={busy} options={targets.map((f) => ({ value: f, label: formatLabel(f) }))} />
          <Segmented label={tool === "barcode-create" ? "Width" : "Size"} bind:value={qrSize} disabled={busy} options={[{ value: 512, label: "512 px" }, { value: 1024, label: "1024 px" }, { value: 2048, label: "2048 px", title: "For print" }]} />
          {#if tool === "qr-create"}
          <Segmented label="Error correction" bind:value={qrLevel} disabled={busy} options={[{ value: "low", label: "Low", title: "Holds the most text" }, { value: "medium", label: "Medium" }, { value: "quartile", label: "Quartile" }, { value: "high", label: "High", title: "Survives damage or a logo" }]} />
          {:else}
            <div class="input-row stacked"><span aria-hidden="true">Barcode type</span><ChoiceSelect label="Barcode type" bind:value={symbology} options={symbologies} /></div>
            <Toggle label="Print the text below" bind:checked={barcodeText} />
          {/if}
        </div>
        </SettingsPanel>
      {/snippet}
      {#snippet wsFooter()}
        <ToolActionBar {tool} failure={error} primaryLabel="Choose a folder and save" primaryDisabled={!qrText.trim()} {busy} count={qrText.trim() ? 1 : 0} outputSummary={to ? formatLabel(to) : ""} status={qrText.trim() ? status : "Type something to turn into a code."} problem="" onprimary={saveTypedQr} oncancel={cancel} />
      {/snippet}
    </ToolWorkspace>
  {:else if !files.length}
    <DropStart icon={current.icon} title="Drop files here" label="Choose files" hovering={!!dropHover} note={`Opens ${current.input_formats.includes("any_regular_file") ? "any file" : current.input_formats.map((f) => f.toUpperCase()).join(", ")}`}>
      {#snippet actions()}
        <button class="choose" onclick={() => choose(false)} disabled={choosing}>{choosing ? "Reading…" : "Choose files"}</button>
        {#if takesFolders}<button class="choose secondary" onclick={() => chooseFolder(false)} disabled={choosing}>Choose a folder</button>{/if}
      {/snippet}
    </DropStart>
  {:else}
    <ToolWorkspace hasStage={hasStage} hovering={!!dropHover} hoverCount={dropHover}>
      {#snippet wsHeader()}
        <ToolHeader icon={current.icon} title={current.title} description={current.description} />
      {/snippet}
      {#snippet wsNotices()}
        {#if error}<div class="error" role="alert" use:intoView>{error}</div>{/if}
        {#each notices as notice}<div class="error" role="alert">{notice}</div>{/each}
        {#if setAside.length}
          <div class="set-aside" role="status">
            <span>{setAside.length === 1 ? `${setAside[0].name} isn’t` : `${setAside.length} files aren’t`} a format this tool reads ({readsLabel}).</span>
            {#each setAside.slice(0, 5) as file (file.id)}<button class="text-link" onclick={() => remove(file.id)} disabled={busy || choosing} title="Remove from the list; the file stays on your computer">Remove {file.name}</button>{/each}
          </div>
        {/if}
      {/snippet}
      {#snippet wsTray()}
        <FileTray
          items={managerItems}
          activeId={activePreviewId}
          bind:expanded={filesExpanded}
          total={formatBytes(files.reduce((sum, f) => sum + f.report.bytes, 0))}
          {ordered}
          {busy}
          {choosing}
          selectable={selectable && files.length > 1}
          {takesFolders}
          note={ordered ? (tool === "video-add-audio" ? "One video and one audio file." : "Combined from top to bottom.") : ""}
          onactivate={pickPreview}
          onmove={moveTo}
          onremove={removeMany}
          onreplace={replaceFile}
          onadd={() => choose(true)}
          onaddfolder={() => chooseFolder(true)}
          onclear={clearAll}
        />
      {/snippet}
      {#snippet wsStage()}
        <PreviewStage title={stageTitle} meta={stageMeta}>
        {#if answers && realStage}
          <div class="stage-switch"><Segmented label="Show" hideLabel bind:value={stageShows} options={[{ value: "result", label: "Result" }, { value: "original", label: tool === "file-compare" ? "Files" : "Original" }]} /></div>
        {/if}
        {#if resultOnStage && saved}
          <div class="table-preview answer">
            {#key saved.outputs[0].id}
              {#if tool === "file-compare"}
                <DiffView id={saved.outputs[0].id} before={files[0]?.name ?? ""} after={files[1]?.name ?? ""} notices={saved.notices} />
              {:else if tool === "duplicates"}
                <DuplicateGroups groups={saved.groups ?? []} items={duplicateItems} onreveal={(id) => access("reveal_chosen", id)} />
              {:else if resultText && resultIsTable}
                {#await loadResultTable(resultText.id)({ first_row: 0, max_rows: 300, max_columns: 100 })}
                  <p class="help" role="status">Reading the table…</p>
                {:then first}
                  {#if first.rows.length}<SheetGrid {first} load={loadResultTable(resultText.id)} header />{:else}<p class="help">This table has no rows.</p>{/if}
                {:catch}
                  <TextPreview id={resultText.id} name={resultText.name} />
                {/await}
              {:else if resultText}
                <TextPreview id={resultText.id} name={resultText.name} />
              {/if}
            {/key}
          </div>
        {:else}
        {#if browsable}
          <div class="table-preview">
            {#if listing}<p class="help" role="status">Reading the archive…</p>
            {:else if listProblem}<p class="help" role="status">{listProblem}</p>
            {:else if entries.length}<ArchiveTree {entries} bind:picked disabled={busy} />{/if}
            {#each listNotices as n}<p class="help">{n}</p>{/each}
          </div>
        {/if}
        {#if mediaFile}
          <div class="table-preview">
            {#if files.length > 1}
              {#if mediaMode !== "play"}<p class="help">The times you set apply to every chosen file.</p>{/if}
            {/if}
            {#key mediaFile.id}
              <MediaPreview id={mediaFile.id} name={mediaFile.name} video={mediaFile.report.family === "video"} mode={mediaMode} bind:start bind:end bind:length={mediaLength} marks={splitMarks} onmark={splitTool && splitBy === "points" ? (t) => { if (!addCut(t)) status = "Move the playhead away from the start, the end and other split points."; } : undefined} {active} disabled={busy} overlay={crops ? videoFrame : undefined} />
            {/key}
          </div>
        {/if}
        {#if textFile}
          <div class="table-preview">
            {#if isPicture(textFile)}
              <PicturePreview id={textFile.id} name={textFile.name} />
            {:else if drawn(textFile.report.format)}
              {#key textFile.id}
                <DocumentPreview id={textFile.id} name={textFile.name} format={textFile.report.format} password={textFile.report.format === "pdf" ? password : ""} overlay={tool === "pdf-crop" ? pageFrame : undefined} onlayout={(sizes) => (cropSizes = sizes)} />
              {/key}
            {:else}
              <TextPreview id={textFile.id} name={textFile.name} />
            {/if}
          </div>
        {/if}
        {#if previewTools.includes(tool)}
          <div class="table-preview">
            {#if tablePreviewError}
              <PreviewProblem text={tablePreviewError} onretry={() => tableAttempt++} />
            {:else if tablePreview}
              {#if tablePreview.sheets.length > 1}
                <div class="sheet-tabs" role="group" aria-label="Sheets">
                  {#each tablePreview.sheets as s}
                    <button class:on={s === tablePreview.sheet} aria-pressed={s === tablePreview.sheet} disabled={busy} onclick={() => chooseSheet(s)}>{s}</button>
                  {/each}
                </div>
              {/if}
              <p class="help">{plural(tablePreview.total_rows, "row")} × {plural(tablePreview.total_columns, "column")}{tablePreview.delimiter ? ` · split by ${({ ",": "commas", ";": "semicolons", "|": "pipes", tab: "tabs", "\t": "tabs" } as Record<string, string>)[tablePreview.delimiter] ?? tablePreview.delimiter}` : ""}</p>
              {#if tablePreview.rows.length}
                {#if canEditCells && changedCells}
                  <div class="cell-bar">
                    <span role="status">{plural(changedCells, "cell")} changed</span>
                    <button type="button" class="text-link" onclick={() => (cellEdits = {})} disabled={busy}>Undo changes</button>
                  </div>
                {/if}
                {#key tableKey}
                  <SheetGrid first={tablePreview} load={loadTable} header={header && tool !== "sheet-merge"} editable={canEditCells} bind:edits={cellEdits} {busy} />
                {/key}
              {:else}
                <p class="help">This table has no rows.</p>
              {/if}
              {#each tablePreview.notices as n}<p class="help">{n}</p>{/each}
            {:else}
              <p class="help" role="status">Reading the table…</p>
            {/if}
          </div>
        {/if}
        {#if !realStage && tool === "batch-rename"}
          <div class="ov rename-stage">
            <p class="ov-lead">{renameProblem || (renamePreview.length ? `${plural(renamePreview.length, "file")} will be named like this.` : "Type a pattern to see the new names before anything is renamed.")}</p>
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
          </div>
        {:else if !realStage}
          <div class="ov">
            <p class="ov-lead">{current.description}</p>
            <ul class="ov-files">
              {#each managerItems.slice(0, 24) as item (item.id)}
                <li><span class="ov-tile">{#if item.thumb}<img src={item.thumb} alt="" />{:else}{item.kind.slice(0, 4)}{/if}</span><span class="ov-text"><strong title={item.name}>{item.name}</strong><small>{item.warning ?? item.meta}</small></span></li>
              {/each}
            </ul>
            {#if managerItems.length > 24}<p class="ov-more">And {managerItems.length - 24} more.</p>{/if}
            {#if splitPlan}
              <div class="split-plan">
                <p class="ov-lead">{splitPlan.count === 1 ? "This file already fits in one part. Choose a smaller part size to split it." : `${plural(splitPlan.count, "part")}: ${splitPlan.count - 1} of ${formatBytes(splitPlan.part)}, and a last one of ${formatBytes(splitPlan.last)}.`}</p>
                {#if splitPlan.count > 1}
                  <ol aria-hidden="true">{#each { length: Math.min(splitPlan.count, 12) } as _, i}<li class:last={i === splitPlan.count - 1}>.{String(i + 1).padStart(3, "0")}</li>{/each}{#if splitPlan.count > 12}<li class="more">+{splitPlan.count - 12}</li>{/if}</ol>
                  <p class="help">Join file parts puts them back together, and checks the result against the list saved with them.</p>
                {/if}
              </div>
            {/if}
          </div>
        {/if}
        {/if}
        </PreviewStage>
      {/snippet}
      {#snippet wsSettings()}
        <SettingsPanel title={saved ? "Result" : "Settings"} onreset={resetTool} {busy}>
          <div hidden={!!saved} class="tw-form">
        <fieldset disabled={busy}>
          {#if targets.length && !["base64", "csv-split", "video-gif-edit", "archive-test", "qr-create", "barcode-create"].includes(tool)}
            <div class="input-row"><span aria-hidden="true">{tool === "file-hashes" ? "Checksum" : "Save as"}</span><ChoiceSelect label={tool === "file-hashes" ? "Checksum" : "Save as"} bind:value={to} onchange={() => (toTouched = true)} options={targets.map((f) => ({ value: f, label: formatLabel(f) }))} /></div>
          {/if}
          {#if typedCodes}
            <Segmented label="Save as" bind:value={to} onchange={() => (toTouched = true)} options={targets.map((f) => ({ value: f, label: formatLabel(f) }))} />
          {/if}
          {#if tool === "sheet-edit" && files.length === 1 && (tablePreview?.sheets.length ?? 0) > 1}<p class="help">Edits and saves the sheet on screen, “{previewSheet || tablePreview?.sheet}”. Choose another above the table.</p>{/if}
          {#if tool === "sheet-convert" && files.length === 1 && (tablePreview?.sheets.length ?? 0) > 1}
            <div class="input-row"><span aria-hidden="true">Sheets</span><ChoiceSelect label="Sheets" bind:value={sheetName} onchange={() => (previewSheet = sheetName)} options={[{ value: "", label: `All sheets (${tablePreview?.sheets.length})` }, ...(tablePreview?.sheets ?? []).map((s) => ({ value: s, label: s }))]} /></div>
            {#if tool === "sheet-convert" && !sheetName && (to === "csv" || to === "tsv")}<p class="help">Each sheet is saved as its own file in a new folder.</p>{/if}
          {/if}
          {#if tool === "sheet-edit"}
            <Toggle label="First row names the columns" bind:checked={header} />
            {#if editColumns.length}
              <fieldset class="edit-group"><legend>Columns</legend>
                {#each editColumns as c, i}
                  <div class="edit-col">
                    <label class="check"><input type="checkbox" checked={!hiddenCols.includes(i)} onchange={(e) => (hiddenCols = e.currentTarget.checked ? hiddenCols.filter((x) => x !== i) : [...hiddenCols, i])} /><span class="sr-only">Keep{" "}</span>{c}</label>
                    {#if header && !hiddenCols.includes(i)}<input aria-label={`New name for ${c}`} placeholder="Rename" bind:value={renames[i]} />{/if}
                  </div>
                {/each}
                {#if (tablePreview?.total_columns ?? 0) > editColumns.length}<p class="help">Showing the first {editColumns.length} of {tablePreview?.total_columns} columns; the others are kept.</p>{/if}
              </fieldset>
            {/if}
            <fieldset class="edit-group"><legend>Find and replace</legend>
              <TextField label="Find" bind:value={edFind} />
              <TextField label="Replace with" bind:value={edReplace} placeholder="Nothing" />
              {#if edFind}
                <div class="input-row"><span aria-hidden="true">In</span><ChoiceSelect label="In" bind:value={edFindCol} options={[{ value: "", label: "Every column" }, ...editColumns.map((c, i) => ({ value: `#${i + 1}`, label: c }))]} /></div>
                <Toggle label="Whole cell only" bind:checked={edWhole} />
                <Toggle label="Match capitals" bind:checked={edCase} />
              {/if}
            </fieldset>
            <fieldset class="edit-group"><legend>Rows</legend>
              <Toggle label="Keep only rows where…" bind:checked={edFilterOn} />
              {#if edFilterOn}
                <div class="input-row"><span aria-hidden="true">Column</span><ChoiceSelect label="Column" bind:value={edFilterCol} options={editColumns.map((c, i) => ({ value: `#${i + 1}`, label: c }))} /></div>
                <div class="input-row"><span aria-hidden="true">Condition</span><ChoiceSelect label="Condition" bind:value={edFilterOp} options={[{ value: "equals", label: "is" }, { value: "not_equals", label: "is not" }, { value: "contains", label: "contains" }, { value: "not_contains", label: "doesn’t contain" }, { value: "starts_with", label: "starts with" }, { value: "ends_with", label: "ends with" }, { value: "greater", label: "is greater than" }, { value: "greater_or_equal", label: "is at least" }, { value: "less", label: "is less than" }, { value: "less_or_equal", label: "is at most" }, { value: "is_empty", label: "is empty" }, { value: "is_not_empty", label: "isn’t empty" }]} /></div>
                {#if edFilterOp !== "is_empty" && edFilterOp !== "is_not_empty"}<TextField label="Value" bind:value={edFilterValue} />{/if}
              {/if}
              <Toggle label="Sort rows" bind:checked={edSortOn} />
              {#if edSortOn}
                <div class="input-row"><span aria-hidden="true">By</span><ChoiceSelect label="By" bind:value={edSortCol} options={editColumns.map((c, i) => ({ value: `#${i + 1}`, label: c }))} /></div>
                <Toggle label="Largest or last first" bind:checked={edSortDesc} />
              {/if}
            </fieldset>
            <fieldset class="edit-group"><legend>Tidy up</legend>
              <Toggle label="Trim spaces around values" bind:checked={edTrim} />
              <Toggle label="Remove empty rows" bind:checked={edDropEmpty} />
              <Toggle label="Remove duplicate rows" bind:checked={edDedupe} />
              <Toggle label="Remove empty columns" bind:checked={edEmptyCols} />
              <Toggle label="Fill empty cells with…" bind:checked={edFillOn} />
              {#if edFillOn}<TextField label="Fill with" bind:value={edFill} />{/if}
              <Toggle label="Swap rows and columns" bind:checked={edTranspose} />
            </fieldset>
            {#if to === "csv" || to === "tsv"}
              <Toggle label="Protect against formulas" bind:checked={edProtect} />
              <p class="help">Cells starting with = or @ get an apostrophe so Excel and Numbers show them as text instead of running them. Turn off only for data you trust. Values are saved exactly as written (1.50 stays 1.50). The preview shows the table before editing.</p>
            {:else}
              <p class="help">Values are saved as written; numbers and dates are recognised only when you save as Excel. The preview shows the table before editing.</p>
            {/if}
          {/if}
          {#if tool === "barcode-create"}
            <div class="input-row stacked"><span aria-hidden="true">Barcode type</span><ChoiceSelect label="Barcode type" bind:value={symbology} options={symbologies} /></div>
            <Segmented label="Width" bind:value={qrSize} options={[{ value: 512, label: "512 px" }, { value: 1024, label: "1024 px" }, { value: 2048, label: "2048 px", title: "For print" }]} />
            <Toggle label="Print the text below" bind:checked={barcodeText} />
            <p class="help">Each code is read back before it is saved. Data Matrix and PDF417 are saved without printed text.</p>
          {/if}
          {#if tool === "subtitle-convert" || tool === "subtitle-add"}
            <Stepper label="Move the times by" bind:value={offset} min={-86400} max={86400} step={0.1} defaultValue={0} unit="s" help="Above zero shows the subtitles later, below zero earlier." />
            <div class="input-row"><span aria-hidden="true">Original encoding</span><ChoiceSelect label="Original encoding" bind:value={encoding} options={[{ value: "auto", label: "Detect automatically" }, ...encodings.filter((e) => e.value !== "utf-8")]} /></div>
          {/if}
          {#if tool === "subtitle-add"}
            <TextField label="Language" bind:value={subtitleLanguage} maxlength={3} placeholder="eng" help="Optional three-letter code shown by players." />
            <p class="help">The picture and sound are copied, not re-encoded. Players switch these subtitles on and off.</p>
          {/if}
          {#if tool === "subtitle-extract"}
            <p class="help">Saves each text subtitle track of the video. Disc subtitles stored as pictures, and words drawn into the picture, can't be turned into text here.</p>
          {/if}
          {#if tool === "pdf-repair"}
            <TextField label="Password" type="password" autocomplete="off" placeholder="If it has one" bind:value={password} help="The copy is saved without protection." />
            <p class="help">Rebuilds the file's index and saves the pages that can still be read as a new PDF. Lost data can't be brought back.</p>
          {/if}
          {#if tool === "media-strip"}
            <p class="help">Removes tags, location and other details from new copies. The sound and picture are not re-encoded.</p>
            <Toggle label="Keep title and artist" bind:checked={keepTitleArtist} />
            <Toggle label="Keep cover picture" bind:checked={keepCover} />
          {/if}
          {#if tool === "video-add-audio"}
            <Segmented label="Video's own sound" bind:value={audioMode} options={[{ value: "replace", label: "Replace it" }, { value: "mix", label: "Mix with it" }]} />
            <SliderField label="Added audio volume" min={-60} max={30} bind:value={addedGain} defaultValue={0} unit="dB" />
            {#if audioMode === "mix"}<SliderField label="Original volume" min={-60} max={30} bind:value={originalGain} defaultValue={0} unit="dB" />{/if}
            <Stepper label="Start the audio at" bind:value={offset} min={-21600} max={21600} step={0.1} defaultValue={0} unit="s" help="Below zero skips that much of the audio instead." />
            <Toggle label="Repeat until the video ends" bind:checked={loopAudio} />
            <p class="help">The picture is copied, not re-encoded. Subtitles and extra sound tracks are not carried over.</p>
          {/if}
          {#if tool === "pdf-target-size"}
            <Segmented label="Common limits" bind:value={targetKB} options={[{ value: 100, label: "100 KB" }, { value: 200, label: "200 KB" }, { value: 500, label: "500 KB" }, { value: 1000, label: "1 MB" }, { value: 2000, label: "2 MB" }]} />
            {#key resets}<SizeField label="Maximum size" bind:unit={sizeUnit} bind:value={targetKB} units={[{ id: "KB", factor: 1 }, { id: "MB", factor: 1000 }]} min={1} max={1000000} help="1 KB is 1,000 bytes." />{/key}
            <SliderField label="Lowest picture quality" min={20} max={95} bind:value={minQuality} defaultValue={30} />
            <TextField label="Password" type="password" autocomplete="off" placeholder="If it has one" bind:value={password} help="The copy is saved without protection." />
            <p class="help">Lossless first, then pictures are reduced step by step. Text is never removed. If the limit can't be met, nothing is saved.</p>
          {/if}
          {#if tool === "file-report" && multi}
            <p class="help">With several files the result also lists the total size, the ten largest files and folder totals. Only the chosen files are counted.</p>
          {/if}
          {#if tool === "video-convert" && engineReady && to !== "gif"}
            <Segmented label="Speed" bind:value={speed} options={[{ value: "0.5", label: "0.5×" }, { value: "0.75", label: "0.75×" }, { value: "1", label: "1×" }, { value: "1.25", label: "1.25×" }, { value: "1.5", label: "1.5×" }, { value: "2", label: "2×" }]} help="Sound keeps its pitch." />
          {/if}
          {#if loudnessTools.includes(tool)}
            <Segmented label="Loudness target" bind:value={loudness} options={[{ value: "off", label: "Off" }, { value: "-14", label: "-14" }, { value: "-16", label: "-16" }, { value: "-23", label: "-23" }, { value: "custom", label: "Custom" }]} help="LUFS. One gain for the whole file, held so peaks stay at or below -1 dBTP." />
            {#if loudness === "custom"}<Stepper label="Loudness" bind:value={loudnessCustom} min={-36} max={-8} unit="LUFS" defaultValue={-18} />{/if}
          {/if}
          {#if ["document-convert", "slides-convert", "ebook-convert", "audio-convert"].includes(tool) && multi || (tool === "ocr" && multi && !(to === "pdf" && hasPdf))}
            <Toggle label="Combine into one file" bind:checked={combine} />
          {/if}
          {#if tool === "slides-convert" || (tool === "document-merge" && files.some((f) => familyForReport(f.report.family).id === "presentations"))}
            <Toggle label="Include speaker notes" bind:checked={notes} />
          {/if}
          {#if to === "pdf" && tool !== "ocr"}
            <Segmented label="Page size" bind:value={page} options={[{ value: "a4", label: "A4" }, { value: "letter", label: "US Letter" }]} />
          {/if}
          {#if (tool === "data-convert" || tool === "data-format") && hasLayout}
            <Segmented label="Layout" bind:value={pretty} options={[{ value: true, label: "Readable" }, { value: false, label: "Compact" }]} />
          {/if}
          {#if ["csv-merge", "csv-split"].includes(tool) || (tool === "sheet-convert" && to === "json")}
            <Toggle label="First row names the columns" bind:checked={header} />
          {/if}
          {#if tool === "csv-split"}
            <Stepper label="Rows per file" bind:value={rowsPerFile} min={1} max={100000000} defaultValue={1000} />
          {/if}
          {#if tool === "csv-clean"}
            <Toggle label="Trim spaces around values" bind:checked={trim} />
            <Toggle label="Remove empty rows" bind:checked={dropEmpty} />
            <Toggle label="Remove duplicate rows" bind:checked={dedupe} />
          {/if}
          {#if tool === "text-encoding"}
            <div class="input-row"><span aria-hidden="true">Original encoding</span><ChoiceSelect label="Original encoding" bind:value={encoding} options={[{ value: "auto", label: "Detect automatically" }, ...encodings.filter((e) => e.value !== "utf-8")]} /></div>
          {/if}
          {#if tool === "base64"}
            <Segmented label="Direction" bind:value={base64Mode} options={[{ value: "encode", label: "Encode" }, { value: "decode", label: "Decode" }]} help={base64Mode === "encode" ? "Saves each file as Base64 text." : "Turns Base64 text back into a file; its type is detected."} />
          {/if}
          {#if (tool === "archive-create" || tool === "archive-convert") && compresses}
            <Segmented label="Compression" bind:value={level} options={[...(canStore ? [{ value: 0, label: "None", title: "Store without compressing (fastest)" }] : []), { value: 3, label: "Fast" }, { value: 6, label: "Balanced" }, { value: 9, label: "Smallest" }]} />
          {/if}
          {#if lockable}
            <Toggle label="Protect with a password" bind:checked={protect} />
            {#if protect}
              <TextField label="Password" type="password" autocomplete="new-password" bind:value={password} />
              <TextField label="Confirm" type="password" autocomplete="new-password" bind:value={confirmPassword} invalid={!!confirmPassword && password !== confirmPassword} describedby="files-problem" />
              <p class="help">AES-256. File contents are encrypted{to === "7z" ? ", and so are file names" : "; ZIP keeps file names readable"}. Filewirl doesn’t store the password, and it can’t be recovered.</p>
            {/if}
          {/if}
          {#if tool === "archive-extract" || tool === "archive-convert" || tool === "archive-test"}
            <TextField label="Password" type="password" autocomplete="off" placeholder="If it has one" bind:value={password} />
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
            <Segmented label="Split by" bind:value={splitBy} options={[{ value: "length", label: "Length" }, { value: "parts", label: "Equal parts" }, { value: "points", label: "Split points" }]} />
            {#if splitBy === "parts"}
              <Stepper label="Number of parts" bind:value={equalParts} min={2} max={100} defaultValue={2} help={mediaLength ? `Each part of ${mediaFile?.name ?? "the file"} lasts about ${clockTime(mediaLength / equalParts)}.` : ""} />
            {:else if splitBy === "points"}
              <form class="cut-add" onsubmit={(e) => { e.preventDefault(); typeCut(); }}>
                <TextField label="Add a split point" bind:value={cutText} placeholder="Such as 1:30" inputmode="decimal" invalid={parseTime(cutText) === "invalid"} />
                <button type="submit" disabled={typeof parseTime(cutText) !== "number"}>Add</button>
              </form>
              {#if cuts.length}
                <ul class="cut-list" aria-label="Split points">
                  {#each cuts as t (t)}<li><span>{exactTime(t)}</span><button type="button" aria-label={`Remove the split point at ${exactTime(t)}`} onclick={() => (cuts = cuts.filter((c) => c !== t))}>×</button></li>{/each}
                </ul>
              {/if}
              <p class="help">{files.length > 1 ? "Every file is split at these times." : "Use “Split here” under the preview, or type a time."}</p>
            {:else}
            <TextField label="Length of each part" bind:value={segment} placeholder={segmentDefault} inputmode="decimal" error={typeof segmentSeconds === "number" && segmentSeconds >= 1 && segmentSeconds <= 36000 ? "" : "Write 1 second to 10 hours, such as 90 or 1:30."} help={`Seconds or minutes:seconds. The last part holds what remains.`} />
            {/if}
            <p class="help">The parts go in a new folder.{tool === "video-split" ? " The video is re-encoded so cuts fall exactly on time." : ""}</p>
          {/if}
          {#if tool === "video-split" || tool === "video-merge"}
            {#if fullVideo}
              <PresetCards label="Quality" bind:value={videoQuality} options={qualityCards} />
            {:else if engineReady}
              <p class="help">Your Mac saves {to.toUpperCase()} at its own quality. To choose the quality, save as WebM or MKV, or install FFmpeg.</p>
            {/if}
            <Toggle label="Remove sound" bind:checked={videoMute} />
            <div class="input-row"><span aria-hidden="true">Resolution</span><ChoiceSelect label="Resolution" bind:value={videoSize} options={[{ value: "best", label: tool === "video-merge" ? "Same as the first video" : "Keep original" }, ...["2160p", "1080p", "720p", "480p"].map((size) => ({ value: size, label: `Up to ${size === "2160p" ? "4K" : size}` }))]} /></div>
            {#if tool === "video-merge"}<p class="help">Videos are fitted into the first one’s shape, with black bars where they differ.</p>{/if}
          {/if}
          {#if tool === "video-gif-edit"}
            <div class="input-row"><span aria-hidden="true">Width</span><ChoiceSelect label="Width" bind:value={gifWidth} options={[{ value: "keep", label: "Keep original" }, ...[800, 640, 480, 320, 240].map((w) => ({ value: String(w), label: `Up to ${w} px` }))]} /></div>
            <Segmented label="Speed" bind:value={gifSpeed} options={["0.5", "0.75", "1", "1.5", "2", "3"].map((x) => ({ value: x, label: x === "1" ? "1×" : `${x}×` }))} help="1× leaves the speed unchanged." />
          {/if}
          {#if tool === "audio-tags"}
            {#each mainTags as key}<TextField label={tagNames[key]} bind:value={() => tags[key] ?? "", (v) => (tags[key] = v)} placeholder={multi ? "Keep" : ""} />{/each}
            <p class="help">{multi ? "Filled fields are set on every file; empty ones are left as they are." : "Empty a field to remove that tag."} Copies are saved and the sound isn’t re-encoded.</p>
          {/if}
          {#if (tool === "audio-convert" && !manyIntoOne) || tool === "video-audio" || tool === "video-convert"}
            <h3 class="set-title">Trim</h3>
            <div class="field-grid">
              <TextField label="Start" placeholder="0:00" bind:value={start} inputmode="decimal" invalid={startSeconds === "invalid"} describedby="files-problem" />
              <TextField label="End" placeholder="End" bind:value={end} inputmode="decimal" invalid={endSeconds === "invalid" || (typeof startSeconds === "number" && typeof endSeconds === "number" && endSeconds <= startSeconds)} describedby="files-problem" />
            </div>
          {/if}
          {#if videoWriters.includes(tool) || tool === "video-frames"}
            <details class="help-details"><summary>Which videos open?</summary><p>Phone video (H.264 or HEVC) opens through your computer's own decoders, or through FFmpeg if you have installed it. Settings, under Advanced, lists what this computer can do.</p></details>
          {/if}
          {#if tool === "video-convert" && fullVideo}
            {#if choosesCodec}
              <Segmented label="Video type" bind:value={videoCodec} options={codecChoices} help={codec === "hevc" ? "About a third smaller than H.264. Plays on phones, TVs and computers from recent years." : codec === "prores" ? "For editing. Files are very large and keep nearly all the detail." : "Plays on almost every device."} />
            {/if}
            {#if codec === "prores"}
              <Toggle label="Remove sound" bind:checked={videoMute} />
            {:else if to !== "gif"}
            <PresetCards label="Quality" bind:value={videoQuality} onchange={() => { if (videoQuality === "custom") { advancedOpen = true; videoBitrate ||= "4000"; } }} options={[...qualityCards, { value: "size", label: "Target size", note: "Never larger than you choose" }, { value: "custom", label: "Custom bitrate", note: "Set under Advanced" }]} />
              {#if videoQuality === "size"}
                {#key resets}<SizeField label="Largest size" bind:unit={sizeUnit} bind:value={videoTargetMB} units={[{ id: "KB", factor: 0.001 }, { id: "MB", factor: 1 }]} min={0.1} max={100000} help={files.length > 1 ? "For each video. 1 MB is 1,000,000 bytes." : "1 MB is 1,000,000 bytes."} />{/key}
                <Segmented label="Common sizes" hideLabel bind:value={videoTargetMB} options={[{ value: 10, label: "10 MB" }, { value: 25, label: "25 MB", title: "Fits most email" }, { value: 100, label: "100 MB" }]} />
                <p class="help">Long videos may be encoded more than once to fit. A smaller resolution looks clearer at small sizes.</p>
              {/if}
              <Toggle label="Remove sound" bind:checked={videoMute} />
            {:else}
              <p class="help">GIFs are saved up to 480p at 12 frames per second unless you change it under Advanced.</p>
            {/if}
            {#if codec !== "prores"}<div class="input-row"><span aria-hidden="true">Resolution</span><ChoiceSelect label="Resolution" bind:value={videoSize} options={[{ value: "best", label: to === "gif" ? "Up to 480p" : "Keep original" }, ...videoSizes.map((size) => ({ value: size, label: `Up to ${size === "2160p" ? "4K" : size}` }))]} /></div>
            <p class="help">Videos are never enlarged.</p>{/if}
          {/if}
          {#if tool === "video-frames"}
            <Segmented label="Save" bind:value={frameMode} options={[{ value: "one", label: "One picture" }, { value: "many", label: "A series" }]} />
            <div class="field-grid">
              <TextField label={frameMode === "one" ? "At" : "From"} placeholder="0:00" bind:value={start} inputmode="decimal" invalid={startSeconds === "invalid"} describedby="files-problem" />
              {#if frameMode === "many"}<TextField label="To" placeholder="End" bind:value={end} inputmode="decimal" invalid={endSeconds === "invalid"} describedby="files-problem" />{/if}
            </div>
            {#if frameMode === "many"}<Stepper label="Pictures per second" bind:value={framesPerSecond} min={1} max={30} step={0.5} defaultValue={1} />{/if}
            <div class="input-row"><span aria-hidden="true">Size</span><ChoiceSelect label="Size" bind:value={videoSize} options={[{ value: "best", label: "Keep original" }, ...["1080p", "720p", "480p"].map((size) => ({ value: size, label: `Up to ${size}` }))]} /></div>
          {/if}
          {#if systemCannotRead}
            <p class="help">{systemVideo.map(formatLabel).join(", ")} can be saved only from MP4, MOV or M4V videos on this computer.</p>
          {/if}
          {#if tool === "video-convert" && !fullVideo}
            <div class="input-row"><span aria-hidden="true">Quality</span><ChoiceSelect label="Quality" bind:value={preset} options={[{ value: "2160p", label: "4K (H.264)" }, { value: "1080p", label: "1080p (H.264)" }, { value: "720p", label: "720p (H.264)" }, { value: "540p", label: "540p (H.264)" }, { value: "480p", label: "480p (H.264)" }, { value: "hevc-1080p", label: "1080p HEVC (smaller)" }, { value: "hevc-2160p", label: "4K HEVC (smaller)" }, { value: "hevc-best", label: "Best HEVC" }, { value: "best", label: "Best quality" }, { value: "medium", label: "Medium quality" }, { value: "small", label: "Smallest file" }, ...(to === "mov" ? [{ value: "prores", label: "ProRes 422" }] : [])]} /></div>
            {#if engineReady}<Toggle label="Remove sound" bind:checked={videoMute} />{/if}
            <p class="help">Videos are never enlarged.</p>
          {/if}
          {#if tool === "audio-convert" || tool === "audio-merge" || tool === "audio-split" || tool === "video-audio"}
            {#if ["m4a", "aac", "mp3", "opus"].includes(to)}
              <PresetCards label="Quality" bind:value={audioQuality} onchange={() => { if (audioQuality === "custom") advancedOpen = true; }} options={audioCards} />
            {/if}
            {#if !audioOutputs.includes("mp3")}<p class="help">MP3 and Opus need Filewirl’s media engine, which this build doesn’t include.</p>{/if}
          {/if}
          {#if tool === "file-hashes" || tool === "hash-verify"}
            <p class="help">{tool === "file-hashes" ? "Saves a list that shasum, sha256sum and Filewirl can check later. SHA-256 is the safest choice; MD5 and SHA-1 only match older lists." : "Choose a .sha256, .md5 or SHA256SUMS list. The files it names are checked in the same folder."}</p>
          {/if}
          {#if tool === "duplicates"}
            <Toggle label="Also find pictures that look alike" bind:checked={similar} />
            {#if similar}<Segmented label="Likeness" bind:value={threshold} options={[{ value: 2, label: "Nearly identical" }, { value: 6, label: "Very similar" }, { value: 10, label: "Similar" }]} />{/if}
            <p class="help">Saves a list of duplicate groups. Nothing is deleted or moved.</p>
          {/if}
          {#if tool === "file-compare"}
            <Toggle label="Ignore spacing" bind:checked={compareSpace} />
            <Toggle label="Ignore letter case" bind:checked={compareCase} />
            <p class="help">Every byte is checked. Text files, and the words in documents and PDFs, are also compared line by line.</p>
          {/if}
          {#if tool === "file-split"}
            {#key resets}<SizeField label="Part size" bind:unit={partUnit} bind:value={partMb} units={[{ id: "MB", factor: 1 }, { id: "GB", factor: 1000 }]} min={0.001} max={1000000} help="1 MB is 1,000,000 bytes." />{/key}
            <Segmented label="Common part sizes" hideLabel bind:value={partMb} options={[{ value: 10, label: "10 MB" }, { value: 25, label: "25 MB", title: "Fits most email" }, { value: 100, label: "100 MB" }, { value: 650, label: "650 MB", title: "Fits a CD" }, { value: 2000, label: "2 GB" }, { value: 4000, label: "4 GB", title: "Fits FAT32 drives" }].map((o) => (files[0] && o.value * 1_000_000 >= files[0].report.bytes ? { ...o, disabled: true, title: "Larger than this file" } : o))} />
          {/if}
          {#if tool === "qr-create"}
            <Segmented label="Size" bind:value={qrSize} options={[{ value: 512, label: "512 px" }, { value: 1024, label: "1024 px" }, { value: 2048, label: "2048 px", title: "For print" }]} />
            <p class="help">Each non-empty line becomes its own QR code. Wi-Fi codes are named after the network, never the password.</p>
          {/if}
          {#if tool === "ocr"}
            <div class="input-row"><span aria-hidden="true">Language of the text</span><ChoiceSelect label="Language of the text" bind:value={ocrLanguage} options={ocrChoices} /></div>
            {#if hasPdf}
              <TextField label="Pages" bind:value={pageList} placeholder="All pages, or 1-3, 5" inputmode="numeric" />
              <TextField label="Password" type="password" autocomplete="off" placeholder="If a PDF has one" bind:value={password} />
            {/if}
            <p class="help">{to === "pdf" ? "The copy looks the same, and its words can be searched, selected and copied. Pages that already have text are kept as they are." : "Saves the words in reading order. Pages that already have text are used as they are."} Reading happens on this computer. Sharp, straight scans work best, so check names and numbers.</p>
          {/if}
          {#if tool === "pdf-text"}
            <TextField label="Pages" bind:value={pageList} placeholder="All pages, or 1-3, 5" inputmode="numeric" />
            <TextField label="Password" type="password" autocomplete="off" placeholder="If it has one" bind:value={password} />
            <p class="help">Saves the text that is stored in the PDF. For scanned pages, which hold pictures, use Read text in scans.</p>
          {/if}
          {#if tool === "pdf-sheets"}
            <Segmented label="Layout" bind:value={sheetLayout} options={[{ value: "sheet", label: "Pages per sheet" }, { value: "booklet", label: "Booklet" }]} />
            {#if sheetLayout === "sheet"}
              <Segmented label="Pages on each sheet" bind:value={perSheet} options={[2, 4, 6, 8, 9, 16].map((n) => ({ value: n, label: String(n) }))} />
            {/if}
            <Segmented label="Paper" bind:value={sheetPaper} options={[{ value: "a4", label: "A4" }, { value: "a3", label: "A3" }, { value: "letter", label: "Letter" }]} />
            <SliderField label="Space between pages" min={0} max={30} bind:value={sheetGap} defaultValue={5} unit="mm" />
            <Toggle label="Line round each page" bind:checked={sheetBorder} />
            <TextField label="Pages" bind:value={pageList} placeholder="All pages, or 1-3, 5" inputmode="numeric" />
            <TextField label="Password" type="password" autocomplete="off" placeholder="If it has one" bind:value={password} />
            <p class="help">{sheetLayout === "booklet" ? "Two pages on each side, ordered so the printed stack folds into a booklet. Print on both sides, flipping on the short edge. Blank places are added when the page count isn’t a multiple of four." : "Pages run left to right, then down, and the sheet turns to show them as large as it can."} Text stays text. Links, bookmarks and form fields are not carried over; what is filled in stays visible.</p>
          {/if}
          {#if tool === "pdf-crop"}
            <div class="field-grid">
              <Stepper compact label="Top" unit="mm" min={0} max={2000} defaultValue={0} bind:value={cropMm.top} />
              <Stepper compact label="Bottom" unit="mm" min={0} max={2000} defaultValue={0} bind:value={cropMm.bottom} />
              <Stepper compact label="Left" unit="mm" min={0} max={2000} defaultValue={0} bind:value={cropMm.left} />
              <Stepper compact label="Right" unit="mm" min={0} max={2000} defaultValue={0} bind:value={cropMm.right} />
            </div>
            <button type="button" class="crop-reset" onclick={cropWhite} disabled={!cropSizes.length || measuring || busy}>Trim white edges</button>
            <TextField label="Pages" bind:value={pageList} placeholder="All pages, or 1-3, 5" inputmode="numeric" />
            <p class="help">Drag the frame on a page, or type the margins. They are measured on the page as you see it. Cropping hides the trimmed edges but doesn’t delete what’s in them, so don’t use it to remove private content. Protected PDFs need unlocking first.</p>
          {/if}
          {#if tool === "video-mute"}
            <p class="help">Saves a silent copy beside the original. The picture isn’t re-encoded, so quality is unchanged and it’s quick. Works on MP4, MOV, M4V, 3GP, WebM and MKV; the sound is removed from the file, not just switched off.</p>
          {/if}
          {#if tool === "qr-read"}
            <p class="help">Finds every QR code in each picture and saves the text. Works best with sharp, straight shots.</p>
          {/if}
          {#if tool === "file-join"}
            <p class="help">Choose every numbered part (.001, .002…). If Split's .sha256 list is beside them, the result is checked against it.</p>
          {/if}
          {#if tool === "batch-rename"}
            <TextField label="Pattern" bind:value={pattern} />
            <div class="tokens" role="group" aria-label="Add to the pattern">
              {#each [["{name}", "Name"], ["{n}", "Number"], ["{date}", "Date"], ["{folder}", "Folder"]] as [token, label]}
                <button type="button" onclick={() => (pattern = pattern && !/[\s_-]$/.test(pattern) ? `${pattern}-${token}` : pattern + token)} disabled={pattern.includes(token)} title={token === "{date}" ? "The day the file was last changed" : token === "{folder}" ? "The folder the file is in" : undefined}>{label}</button>
              {/each}
            </div>
            <div class="field-grid">
              <TextField label="Find" bind:value={find} />
              <TextField label="Replace with" bind:value={replaceWith} />
            </div>
            {#if find}<Toggle label="Any letter case" bind:checked={findAnyCase} />{/if}
            <Segmented label="How to rename" bind:value={inPlace} options={[{ value: false, label: "Make renamed copies" }, { value: true, label: "Rename originals" }]} />
          {/if}
          {#if !(tool === "batch-rename" && inPlace)}
            <Segmented label="Save to" bind:value={destination} options={saveTo} />
            {#if destination === "folder"}<button class="crop-reset" onclick={folder}>{directory ? `Change ${directory.name}` : "Choose output folder"}</button>{/if}
          {/if}
          {#if hasAdvanced}
            <Advanced bind:open={advancedOpen}>
              {#if readsSettings.includes(tool) && csvLike}
                <div class="input-row"><span aria-hidden="true">Columns split by</span><ChoiceSelect label="Columns split by" bind:value={inputDelim} options={[{ value: "auto", label: `Automatic${tablePreview?.delimiter ? ` (${({ ",": "commas", ";": "semicolons", "|": "pipes", tab: "tabs", "\t": "tabs" } as Record<string, string>)[tablePreview.delimiter] ?? tablePreview.delimiter})` : ""}` }, ...delimiters.slice(0, 2), { value: "tab", label: "Tab" }, delimiters[2]]} /></div>
                <div class="input-row"><span aria-hidden="true">Text encoding</span><ChoiceSelect label="Text encoding" bind:value={readEncoding} options={[{ value: "auto", label: "Automatic" }, ...encodings]} /></div>
              {/if}
              {#if tool === "sheet-edit" && (to === "csv" || to === "tsv")}
                <div class="input-row"><span aria-hidden="true">Separate with</span><ChoiceSelect label="Separate with" bind:value={editDelim} options={[{ value: "keep", label: "Same as the original" }, ...delimiters.slice(0, 2), { value: "tab", label: "Tab" }, delimiters[2]]} /></div>
              {/if}
              {#if tool === "sheet-convert" && to === "csv"}
                <Segmented label="Separate with" bind:value={outDelim} options={delimiters} />
              {/if}
              {#if (tool === "data-convert" || tool === "data-format") && hasLayout && pretty && hasIndent}
                <Segmented label="Indent" bind:value={indent} options={[2, 4, 8].map((n) => ({ value: n, label: `${n} spaces` }))} />
              {/if}
              {#if tool === "text-encoding" || (textTarget && writesText.includes(tool))}
                <Segmented label="Line endings" bind:value={lineEndings} options={[{ value: "lf", label: "LF", title: "macOS and Linux" }, { value: "crlf", label: "CRLF", title: "Windows" }, ...(tool === "text-encoding" ? [{ value: "keep", label: "Keep" }] : [])]} help="LF suits macOS and Linux; CRLF suits Windows." />
              {/if}
              {#if (tool === "video-convert" && engineReady) || tool === "video-merge"}
                <div class="input-row"><span aria-hidden="true">Frame rate</span><ChoiceSelect label="Frame rate" bind:value={videoFps} options={[{ value: "keep", label: to === "gif" ? "12 per second" : tool === "video-merge" ? "Same as the first video" : "Keep original" }, ...[10, 15, 24, 30, 60].map((rate) => ({ value: String(rate), label: `${rate} per second` }))]} /></div>
              {/if}
              {#if tool === "video-convert" && engineReady}
                {#if fullVideo && to !== "gif" && codec !== "prores"}
                  {#if videoQuality === "custom"}<TextField label="Bitrate (kbps)" bind:value={videoBitrate} inputmode="numeric" placeholder="Such as 4000" error={videoBitrate && !(Number(videoBitrate) >= 100 && Number(videoBitrate) <= 100000) ? "Use 100 to 100,000 kbps." : ""} />{/if}
                  <p class="help">The codec follows the format you save as. The result lists the codecs that were written.</p>
                {/if}
                <AspectPicker label="Aspect ratio" bind:value={aspect} options={[{ value: "keep", label: "Original", ratio: null }, ...shapes.map(([id, w, h]) => ({ value: id, label: id, ratio: [w, h] as [number, number] }))]} />
                {#if aspect !== "keep"}
                  <Segmented label="Fit by" bind:value={aspectFit} options={[{ value: "crop", label: "Cropping the edges" }, { value: "pad", label: "Adding black bars" }]} />
                {/if}
                <Segmented label="Rotate" bind:value={videoRotate} options={[{ value: "0", label: "None" }, { value: "90", label: "90° right" }, { value: "180", label: "180°" }, { value: "270", label: "90° left" }]} />
                <Segmented label="Flip" bind:value={videoFlip} options={[{ value: "none", label: "None" }, { value: "horizontal", label: "Left to right" }, { value: "vertical", label: "Top to bottom" }]} />
                <Toggle label="Crop the picture" bind:checked={videoCropOn} />
                {#if videoCropOn}
                  <p class="help">Drag the frame on the video, or type the pixels to cut from each edge.</p>
                  <div class="field-grid">
                    <Stepper compact label="Top" unit="px" min={0} max={MAX_SIDE} defaultValue={0} bind:value={videoCrop.top} />
                    <Stepper compact label="Bottom" unit="px" min={0} max={MAX_SIDE} defaultValue={0} bind:value={videoCrop.bottom} />
                    <Stepper compact label="Left" unit="px" min={0} max={MAX_SIDE} defaultValue={0} bind:value={videoCrop.left} />
                    <Stepper compact label="Right" unit="px" min={0} max={MAX_SIDE} defaultValue={0} bind:value={videoCrop.right} />
                  </div>
                {/if}
              {/if}
              {#if tool === "video-gif-edit"}
                <div class="input-row"><span aria-hidden="true">Frame rate</span><ChoiceSelect label="Frame rate" bind:value={gifFps} options={[{ value: "keep", label: "Keep original" }, ...[5, 10, 15, 24].map((rate) => ({ value: String(rate), label: `At most ${rate} per second` }))]} /></div>
                <Segmented label="Colours" bind:value={gifColors} options={[256, 128, 64, 32].map((n) => ({ value: n, label: String(n) }))} />
              {/if}
              {#if tool === "audio-tags"}
                {#each moreTags as key}<TextField label={tagNames[key]} bind:value={() => tags[key] ?? "", (v) => (tags[key] = v)} placeholder={multi ? "Keep" : ""} />{/each}
              {/if}
              {#if tool === "audio-split" && audioQuality === "custom" && ["m4a", "aac", "mp3", "opus"].includes(to)}
                <div class="input-row"><span aria-hidden="true">Bitrate</span><ChoiceSelect label="Bitrate" bind:value={() => bitrateFor(bitrate), (v) => (bitrate = v)} options={bitrates} /></div>
              {/if}
              {#if (tool === "audio-convert" || tool === "video-audio") && !manyIntoOne}
                {#if engineReady}
                  <div class="input-row"><span aria-hidden="true">Speed</span><ChoiceSelect label="Speed" bind:value={speed} options={["0.5", "0.75", "1", "1.25", "1.5", "2", "3"].map((x) => ({ value: x, label: x === "1" ? "Unchanged" : `${x}×, same pitch` }))} /></div>
                {/if}
                <Toggle label="Shorten silences" bind:checked={removeSilence} />
                {#if removeSilence}
                  <Segmented label="Silence is below" bind:value={silenceDb} options={[{ value: -60, label: "-60 dB", title: "Near silent" }, { value: -45, label: "-45 dB", title: "Quiet room" }, { value: -30, label: "-30 dB", title: "Noisy room" }]} help="-45 dB suits a quiet room, -30 dB a noisy one." />
                  <Segmented label="Pauses longer than" bind:value={silenceSeconds} options={[0.3, 0.7, 1.5, 3].map((n) => ({ value: n, label: `${n} s` }))} />
                {/if}
              {/if}
              {#if tool === "audio-convert" || tool === "audio-merge" || tool === "video-audio"}
                {#if ["m4a", "aac", "mp3", "opus"].includes(to) && audioQuality === "custom"}
                  <div class="input-row"><span aria-hidden="true">Bitrate</span><ChoiceSelect label="Bitrate" bind:value={() => bitrateFor(bitrate), (v) => (bitrate = v)} options={bitrates} /></div>
                {/if}
                {#if !manyIntoOne}
                  <Toggle label="Normalise loudest peak to -1 dB" bind:checked={normalize} disabledReason={loudness !== "off" ? "The loudness target sets the level." : ""} />
                {/if}
                <SliderField label="Volume" min={-30} max={20} bind:value={gain} defaultValue={0} unit="dB" disabledReason={loudness !== "off" ? "The loudness target sets the level." : normalize && !manyIntoOne ? "Normalising sets the level." : ""} valuetext={(v) => `${v > 0 ? "+" : ""}${v} decibels`} />
                <Segmented label="Channels" bind:value={channels} options={[{ value: "keep", label: "Keep" }, { value: "1", label: "Mono" }, { value: "2", label: "Stereo" }]} />
                <Segmented label="Sample rate" bind:value={sampleRate} options={[{ value: "keep", label: "Keep" }, ...sampleRates.map((r) => ({ value: r, label: `${Number(r) / 1000} kHz` }))]} />
                {#if !manyIntoOne}
                  <Stepper label="Fade in" unit="s" min={0} max={600} step={0.5} defaultValue={0} bind:value={fadeIn} />
                  <Stepper label="Fade out" unit="s" min={0} max={600} step={0.5} defaultValue={0} bind:value={fadeOut} />
                {/if}
              {/if}
              {#if tool === "qr-create"}
                <Segmented label="Error correction" bind:value={qrLevel} options={[{ value: "low", label: "Low", title: "Holds the most text" }, { value: "medium", label: "Medium" }, { value: "quartile", label: "Quartile" }, { value: "high", label: "High", title: "Survives damage or a logo" }]} help="Higher levels survive damage but hold less text." />
              {/if}
              {#if tool === "batch-rename"}
                {#if pattern.includes("{n}")}
                <Segmented label="Number files by" bind:value={numberOrder} options={[{ value: "list", label: "List order" }, { value: "name", label: "Name" }, { value: "date", label: "Date", title: "Oldest first" }]} />
                <Stepper label="Start at" min={0} max={999999} defaultValue={1} bind:value={startNumber} />
                <Stepper label="Count by" min={1} max={1000} defaultValue={1} bind:value={numberStep} />
                <Segmented label="Digits" bind:value={digits} options={[0, 2, 3, 4].map((d) => ({ value: d, label: d === 0 ? "Auto" : `${"0".repeat(d - 1)}1` }))} />
                {/if}
                <Segmented label="Spaces" bind:value={nameSpaces} options={[{ value: "keep", label: "Keep" }, { value: "dash", label: "Dash" }, { value: "underscore", label: "Underscore" }, { value: "remove", label: "Remove" }]} />
                <Stepper label="Cut from the start" unit="letters" min={0} max={200} defaultValue={0} bind:value={dropStart} />
                <Stepper label="Cut from the end" unit="letters" min={0} max={200} defaultValue={0} bind:value={dropEnd} />
                <Segmented label="Letter case" bind:value={letterCase} options={[{ value: "keep", label: "Keep" }, { value: "lower", label: "lower case" }, { value: "upper", label: "UPPER CASE" }, { value: "title", label: "Title Case" }]} />
              {/if}
              {#if nameShown}
                <TextField label="File name" bind:value={name} placeholder="Automatic" maxlength={200} />
              {/if}
            </Advanced>
          {/if}
        </fieldset>
          </div>
          {#if saved}
            <div bind:this={savedCard}>
              <ResultView
                outputs={saved.outputs}
                size={`${formatBytes(saved.outputs.reduce((s, o) => s + o.bytes, 0))}${saved.outputs.some((o) => o.directory) ? " · folder" : ""}`}
                change={sizeChange ?? ""}
                notices={saved.notices}
                failures={saved.failures}
                onopen={(id) => access("open_result", id)}
                onreveal={(id) => access("reveal_result", id)}
                onagain={() => (saved = null)}
              >
                {#snippet preview()}
                  {#if resultMedia}
                    {#key resultMedia.id}
                      <MediaPreview id={resultMedia.id} name={resultMedia.name} video={resultMedia.video} picture={resultMedia.picture} mode="result" {active} />
                    {/key}
                  {/if}
                  {#if resultDocument?.format}
                    {#key resultDocument.id}<DocumentPreview id={resultDocument.id} name={resultDocument.name} format={resultDocument.format} />{/key}
                  {/if}
                  {#if saved?.preview?.length && tool === "archive-test"}
                    <ul class="files-results duplicates-list">{#each saved.preview.slice(0, 100) as [file, note]}<li><span>{file}</span><small>{note}</small></li>{/each}</ul>
                  {/if}
                {/snippet}
              </ResultView>
            </div>
          {/if}
        </SettingsPanel>
      {/snippet}
      {#snippet wsFooter()}
      <ToolActionBar {tool} failure={error} partialNote={saved?.failures?.length ? status : ""} primaryLabel={runLabel} primaryDisabled={!!problem} {busy} count={files.length} outputSummary={to ? formatLabel(to) : ""} {status} problem={files.length ? problem : ""} progress={completed} progressMax={busy && total > 1 ? total : 0} progressLabel={stage === "encoding" && previewKinds.includes(tool) && total === 1000 ? `${Math.floor(completed / 10)}%` : ""} onprimary={confirmRun} oncancel={cancel} />
      {/snippet}
    </ToolWorkspace>
  {/if}
{/if}
<p class="pdf-status sr-only" role="status" aria-live="polite">{status}</p>

<style>
  .stage-switch { flex: none; max-width: 260px; }
  .answer { display: flex; flex-direction: column; gap: 12px; flex: 1 1 auto; min-height: 0; }
  .tokens { display: flex; flex-wrap: wrap; gap: 6px; }
  .tokens button { min-height: 28px; padding: 0 10px; border: 0; border-radius: 999px; background: color-mix(in srgb, var(--fw-accent) 12%, transparent); color: var(--fw-ink); font: inherit; font-size: var(--t-xs); font-weight: 600; cursor: pointer; }
  .tokens button:hover:not(:disabled) { background: color-mix(in srgb, var(--fw-accent) 22%, transparent); }
  .tokens button:disabled { opacity: .5; cursor: default; }
  .split-plan { display: grid; gap: 12px; }
  .split-plan ol { display: flex; flex-wrap: wrap; gap: 6px; margin: 0; padding: 0; list-style: none; }
  .split-plan li { padding: 14px 10px; border-radius: var(--r-sm, 8px); background: var(--fw-panel); box-shadow: inset 0 0 0 1px var(--hairline); font-size: var(--t-xs); font-weight: 600; font-variant-numeric: tabular-nums; }
  .split-plan li.last { opacity: .7; }
  .edit-group { gap: 6px; }
  .edit-col { margin: 0; min-height: 32px; }
  .cut-add { display: grid; grid-template-columns: minmax(0, 1fr) auto; gap: 8px; align-items: end; }
  .cut-add button { min-height: 36px; padding: 0 14px; border: 1px solid var(--card-border, var(--hairline)); border-radius: var(--r-md, 10px); background: var(--fw-panel); color: var(--fw-ink); font: inherit; font-size: var(--t-sm, 13px); font-weight: 600; cursor: pointer; }
  .cut-add button:hover:not(:disabled) { background: var(--hover); }
  .cut-add button:disabled { color: var(--fw-muted); cursor: default; }
  .cut-list { display: flex; flex-wrap: wrap; gap: 6px; margin: 0; padding: 0; list-style: none; }
  .cut-list li { display: inline-flex; align-items: center; gap: 2px; padding-left: 10px; border: 1px solid var(--card-border, var(--hairline)); border-radius: 999px; font-size: var(--t-sm, 13px); font-variant-numeric: tabular-nums; }
  .cut-list button { min-width: 28px; min-height: 28px; padding: 0; border: 0; border-radius: 999px; background: transparent; color: var(--fw-muted); cursor: pointer; }
  .cut-list button:hover { background: var(--hover); color: var(--fw-ink); }

  .set-aside { display: flex; flex-wrap: wrap; gap: 4px 12px; align-items: center; margin: 0 30px 16px; padding: 10px 14px; border: 1px solid var(--line); border-radius: 10px; font-size: 13px; color: var(--muted); }
  :global(.files-tools > .tool-action-bar) { grid-column: 1 / -1; }

  /* Master layout: on a window of ordinary size the workspace fills it. The preview and the settings
     scroll on their own, and the action bar stays at the bottom edge instead of under long content. */
  @media (min-width: 761px) and (min-height: 560px) {
    :global(main:has(> div > div > .files-tools)) { height: 100dvh; overflow: hidden; }
    :global(main > div:has(> div > .files-tools)),
    :global(main > div > div:has(> .files-tools)) { display: flex; flex: 1; flex-direction: column; min-height: 0; }
    :global(main > div > div:has(> .files-tools) > :not(.files-tools)) { flex: none; }
    :global(.files-tools.with-preview > section) { max-height: none; }
    :global(.files-tools > section) { overflow: auto; overscroll-behavior: contain; }
    .set-aside { margin-inline: 24px; }
    /* The loaded files read as one slim row: label, a few files, then the actions. */
    :global(.files-list:not(.expanded)) { display: flex; align-items: center; gap: 12px; padding: 8px 14px; }
    :global(.files-list:not(.expanded) .files-dock-head) { display: contents; }
    :global(.files-list:not(.expanded) .files-dock-head > div:first-child) { flex: none; display: flex; gap: 8px; align-items: baseline; }
    :global(.files-list:not(.expanded) .files-dock-head > div:last-child) { order: 3; margin-left: auto; }
    :global(.files-list:not(.expanded) .files-compact) { order: 2; flex: 1; padding-top: 0; min-width: 0; }
    :global(.files-tools > .tool-action-bar) { margin: 0 -24px; }
  }
</style>
