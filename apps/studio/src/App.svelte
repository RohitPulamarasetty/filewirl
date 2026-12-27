<script lang="ts">
  import { intoView } from "./intoView";
  import SliderField from "./SliderField.svelte";
  import DropStart from "./DropStart.svelte";
  import PresetChoice from "./PresetChoice.svelte";
  import { tools } from "./tools";
  import ToolCatalog from "./ToolCatalog.svelte";
  import FormatPicker, { type FormatChoice } from "./FormatPicker.svelte";
  import OperationIcon from "./OperationIcon.svelte";
  import toolRegistry from "./toolRegistry.json";
  import ImagesPdfWorkspace from "./ImagesPdfWorkspace.svelte";
  import CombineWorkspace from "./CombineWorkspace.svelte";
  import SplitWorkspace from "./SplitWorkspace.svelte";
  import type { SearchParams } from "./search";
  import AnimationWorkspace from "./AnimationWorkspace.svelte";
  import MetadataPanel from "./MetadataPanel.svelte";
  import type { MetadataPolicy, MetadataReport } from "./metadata";
  import PalettePanel from "./PalettePanel.svelte";
  import type { Palette } from "./palette";
  import { revealAppearance } from "../../../website/appearance-reveal.js";
  import AnchorPicker from "./AnchorPicker.svelte";
  import Toggle from "./controls/Toggle.svelte";
  import Segmented from "./controls/Segmented.svelte";
  import Stepper from "./controls/Stepper.svelte";
  import ColorField from "./controls/ColorField.svelte";
  import SizeField from "./controls/SizeField.svelte";
  import TextField from "./controls/TextField.svelte";
  import AspectPicker from "./controls/AspectPicker.svelte";
  import ChoiceSelect from "./ChoiceSelect.svelte";
  import PanelHandle from "./PanelHandle.svelte";
  import PreviewZoom from "./PreviewZoom.svelte";
  import ImageViewer from "./ImageViewer.svelte";
  import ImageThumbnail from "./ImageThumbnail.svelte";
  import {
    requestPreview,
    clearPreviewCache,
    runPreviewOperation,
  } from "./previewClient";
  import CropPreview from "./CropPreview.svelte";
  import RedactPreview, { type Area } from "./RedactPreview.svelte";
  import NavIcon from "./NavIcon.svelte";
  import Sidebar from "./shell/Sidebar.svelte";
  import Home from "./pages/Home.svelte";
  import { formatBytes } from "./pdfPages";
  import TopBar, { type Crumb } from "./shell/TopBar.svelte";
  import { applyScale, clampScale, isMac, maxScale, minScale, modKey, savedScale, scaleShortcut, stepScale } from "./interfaceScale";
  import ChecksumWorkspace from "./ChecksumWorkspace.svelte";
  import PdfToolsWorkspace, { type PdfSaveRecord } from "./PdfToolsWorkspace.svelte";
  import FilesWorkspace, { type FileSaveRecord } from "./FilesWorkspace.svelte";
  import ToolWorkspace from "./workspace/ToolWorkspace.svelte";
  import ToolHeader from "./workspace/ToolHeader.svelte";
  import FileTray from "./workspace/FileTray.svelte";
  import SettingsPanel from "./workspace/SettingsPanel.svelte";
  import type { ManagerItem } from "./FileManager.svelte";
  import ToolActionBar from "./ToolActionBar.svelte";
  import { fileFamilies, familyForCategory, familyForIndex, formatLabel, imageInputs } from "./files";
  import HistoryWorkspace, { type HistoryEntry, type HistoryView } from "./HistoryWorkspace.svelte";
  import { type Destination } from "./ToolSearch.svelte";
  import CommandPalette from "./CommandPalette.svelte";
  import { mostUsed, resetToolPrefs, toolPrefs, noteUse, POPULAR } from "./toolPrefs.svelte";
  import { onMount, tick, untrack } from "svelte";
  import { version as appVersion } from "../package.json";
  import { updates, loadUpdates, dismissRelease, remindLater, openPage, pendingRelease, megabytes } from "./updates.svelte";
  import UpdatePanel from "./UpdatePanel.svelte";
  import SupportButtons from "./SupportButtons.svelte";
  import ConfirmDialog from "./ConfirmDialog.svelte";
  import Toaster from "./Toaster.svelte";
  import { notify, dismissKey, showWork } from "./toast.svelte";
  import { allowSupportNote, supportNoteAllowed } from "./support";
  import { ask } from "./dialog.svelte";
  import { chooseOutputDefault, clearOutputDefault, loadOutputDefault, outputDefault } from "./outputDefault.svelte";
  import { resetAllSettings } from "./resetSettings";
  import { diagnostics } from "./diagnostics";
  import DesktopSettings from "./DesktopSettings.svelte";
  import PerformancePanel from "./PerformancePanel.svelte";
  import Onboarding from "./Onboarding.svelte";
  import { showWelcome } from "./welcome.svelte";
  import { loadPerformance, performance as performanceState } from "./performance.svelte";
  import { invoke as native, Channel } from "@tauri-apps/api/core";
  import LookPicker from "./LookPicker.svelte";
  import { NEUTRAL, sameTone, type Tone } from "./imageLooks";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import logo from "../../../assets/brand/filewirl-192.png";
  type GifTransparency =
    | { mode: "preserve" }
    | { mode: "threshold"; cutoff: number }
    | { mode: "matte" };
  type WebpCompression = "lossless" | "lossy";
  type PngCompression = "fast" | "balanced" | "high";
  type Format = "webp" | "png" | "jpeg" | "avif" | "jxl" | "heic" | "tiff" | "bmp" | "ico" | "gif";
  type IconImage = {
    width: number;
    height: number;
    bit_depth: number;
    encoding: string;
    selected: boolean;
  };
  type FileItem = {
    id: string;
    name: string;
    info: {
      icon_images?: IconImage[];
      format: Format | "svg";
      width: number;
      height: number;
      bytes: number;
      alpha: boolean;
      icc: boolean;
      editable: boolean;
    };
  };
  type EditedPreview = {
    webp_compression?: WebpCompression | null;
    quality?: number | null;
    gif_transparency?: GifTransparency | null;
    icon_images?: IconImage[];
    png_compression?: PngCompression | null;
    dpi?: number | null;
    input_id: string;
    width: number;
    height: number;
    bytes: number;
    image: string | null;
    metadata_retained: string[];
  };
  type ResultItem = {
    webp_compression?: WebpCompression | null;
    quality?: number | null;
    gif_transparency?: GifTransparency | null;
    icon_images?: IconImage[];
    png_compression?: PngCompression | null;
    dpi?: number | null;
    metadata_retained?: string[];
    id: string;
    name: string;
    input_name: string;
    input_id: string;
    bytes: number;
    width: number;
    height: number;
  };
  type Receipt = {
    results: ResultItem[];
    failures: { input_id: string; name: string; message: string }[];
    cancelled: boolean;
  };
  type ImageDropUpdate =
    | { state: "hover"; count: number }
    | { state: "leave" | "loading" | "cancelled" }
    | { state: "accepted"; files: FileItem[]; pdfs: number; others?: number; skipped: string[] }
    | { state: "pdfs"; count: number; others?: number; skipped: string[] }
    | { state: "files"; count: number; skipped: string[] }
    | { state: "failed"; message: string };
  let dropReady = $state(false);
  /** PDFs chosen or dropped alongside images; the PDF workspace takes them when opened. */
  let waitingPdfs = $state(0);
  /** Documents, sheets, audio and other files chosen alongside images or PDFs. */
  let waitingFiles = $state(0);
  let filesArriving = $state(false);
  let filesSelection = $state<{ name: string; format: string }[]>([]);
  let filesWorkspace = $state<ReturnType<typeof FilesWorkspace>>();
  /** Opens the file tools for files that came from Home or the file manager. */
  function openFiles() {
    navigateTool(fileFamilies[0].index);
    filesArriving = true;
  }
  /** Files in the last selection that Filewirl cannot open. */
  let skippedNote = $state("");
  function noteSkipped(names: string[], announce = true) {
    skippedNote = !names.length ? "" : `${names.slice(0, 3).join(", ")}${names.length > 3 ? ` and ${names.length - 3} more` : ""} ${names.length === 1 ? "was left out: it’s damaged" : "were left out: they’re damaged"} or not a supported type.`;
    if (names.length && announce) notify("warning", names.length === 1 ? "1 file was left out" : `${names.length} files were left out`, skippedNote, "skipped");
  }
  let dropSmoke = $state(false);
  let dropState = $state<"idle" | "hover" | "loading">("idle");
  let dropCount = $state(0);
  let files = $state<FileItem[]>([]);
  /** Formats in the current selection, so search can rank tools that open them first. */
  const selectedFormats = $derived([...new Set(files.map((f) => f.info.format))]);
  let selectedId = $state("");
  let results = $state<ResultItem[]>([]);
  let failures = $state<Receipt["failures"]>([]);
  let format = $state<Format>("webp");
  let colourPolicy = $state<"preserve" | "srgb">("preserve");
  const formatLabels: Record<Format, string> = {
    webp: "WebP",
    png: "PNG",
    jpeg: "JPEG",
    avif: "AVIF",
    jxl: "JPEG XL",
    heic: "HEIC",
    tiff: "TIFF",
    bmp: "BMP",
    ico: "ICO",
    gif: "GIF",
  };
  /** macOS provides the system HEIC encoder Filewirl uses. */
  const onMac = typeof navigator !== "undefined" && /Mac/.test(navigator.userAgent);
  /** Output formats for the format picker, grouped and described briefly. */
  const outputChoices: FormatChoice[] = [
    { value: "jpeg", label: "JPEG", group: "Common", description: "Best for photographs.", keywords: "jpg jpe", recommended: true },
    { value: "png", label: "PNG", group: "Common", description: "Lossless, with transparency.", recommended: true },
    { value: "webp", label: "WebP", group: "Common", description: "Efficient files for the web.", recommended: true },
    { value: "gif", label: "GIF", group: "Common", description: "Simple graphics, up to 256 colours." },
    { value: "avif", label: "AVIF", group: "Modern", description: "Modern, very small files.", keywords: "av1 heif", recommended: true },
    { value: "jxl", label: "JPEG XL", group: "Modern", description: "Lossless, smaller than PNG for photos.", keywords: "jxl jpegxl lossless" },
    // HEIC is written by the operating system's encoder, available on macOS.
    ...(onMac ? [{ value: "heic", label: "HEIC", group: "Modern", description: "Apple photo format, small files.", keywords: "heif hif iphone apple" }] : []),
    { value: "tiff", label: "TIFF", group: "Professional", description: "Lossless files for print and archiving.", keywords: "tif" },
    { value: "bmp", label: "BMP", group: "Professional", description: "Uncompressed bitmap.", keywords: "bitmap" },
    { value: "ico", label: "ICO", group: "Icons", description: "Windows and website icons.", keywords: "icon favicon" },
  ];
  const formatHelp: Record<Format, string> = {
    webp: "Small files for the web, with transparency.",
    png: "Sharp, exact pixels with transparency.",
    jpeg: "Small photo files. Quality is adjustable.",
    avif: "Very small files with transparency.",
    jxl: "Exact pixels with transparency, in a modern format.",
    heic: "Small photos with transparency. Made by macOS.",
    tiff: "Exact pixels for print and archives.",
    bmp: "Plain uncompressed pictures.",
    ico: "Icons up to 256 px.",
    gif: "Up to 256 colours. Colours may change.",
  };
  /** The chosen format has no place for a photo's colour profile, so its colours are converted instead. */
  const profileLost = $derived(
    ["bmp", "ico", "gif", "avif", "jxl", "heic"].includes(format) && colourPolicy === "preserve" && files.some((f) => f.info.icc),
  );
  const colourOut = $derived(profileLost ? "srgb" : colourPolicy);
  const exportBlocked = $derived(colourOut === "srgb" && files.some((f) => f.info.icc && !f.info.editable));
  const profileProblem = $derived(
    exportBlocked ? `${files.find((f) => f.info.icc && !f.info.editable)?.name} has a colour profile that can’t be converted to sRGB. Choose ${profileLost ? "JPEG, PNG, WebP or TIFF" : "Keep original"} instead.` : "",
  );
  let width = $state(1200);
  const commonSizes = [1920, 1280, 800];
  let resize = $state(false);
  let resizeMode = $state<"width" | "fit" | "exact" | "percent">("width");
  let height = $state(1200);
  let percent = $state(50);
  let allowUpscale = $state(false);
  let cropping = $state(false);
  // Areas to hide are drawn per image; style and strength apply to all of them.
  let redacting = $state(false);
  let redactStyle = $state<"pixelate" | "blur" | "fill">("pixelate");
  let redactStrength = $state(50);
  let redactAreas = $state<Record<string, Area[]>>({});
  let redactSelected = $state<number | null>(null);
  const redactCount = $derived(
    files.reduce((n, f) => n + (redactAreas[f.id]?.length ?? 0), 0),
  );
  function redactionsFor(id: string) {
    return redacting
      ? (redactAreas[id] ?? []).map((a) => ({
          ...a,
          style: redactStyle,
          strength: redactStrength,
          colour: [0, 0, 0],
        }))
      : [];
  }
  function addRedaction() {
    const file = files.find((f) => f.id === selectedId);
    if (!file) return;
    const list = redactAreas[file.id] ?? [];
    if (list.length >= 64) return;
    const w = Math.max(4, Math.round(file.info.width / 4)),
      h = Math.max(4, Math.round(file.info.height / 4));
    redactAreas[file.id] = [
      ...list,
      { x: Math.round((file.info.width - w) / 2), y: Math.round((file.info.height - h) / 2), width: w, height: h },
    ];
    redactSelected = list.length;
  }
  let cropX = $state(0),
    cropY = $state(0),
    cropWidth = $state(1),
    cropHeight = $state(1);
  const cropRatios: Record<string, [number, number]> = {
    "1:1": [1, 1],
    "4:3": [4, 3],
    "3:4": [3, 4],
    "3:2": [3, 2],
    "2:3": [2, 3],
    "16:9": [16, 9],
    "9:16": [9, 16],
  };
  let cropAspect = $state("free");
  const cropRatio = $derived(cropRatios[cropAspect] ?? null);
  const cropValid = $derived(
    !cropping ||
      ([cropX, cropY, cropWidth, cropHeight].every(Number.isInteger) &&
        cropX >= 0 &&
        cropY >= 0 &&
        cropWidth > 0 &&
        cropHeight > 0 &&
        (!cropRatio ||
          cropWidth * cropRatio[1] === cropHeight * cropRatio[0]) &&
        files.every(
          (f) =>
            cropX + cropWidth <= f.info.width &&
            cropY + cropHeight <= f.info.height,
        )),
  );
  function applyCropAspect() {
    if (!cropRatio || !files.length) return;
    const w = Math.min(...files.map((f) => f.info.width));
    const h = Math.min(...files.map((f) => f.info.height));
    const units = Math.floor(Math.min(w / cropRatio[0], h / cropRatio[1]));
    if (units < 1) return;
    cropWidth = units * cropRatio[0];
    cropHeight = units * cropRatio[1];
    cropX = Math.floor((w - cropWidth) / 2);
    cropY = Math.floor((h - cropHeight) / 2);
  }
  function syncCropSize(dimension: "width" | "height") {
    if (!cropRatio || !files.length) return;
    const available = Math.floor(
      Math.min(
        ...files.map((f) =>
          Math.min(
            (f.info.width - cropX) / cropRatio[0],
            (f.info.height - cropY) / cropRatio[1],
          ),
        ),
      ),
    );
    const requested = Math.floor(
      dimension === "width"
        ? cropWidth / cropRatio[0]
        : cropHeight / cropRatio[1],
    );
    if (!Number.isFinite(requested) || available < 1) return;
    const units = Math.max(1, Math.min(available, requested));
    cropWidth = units * cropRatio[0];
    cropHeight = units * cropRatio[1];
  }
  function resetCrop() {
    cropAspect = "free";
    cropX = 0;
    cropY = 0;
    cropWidth = Math.min(...files.map((f) => f.info.width));
    cropHeight = Math.min(...files.map((f) => f.info.height));
  }
  function toggleCrop() {
    if (cropping) {
      after = false;
      comparing = false;
      resetCrop();
    }
  }
  let canvasEnabled = $state(false);
  let canvasWidth = $state(1200),
    canvasHeight = $state(1200);
  let canvasAnchor = $state("center");
  let canvasTransparent = $state(true),
    canvasColour = $state("#ffffff");
  let borderEnabled = $state(false),
    borderWidth = $state(16),
    borderColour = $state("#ffffff");
  let metadataOpen = $state(false),
    metadataSource = $state("original"),
    metadataLoading = $state(false);
  let metadataPolicy = $state<MetadataPolicy>({
    authorship: false,
    camera: false,
    capture_time: false,
    location: false,
  });
  let metadataResult = $state<MetadataReport | null>(null),
    metadataResultId = $state("");
  let metadataButton = $state<HTMLButtonElement>();
  const metadataKept = $derived(Object.values(metadataPolicy).some(Boolean));
  const metadataLabels = $derived(
    [
      metadataPolicy.authorship ? "authorship" : "",
      metadataPolicy.camera ? "camera details" : "",
      metadataPolicy.capture_time ? "capture dates" : "",
      metadataPolicy.location ? "GPS and its timestamps" : "",
    ]
      .filter(Boolean)
      .join(", "),
  );
  const metadataBlocked = $derived(
    (format === "bmp" || format === "ico" || format === "gif" || format === "avif" || format === "jxl" || format === "heic") && metadataKept,
  );
  $effect(() => {
    if (metadataSource === "saved" && !output) metadataSource = "original";
  });
  $effect(() => {
    if (metadataResultId && metadataTarget !== metadataResultId) {
      metadataResult = null;
      metadataResultId = "";
    }
  });
  let paletteOpen = $state(false),
    paletteSource = $state("original"),
    paletteSize = $state(5);
  let paletteResult = $state<Palette | null>(null),
    paletteLoading = $state(false),
    paletteResultId = $state("");
  $effect(() => {
    if (paletteSource === "saved" && !output) paletteSource = "original";
  });
  $effect(() => {
    if (paletteResultId && paletteTarget !== paletteResultId) {
      paletteResult = null;
      paletteResultId = "";
    }
  });
  type OutputFolder = { id: string; name: string };
  let outputMode = $state("originals"),
    outputFolder = $state<OutputFolder | null>(null);
  let namingEnabled = $state(false),
    nameTemplate = $state("{name}-edited"),
    nameIndex = $state(1);
  const namingValid = $derived(
    !namingEnabled ||
      (nameTemplate.trim().length > 0 &&
        new TextEncoder().encode(nameTemplate).length <= 240 &&
        !/[\x00-\x1f\x7f/\\<>:"|?*]/.test(nameTemplate) &&
        !nameTemplate
          .replace(/\{(?:name|width|height|format|n)\}/g, "image")
          .match(/[{}]/) &&
        !/[. ]$/.test(nameTemplate) &&
        Number.isInteger(nameIndex) &&
        nameIndex >= 1 &&
        nameIndex + files.length - 1 <= 1000000),
  );
  let imageWatermarkEnabled = $state(false),
    watermarkImage = $state<FileItem | null>(null);
  let imageMarkWidth = $state(20),
    imageMarkOpacity = $state(80),
    imageMarkMargin = $state(24);
  let imageMarkAnchor = $state("bottom_right"),
    imageMarkUpscale = $state(false);
  const imageMarkValid = $derived(
    !imageWatermarkEnabled ||
      (!!watermarkImage &&
        Number.isInteger(imageMarkWidth) &&
        imageMarkWidth >= 1 &&
        imageMarkWidth <= 100 &&
        Number.isInteger(imageMarkOpacity) &&
        imageMarkOpacity >= 1 &&
        imageMarkOpacity <= 100 &&
        Number.isInteger(imageMarkMargin) &&
        imageMarkMargin >= 0 &&
        imageMarkMargin <= 16384),
  );
  let textWatermarkEnabled = $state(false);
  let watermarkText = $state("");
  let watermarkSize = $state(32),
    watermarkOpacity = $state(80),
    watermarkMargin = $state(24);
  let watermarkAnchor = $state("bottom_right"),
    watermarkColour = $state("#ffffff");
  let watermarkAngle = $state(0), watermarkRepeat = $state(false), watermarkGap = $state(80);
  let imageMarkAngle = $state(0), imageMarkRepeat = $state(false), imageMarkGap = $state(80);
  const watermarkValid = $derived(
    !textWatermarkEnabled ||
      (watermarkText.trim().length > 0 &&
        new TextEncoder().encode(watermarkText).length <= 2048 &&
        [...watermarkText].length <= 512 &&
        watermarkText
          .replaceAll("\r\n", "\n")
          .replaceAll("\r", "\n")
          .split("\n").length <= 8 &&
        Number.isInteger(watermarkSize) &&
        watermarkSize >= 8 &&
        watermarkSize <= 512 &&
        Number.isInteger(watermarkOpacity) &&
        watermarkOpacity >= 1 &&
        watermarkOpacity <= 100 &&
        Number.isInteger(watermarkMargin) &&
        watermarkMargin >= 0 &&
        watermarkMargin <= 16384),
  );
  function rgba(value: string, transparent = false) {
    return [
      ...[1, 3, 5].map((i) => parseInt(value.slice(i, i + 2), 16)),
      transparent ? 0 : 255,
    ];
  }
  let adjusting = $state(false);
  let grayscale = $state(false);
  let exposure = $state(0);
  let contrast = $state(0);
  let saturation = $state(0);
  let sharpen = $state(0);
  let denoise = $state(0);
  let autoLevels = $state(false);
  let temperature = $state(0), tint = $state(0), vibrance = $state(0);
  let highlights = $state(0), shadows = $state(0), sepia = $state(0);
  let straighten = $state(0);
  const tone = $derived<Tone>({ exposure, contrast, highlights, shadows, temperature, tint, saturation, vibrance, sepia, grayscale });
  function setTone(next: Tone) {
    ({ exposure, contrast, highlights, shadows, temperature, tint, saturation, vibrance, sepia, grayscale } = next);
  }
  let background = $state("#ffffff");
  function resetAdjustments() {
    setTone(NEUTRAL);
    sharpen = 0;
    denoise = 0;
    autoLevels = false;
  }
  let quality = $state(85);
  let avifQuality = $state(70);
  let heicQuality = $state(80);
  let webpCompression = $state<WebpCompression>("lossless");
  let webpQuality = $state(80);
  /** Real encoder values behind the named choices; each format's default is its middle one. */
  const qualityPresets = (low: number, middle: number, high: number) => [
    { value: low, label: "Small", note: `Smallest file; some detail is lost (quality ${low}).` },
    { value: middle, label: "Balanced", note: `Good looks at a modest size (quality ${middle}).` },
    { value: high, label: "Best", note: `Closest to the original, larger file (quality ${high}).` },
  ];
  // Photos that were already lossy grow when stored losslessly (a JPEG can
  // become a WebP several times larger), so WebP follows the selection until
  // the person picks a compression themselves.
  const photographic = new Set(["jpeg", "heif", "avif", "jp2"]);
  let webpChosen = $state(false);
  const photoSelection = $derived(
    files.length > 0 && files.every((f) => photographic.has(f.info.format)),
  );
  $effect(() => {
    if (webpChosen || imageToolId === "compress") return;
    const lossy = photoSelection;
    webpCompression = lossy ? "lossy" : "lossless";
    if (lossy) webpQuality = 80;
  });
  const webpQualityValid = $derived(
    format !== "webp" ||
      webpCompression !== "lossy" ||
      (Number.isInteger(webpQuality) && webpQuality >= 1 && webpQuality <= 100),
  );
  let pngCompression = $state<PngCompression>("fast");
  /** Print resolution for JPEG/PNG; pixels are never resampled. */
  let dpiEnabled = $state(false);
  let dpi = $state(300);
  const dpiValid = $derived(
    !dpiEnabled || !(format === "jpeg" || format === "png") ||
      (Number.isInteger(dpi) && dpi >= 1 && dpi <= 10000),
  );
  let gifAlpha = $state<"preserve" | "threshold" | "matte">("threshold");
  let gifCutoff = $state(128);
  const gifAlphaValid = $derived(
    format !== "gif" ||
      gifAlpha !== "threshold" ||
      (Number.isInteger(gifCutoff) && gifCutoff >= 1 && gifCutoff <= 255),
  );
  let iconSizes = $state("16,32,48,64,128,256");
  const iconSizeValues = $derived(
    iconSizes.split(",").map((size) => Number(size.trim())),
  );
  const iconSizesValid = $derived(
    format !== "ico" ||
      (iconSizeValues.length >= 1 &&
        iconSizeValues.length <= 16 &&
        iconSizeValues.every(
          (size) => Number.isInteger(size) && size >= 1 && size <= 256,
        ) &&
        new Set(iconSizeValues).size === iconSizeValues.length),
  );
  let targetEnabled = $state(false);
  let targetKB = $state(100);
  let minQuality = $state(40);
  const targetSupported = $derived(
    format === "jpeg" || format === "avif" || (format === "webp" && webpCompression === "lossy"),
  );
  const maximumQuality = $derived(format === "webp" ? webpQuality : format === "avif" ? avifQuality : quality);
  const targetBytes = $derived(Math.round(targetKB * 1000));
  $effect(() => {
    if (minQuality > maximumQuality) minQuality = maximumQuality;
  });
  let allowDownscale = $state(false);
  let rotate = $state(0);
  let flipH = $state(false);
  let flipV = $state(false);
  let busy = $state(false);
  let choosing = $state(false);
  let status = $state("Choose a few images to begin.");
  let error = $state("");
  let inputPreview = $state<string | null>(null);
  let outputPreview = $state<string | null>(null);
  let previewLoading = $state(false);
  let after = $state(false);
  let comparing = $state(false);
  $effect(() => {
    selectedId;
    comparing = false;
  });
  let moreEditsOpen = $state(false);
  let exportOptionsOpen = $state(false);
  let imageToolId = $state("all");
  const conversionOutputChoices = $derived(
    imageToolId === "convert" && selectedFormats.length === 1
      ? outputChoices.filter((choice) => choice.value !== selectedFormats[0])
      : outputChoices,
  );
  $effect(() => {
    if (imageToolId === "convert" && files.length && !conversionOutputChoices.some((choice) => choice.value === format)) {
      format = (conversionOutputChoices.find((choice) => choice.recommended)?.value as Format | undefined) ?? "png";
    }
  });
  let needsTool = $state(false);
  let catalogQuery = $state("");
  let catalogGroup=$state("All"),catalogFilter=$state("All tools"),imageQuery=$state("");
  let markedFiles = $state<string[]>([]);
  let markAnchor = "";
  /** Tells the app about removals and reordering, so adding images keeps them. */
  function keepSelection() {
    void invoke("keep_images", { ids: files.map((f) => f.id) }).catch(() => {});
  }
  function removeMarked() {
    if (busy || choosing) return;
    const ids = new Set(markedFiles);
    if (!ids.size) return;
    if (files.every((f) => ids.has(f.id))) {
      void clear();
      return;
    }
    retainImages(files.filter((f) => !ids.has(f.id)));
  }
  /** Removes one file from the selection; files on disk are never touched. */
  function removeFile(id: string) {
    if (busy || choosing) return;
    const rest = files.filter((f) => f.id !== id);
    if (!rest.length) {
      void clear();
      return;
    }
    retainImages(rest);
  }
  function retainImages(rest: FileItem[]) {
    const activeIndex = files.findIndex((file) => file.id === selectedId);
    const ids = new Set(rest.map((file) => file.id));
    files = rest;
    markedFiles = markedFiles.filter((id) => ids.has(id));
    if (!ids.has(markAnchor)) markAnchor = "";
    if (!ids.has(selectedId)) {
      selectedId = rest[Math.max(0, Math.min(activeIndex, rest.length - 1))]?.id ?? "";
    }
    keepSelection();
  }
  /** The expanded list on the Images page. The editor's Files panel lists the same files. */
  let selectionOpen = $state(false);
  function reorderFile(source: string, id: string) {
    if (busy || choosing || !source || source === id) return;
    const from = files.findIndex((f) => f.id === source),
      to = files.findIndex((f) => f.id === id);
    if (from < 0 || to < 0) return;
    const reordered = [...files];
    reordered.splice(to, 0, ...reordered.splice(from, 1));
    files = reordered;
    keepSelection();
  }
  let allowedTools = $state<string[] | undefined>();
  let checkingTools = $state(false);
  const selectedTool = $derived(toolRegistry.find(t=>t.id===imageToolId));
  /** Tools that accept every selected file; shown in the breadcrumb switcher. */
  const toolSwitchOptions = $derived([{value:'all',label:'Full image editor'},...toolRegistry.filter(t=>t.category==="images"&&t.id!=="animation"&&(!allowedTools||allowedTools.includes(t.id))).map(t=>({value:t.id,label:t.title}))]);
  let compatibilityTicket=0;
  $effect(()=>{const ids=files.map(f=>f.id);const ticket=++compatibilityTicket;if(!ids.length){allowedTools=undefined;checkingTools=false;return;}checkingTools=true;void invoke<string[]>("compatible_image_tools",{ids}).then(ids=>{if(ticket===compatibilityTicket)allowedTools=ids;}).catch(()=>{if(ticket===compatibilityTicket)allowedTools=[];}).finally(()=>{if(ticket===compatibilityTicket)checkingTools=false;});});
  function activateImageTool(id:string, params?:SearchParams, record = true) {
    if(busy||utilityBusy||choosing)return;
    if(id==="animation"){navigateTool(3, record);return;}
    if(id==="checksum"){navigateTool(19, record);return;}
    if(id==="images-pdf"){navigateTool(7, record);return;}
    if(id==="combine"){combinePreset=params?.layout?{...params}:undefined;navigateTool(8, record);return;}
    if(id==="split"){splitPreset=params?.columns&&params?.rows?{columns:params.columns,rows:params.rows}:undefined;navigateTool(9, record);return;}
    {const entry=toolRegistry.find(t=>t.id===id);const family=(filesView&&entry?.categories.includes(filesFamily.category)?filesFamily:undefined)??familyForCategory(entry?.category??"");if(family){waitingFiles=0;filesPreset=params?.format||params?.preset||params?.start!==undefined?{format:params?.format,preset:params?.preset,start:params?.start}:undefined;navigateTool(family.index, record);filesTool=id;return;}}
    if(pdfToolIds.includes(id)){pdfPagesPreset=params?.pages;pdfFormatPreset=params?.format;waitingPdfs=0;navigateTool(6, record);pdfMode=id;return;}
    if(!toolRegistry.some(t=>t.id===id))return;
    if(record)remember();navigateTool(0,false);imageToolId=id;needsTool=false;
    applyToolDefaults(id);
    // Settings understood from a search are shown, never run automatically.
    const understood:string[]=[];
    if(params?.format&&["webp","png","jpeg","avif","jxl",...(onMac?["heic"]:[]),"tiff","bmp","ico","gif"].includes(params.format)){format=params.format as Format;understood.push(`saving as ${params.format.toUpperCase()}`);}
    if(params?.dpi&&id==="convert"){dpiEnabled=true;dpi=params.dpi;if(format!=="jpeg"&&format!=="png")format=photoSelection?"jpeg":"png";understood.push(`${params.dpi} DPI`);}
    if(params?.targetKB&&id==="compress"){targetEnabled=true;targetKB=params.targetKB;understood.push(`a ${params.targetKB} KB limit`);}
    if(params?.percent&&id==="resize"){resizeMode="percent";percent=params.percent;understood.push(`${params.percent}% size`);}
    if(params?.width&&params?.height&&id==="resize"){resizeMode="fit";width=params.width;height=params.height;understood.push(`fitting within ${params.width} × ${params.height} px`);}
    else if(params?.width&&id==="resize"){resizeMode="width";width=params.width;understood.push(`${params.width} px wide`);}
    status=`${toolRegistry.find(t=>t.id===id)?.title??"Image tools"} is ready${understood.length?` with ${understood.join(" and ")}. Check the settings before saving`:""}.`;
  }
  let exportAdvanced = $state(false), resizeAdvanced = $state(false);
  $effect(() => { if (exportBlocked || !dpiValid) exportAdvanced = true; });
  // A canvas opened before its picture starts at the picture's own size, as it does when opened after.
  let canvasFitted = false;
  $effect(() => {
    if (!selected) { canvasFitted = false; return; }
    if (canvasFitted) return;
    canvasFitted = true;
    if (imageToolId === "canvas" && untrack(() => canvasWidth === 1200 && canvasHeight === 1200)) {
      canvasWidth = selected.info.width;
      canvasHeight = selected.info.height;
    }
  });
  $effect(() => { if (!allowUpscale && resize && resizeMode === "percent" && percent > 100) resizeAdvanced = true; });
  /** How a tool opens: other tools' edits are switched off. */
  function applyToolDefaults(id: string) {
    resize=false;cropping=false;redacting=false;redactSelected=null;rotate=0;straighten=0;flipH=false;flipV=false;
    adjusting=false;canvasEnabled=false;borderEnabled=false;textWatermarkEnabled=false;imageWatermarkEnabled=false;dpiEnabled=false;dpi=300;
    metadataPolicy={authorship:false,camera:false,capture_time:false,location:false};metadataOpen=false;paletteOpen=false;
    format="webp";webpChosen=false;webpCompression=photoSelection?"lossy":"lossless";if(photoSelection)webpQuality=80;targetEnabled=false;allowDownscale=false;colourPolicy="preserve";
    moreEditsOpen=false;
    if(id==="compress"){webpCompression="lossy";webpQuality=80;}
    if(id==="resize"){resize=true;resizeMode="width";width=1200;allowUpscale=false;}
    // Drawing tools work on the original, so show it.
    if(id==="crop"||id==="redact"){after=false;comparing=false;}
    if(id==="crop"){cropping=true;if(files.length)resetCrop();}
    if(id==="redact"){redacting=true;const f=files[0]?.info.format;format=f==="jpeg"||f==="webp"?f:"png";}
    if(id==="rotate")rotate=90;
    if(id==="adjust"){adjusting=true;moreEditsOpen=true;}
    if(id==="enhance"){adjusting=true;moreEditsOpen=true;autoLevels=true;sharpen=35;denoise=0;}
    if(id==="watermark"){textWatermarkEnabled=true;watermarkText="";moreEditsOpen=true;}
    if(id==="canvas"){canvasEnabled=true;moreEditsOpen=true;if(selected){canvasWidth=selected.info.width;canvasHeight=selected.info.height;}}
    if(id==="metadata")metadataOpen=true;
    if(id==="palette")paletteOpen=true;
    if(id==="icons"){format="ico";colourPolicy="srgb";}
  }
  /** Reset keeps the chosen files and output folder. */
  let initialSettings: ReturnType<typeof captureSettings> | undefined;
  onMount(() => { initialSettings = captureSettings(); });
  // Keep the current page's sidebar entry in view on short windows.
  $effect(() => {
    void [home, allTools, settings, activity, utilities, filesIndex];
    void tick().then(() => document.querySelector('.rail-nav [aria-current="page"]')?.scrollIntoView({ block: "nearest" }));
  });
  /** Counts resets, so a control with a state of its own, such as an open Custom, starts over too. */
  let imageResets = $state(0);
  function resetImageSettings() {
    if (busy || !initialSettings) return;
    const folder = outputFolder, mode = outputMode;
    restoreSettings(initialSettings);
    imageResets++;
    outputFolder = folder;
    outputMode = mode;
    if (outputDefault.folder) { outputFolder = outputDefault.folder; outputMode = "folder"; }
    redactStyle = "pixelate";
    redactStrength = 50;
    applyToolDefaults(imageToolId);
  }
  let imagePdf = $state(false);
  /** Combine images keeps its own order and settings while hidden. */
  let combineImages = $state(false), combineOpened = $state(false);
  $effect(()=>{if(combineImages)combineOpened=true;});
  /** Split image keeps its settings while hidden, like Combine images. */
  let splitImage = $state(false), splitOpened = $state(false);
  $effect(()=>{if(splitImage)splitOpened=true;});
  let pdfOpened = $state(false);
  let hostSettings = $state(false);
  let pdfSmoke = $state(false);
  $effect(()=>{if(imagePdf)pdfOpened=true;});
  let home = $state(true);
  /** The complete, filterable catalogue of every implemented tool. */
  let allTools = $state(false);
  let searchOpen = $state(false), homeQuery = $state(""), homeSearch = $state<HTMLInputElement>();
  /** Settings a search understood for tools with their own workspace; shown for review. */
  let splitPreset = $state<{ columns: number; rows: number } | undefined>(),
    combinePreset = $state<SearchParams | undefined>(),
    pdfPagesPreset = $state<string | undefined>(),
    pdfFormatPreset = $state<string | undefined>();
  let settings = $state(false);
  let activity = $state(false);
  let utilities = $state(false);
  let utilityBusy = $state(false);
  let animations = $state(false);
  let animationSmoke = $state(false);
  let allFramesSmoke = $state(false);
  // Any change of page or tool closes the expanded selection.
  $effect(() => {
    void [home, allTools, settings, activity, utilities, animations, pdfTools, filesView, imagePdf, combineImages, splitImage, needsTool, imageToolId];
    selectionOpen = false;
  });
  let utilityOpened = $state(false);
  let animationOpened = $state(false);
  /** PDF page tools; an empty mode shows the PDF tool list. */
  let pdfTools = $state(false);
  let pdfMode = $state("");
  let pdfWorkspaceMode = $state("pdf-organize");
  let pdfToolsOpened = $state(false);
  $effect(() => {
    if (utilities) utilityOpened = true;
    if (animations) animationOpened = true;
    if (pdfTools) pdfToolsOpened = true;
    if (pdfMode) pdfWorkspaceMode = pdfMode;
  });
  const pdfToolIds = toolRegistry.filter((t) => t.category === "pdf").map((t) => t.id);
  /** Every tool a category page lists: its own tools and genuine cross-format ones. */
  const toolsIn = (category: string) => toolRegistry.filter((t) => t.categories.includes(category)).map((t) => t.id);
  /** Documents, spreadsheets, data, archives, audio and video share one workspace. */
  let filesView = $state(false), filesOpened = $state(false), filesIndex = $state(11), filesTool = $state("");
  /** Settings a search understood for a file tool (“mp4 to m4a”), shown for review. */
  let filesPreset = $state<{ format?: string; preset?: string; start?: number } | undefined>();
  $effect(() => { if (filesView) filesOpened = true; });
  const filesFamily = $derived(familyForIndex(filesIndex) ?? fileFamilies[0]);
  function recordFiles(record: FileSaveRecord) {
    void recordHistory({
      operation: record.tool,
      title: record.title,
      files: record.files.length,
      failed: 0,
      cancelled: false,
      input_formats: [...new Set(record.files.map((f) => f.report.format))].slice(0, 32),
      input_bytes: record.files.reduce((n, f) => n + f.report.bytes, 0),
      outputs: record.saved.outputs.map((o) => ({ id: o.id, bytes: o.bytes, width: 0, height: 0 })),
      settings: null,
    });
  }
  function recordPdf(record: PdfSaveRecord) {
    void recordHistory({
      operation: record.mode,
      title: record.title,
      files: record.documents.length,
      failed: 0,
      cancelled: false,
      input_formats: ["pdf"],
      input_bytes: record.documents.reduce((n, d) => n + d.info.bytes, 0),
      outputs: [{ id: record.saved.id, bytes: record.saved.bytes, width: 0, height: 0 }],
      settings: null,
    });
  }
  let checksumSmoke = $state(false);
  let appearance = $state<AppearancePreference>(
    window.StudioAppearance.preference(),
  );
  let dark = $state(window.StudioAppearance.theme() === "dark");
  let aboutDialog = $state<HTMLDialogElement>();
  /** About is a pane beside the navigation, not a modal: the rail stays usable and closes it. */
  function openAbout() {
    if (!aboutDialog) return;
    if (!aboutDialog.open) aboutDialog.show();
    aboutOpen = true;
    // On narrow windows the navigation is a drawer over the page: get it out of the way.
    if (matchMedia("(max-width: 850px)").matches) sidebarCollapsed = true;
    void tick().then(() => document.getElementById("about-title")?.focus());
  }
  let aboutOpen = $state(false);
  function closeAbout() {
    aboutDialog?.close();
    aboutOpen = false;
  }
  /** Settings: the section in view and History's current state. */
  let settingsSection = $state("general");
  let supportNote = $state(supportNoteAllowed());
  // "Don’t show again" on the note itself changes the same choice.
  $effect(() => { if (settings) supportNote = supportNoteAllowed(); });
  async function openSupport(place: "coffee" | "sponsors") {
    try { await invoke("open_support_page", { place }); } catch (e) { error = message(e); }
  }
  let settingsHistory = $state<HistoryView | null>(null);
  let savingHistory = $state(false);
  let historySettingsError = $state("");
  async function loadSettingsHistory() {
    try { settingsHistory = await invoke<HistoryView>("history_list"); } catch { settingsHistory = null; }
  }
  async function setHistoryEnabled(input: HTMLInputElement) {
    if (!settingsHistory || savingHistory) return;
    const previous = settingsHistory;
    const enabled = input.checked;
    savingHistory = true;
    historySettingsError = "";
    try {
      await invoke("history_configure", { enabled, retentionDays: previous.retention_days });
      settingsHistory = { ...previous, enabled };
      historyVersion++;
      await loadSettingsHistory();
    } catch (e) {
      input.checked = previous.enabled;
      historySettingsError = message(e);
    } finally {
      savingHistory = false;
    }
  }
  /** What this installation can write, as the app itself reports it. */
  let writable = $state("");
  async function loadWritable() {
    try {
      const [audio, video] = await Promise.all([invoke<string[]>("audio_outputs"), invoke<string[]>("video_outputs")]);
      const names = (list: string[]) => list.map(formatLabel).join(", ");
      writable = `This installation saves audio as ${names(audio)}${video.length ? ` and video as ${names(video)}` : ""}.`;
    } catch { writable = ""; }
  }
  /** H.264, HEVC and AAC come from the computer, so Settings says which route each has. */
  type CodecSupport = { codec: string; decode: string[]; encode: string[]; notes: string[] };
  let codecs = $state<CodecSupport[]>([]);
  async function loadCodecs() {
    try {
      const list = await invoke<CodecSupport[]>("media_codecs");
      codecs = Array.isArray(list) ? list : [];
    } catch { codecs = []; }
  }
  async function changeOutputDefault(change: () => Promise<void>) {
    try {
      await change();
      outputFolder = outputDefault.folder;
      outputMode = outputFolder ? "folder" : "originals";
    } catch (e) {
      notify("error", "That output setting could not be changed", message(e), "pref");
    }
  }
  async function clearTemporary() {
    try {
      const done = await invoke<{ items: number; bytes: number }>("temporary_clear");
      if (done.items) notify("success", `Removed ${done.items} temporary ${done.items === 1 ? "item" : "items"}`, megabytes(done.bytes), "temporary");
      else notify("info", "There was nothing to remove", undefined, "temporary");
    } catch (e) {
      notify("error", "Temporary files could not be cleared", message(e), "temporary");
    }
  }
  let diagnosticsText = $state("");
  async function copyDiagnostics() {
    diagnosticsText = diagnostics({
      version: updates.version,
      system: navigator.userAgent,
      performance: performanceState.view,
      scale: interfaceScale,
      media: writable,
      codecs,
    });
    try {
      await navigator.clipboard.writeText(diagnosticsText);
      notify("success", "Diagnostics copied", "It holds no file names or folders.", "diagnostics");
    } catch {
      notify("info", "Select the text below to copy it", undefined, "diagnostics");
    }
  }
  async function resetSettingsToDefaults() {
    if (!(await ask({ title: "Reset all settings?", body: "Appearance, layout, output folder, performance, notifications and update choices return to their defaults. Studio reloads and lets go of the open files. History, favourites and your files stay.", action: "Reset", danger: true }))) return;
    try {
      await resetAllSettings();
      location.reload();
    } catch (e) {
      notify("error", "Settings could not be reset", message(e), "pref");
    }
  }
  const routes = (list: string[]) => (list.length ? list.join("; ") : "nothing on this computer");
  $effect(() => { if (settings) { void loadSettingsHistory(); void loadWritable(); void loadCodecs(); } });
  let licenses = $state("");
  let licenseTitle = $state("Apache License 2.0");
  let editedPreview = $state<EditedPreview | null>(null);
  let editedSignature = $state("");
  let showingEdit = $state(false);
  let editingPreview = $state(false);
  let editAbort: AbortController | undefined;
  let previewTicket = 0;
  let previewAbort: AbortController | undefined;
  let previewZoom = $state("fit");
  let fitPercent=$state(100),comparisonSplit=$state(50),wipeComparison=$state(false);
  const selected = $derived(files.find((f) => f.id === selectedId));
  const output = $derived(results.find((r) => r.input_id === selectedId));
  const currentEdit = $derived(
    editedPreview?.input_id === selectedId ? editedPreview : null,
  );
  const activeCopy = $derived(
    showingEdit && currentEdit
      ? { ...currentEdit, name: "Edit preview" }
      : output,
  );
  const activeCopyPreview = $derived(
    showingEdit && currentEdit ? currentEdit.image : outputPreview,
  );
  const colourBlocked = $derived(files.some((f) => !f.info.editable));
  const imageOptions = $derived({
    colour_policy: colourOut,
    metadata: metadataPolicy,
    name_template: namingEnabled ? nameTemplate : null,
    name_index: namingEnabled ? nameIndex : 1,
    image_watermark: imageWatermarkEnabled
      ? {
          width_percent: imageMarkWidth,
          opacity: imageMarkOpacity,
          anchor: imageMarkAnchor,
          margin: imageMarkMargin,
          allow_upscale: imageMarkUpscale,
          layout: { angle: imageMarkAngle, repeat_gap: imageMarkRepeat ? imageMarkGap : null },
        }
      : null,
    text_watermark: textWatermarkEnabled
      ? {
          text: watermarkText,
          font_size: watermarkSize,
          opacity: watermarkOpacity,
          anchor: watermarkAnchor,
          margin: watermarkMargin,
          colour: rgba(watermarkColour).slice(0, 3),
          layout: { angle: watermarkAngle, repeat_gap: watermarkRepeat ? watermarkGap : null },
        }
      : null,
    canvas: canvasEnabled
      ? {
          width: canvasWidth,
          height: canvasHeight,
          anchor: canvasAnchor,
          background: rgba(canvasColour, canvasTransparent),
        }
      : null,
    border: borderEnabled
      ? { width: borderWidth, colour: rgba(borderColour) }
      : null,
    adjustments: adjusting
      ? {
          grayscale,
          exposure: Math.round(exposure * 10),
          contrast,
          saturation,
          sharpen,
          denoise,
          auto_levels: autoLevels,
          temperature, tint, vibrance, highlights, shadows, sepia,
        }
      : {},
    background: [1, 3, 5].map((i) => parseInt(background.slice(i, i + 2), 16)),
    crop: cropping
      ? { x: cropX, y: cropY, width: cropWidth, height: cropHeight }
      : null,
    // Per-image areas travel with each request; see redactionsFor.
    redactions: [] as ReturnType<typeof redactionsFor>,
    quality:
      format === "jpeg"
        ? quality
        : format === "avif"
          ? avifQuality
          : format === "heic"
          ? heicQuality
          : format === "webp" && webpCompression === "lossy"
          ? webpQuality
          : null,
    webp_compression: format === "webp" ? webpCompression : null,
    png_compression: format === "png" ? pngCompression : null,
    dpi: dpiEnabled && (format === "jpeg" || format === "png") ? dpi : null,
    icon_sizes: format === "ico" ? iconSizeValues : [],
    gif_transparency:
      format === "gif"
        ? gifAlpha === "threshold"
          ? { mode: "threshold", cutoff: gifCutoff }
          : { mode: gifAlpha }
        : null,
    width: resize && !colourBlocked && resizeMode !== "percent" ? width : null,
    height:
      resize &&
      !colourBlocked &&
      (resizeMode === "fit" || resizeMode === "exact")
        ? height
        : null,
    resize_percent:
      resize && !colourBlocked && resizeMode === "percent" ? percent : null,
    keep_aspect: !resize || resizeMode !== "exact",
    allow_upscale: (resize || format === "ico") && allowUpscale,
    rotate,
    straighten: Math.round(straighten * 10),
    flip_horizontal: flipH,
    flip_vertical: flipV,
    target_bytes: targetSupported && targetEnabled ? targetBytes : null,
    min_quality: minQuality,
    allow_downscale: allowDownscale,
  });
  const previewOptions = $derived({
    ...imageOptions,
    redactions: redactionsFor(selectedId),
    name_index:
      imageOptions.name_index +
      Math.max(
        0,
        files.findIndex((file) => file.id === selectedId),
      ),
  });
  /** What the shown results were made with. */
  let savedWith = $state("");
  const saveSignature = $derived(JSON.stringify({ format, options: imageOptions, redactAreas, watermark: imageWatermarkEnabled ? watermarkImage?.id : null }));
  const editSignature = $derived(
    JSON.stringify({
      id: selectedId,
      format,
      options: previewOptions,
      watermark: imageWatermarkEnabled ? watermarkImage?.id : null,
    }),
  );
  const editStale = $derived(
    !!currentEdit && editedSignature !== editSignature,
  );
  const metadataTarget = $derived(
    metadataSource === "saved" ? output?.id : selectedId,
  );
  const paletteTarget = $derived(
    paletteSource === "saved" ? output?.id : selectedId,
  );
  const flattenBlocked = $derived(
    format === "jpeg" && files.some((f) => !f.info.editable && f.info.alpha),
  );
  const settingsValid = $derived(
    cropValid &&
      (!redacting || redactCount > 0) &&
      gifAlphaValid &&
      webpQualityValid &&
      dpiValid &&
      iconSizesValid &&
      !metadataBlocked &&
      watermarkValid &&
      imageMarkValid &&
      namingValid &&
      (!canvasEnabled ||
        (Number.isInteger(canvasWidth) &&
          Number.isInteger(canvasHeight) &&
          canvasWidth > 0 &&
          canvasHeight > 0 &&
          canvasWidth <= 16384 &&
          canvasHeight <= 16384 &&
          canvasWidth * canvasHeight <= 40000000)) &&
      (!borderEnabled ||
        (Number.isInteger(borderWidth) &&
          borderWidth > 0 &&
          borderWidth <= 8192)) &&
      /^#[0-9a-f]{6}$/i.test(background) &&
      (!adjusting ||
        (Number.isFinite(exposure) &&
          exposure >= -5 &&
          exposure <= 5 &&
          Math.abs(exposure * 10 - Math.round(exposure * 10)) < 0.0001 &&
          Number.isInteger(contrast) &&
          contrast >= -100 &&
          contrast <= 100 &&
          Number.isInteger(saturation) &&
          saturation >= -100 &&
          saturation <= 100 &&
          Number.isInteger(sharpen) &&
          sharpen >= 0 &&
          sharpen <= 100 &&
          Number.isInteger(denoise) &&
          denoise >= 0 &&
          denoise <= 100)) &&
      (!resize ||
        (resizeMode === "percent"
          ? Number.isInteger(percent) &&
            percent > 0 &&
            percent <= 65535 &&
            (percent <= 100 || allowUpscale)
          : Number.isInteger(width) &&
            width > 0 &&
            width <= 16384 &&
            (resizeMode === "width" ||
              (Number.isInteger(height) && height > 0 && height <= 16384)) &&
            (resizeMode !== "exact" ||
              allowUpscale ||
              files.every(
                (f) =>
                  width <= (cropping ? cropWidth : f.info.width) &&
                  height <= (cropping ? cropHeight : f.info.height),
              )))) &&
      (!targetEnabled ||
        !targetSupported ||
        (Number.isFinite(targetKB) &&
          targetBytes >= 1 &&
          targetBytes <= 134217728 &&
          Math.abs(targetKB * 1000 - targetBytes) < 0.000001 &&
          Number.isInteger(minQuality) &&
          minQuality >= 1 &&
          minQuality <= maximumQuality)),
  );
  /** What to change when the settings can't be used, naming the field and the picture. */
  const settingsHelp = $derived.by(() => {
    if (settingsValid) return outputMode === "folder" && !outputFolder ? "Choose an output folder." : "";
    if (textWatermarkEnabled && !watermarkText.trim()) return "Enter the watermark text.";
    if (redacting && redactCount === 0) return "Mark at least one area to blur or cover.";
    if (metadataBlocked) return `${formatLabels[format]} cannot retain EXIF.`;
    const size = (f: FileItem) => `${f.name} is ${f.info.width} × ${f.info.height}`;
    if (!cropValid) {
      const numbers = [cropX, cropY, cropWidth, cropHeight];
      if (!numbers.every(Number.isInteger) || cropX < 0 || cropY < 0 || cropWidth < 1 || cropHeight < 1) return "Write the crop in whole pixels, at least 1 wide and 1 high.";
      const small = files.find((f) => cropX + cropWidth > f.info.width || cropY + cropHeight > f.info.height);
      if (small) return `The crop reaches past the edge: ${size(small)}.`;
      return "The crop doesn’t match the chosen shape. Pick the shape again, or choose Freeform.";
    }
    if (!iconSizesValid) return "Write icon sizes from 1 to 256 with commas between, such as 16, 32, 48.";
    if (!gifAlphaValid) return "Choose an alpha cutoff from 1 to 255.";
    if (!webpQualityValid) return "Choose a quality from 1 to 100.";
    if (!dpiValid) return "Choose a print resolution from 1 to 10,000.";
    if (!imageMarkValid) return watermarkImage ? "Check the picture’s width, opacity and margin." : "Choose the watermark picture.";
    if (!watermarkValid) return "Check the watermark: up to 8 lines and 512 characters, 8 to 512 px.";
    if (!namingValid) return "Check the filename template and sequence number.";
    if (canvasEnabled) {
      const whole = [canvasWidth, canvasHeight].every((n) => Number.isInteger(n) && n > 0 && n <= 16384);
      if (!whole) return "Write the canvas in whole pixels, 1 to 16,384 on each side.";
      if (canvasWidth * canvasHeight > 40000000) return "That canvas is over 40 megapixels. Choose a smaller one.";
    }
    if (borderEnabled && !(Number.isInteger(borderWidth) && borderWidth > 0 && borderWidth <= 8192)) return "Choose a border from 1 to 8,192 px.";
    if (!/^#[0-9a-f]{6}$/i.test(background)) return "Write the background colour as six digits, such as #ffffff.";
    if (resize) {
      if (resizeMode === "percent") {
        if (!Number.isInteger(percent) || percent < 1 || percent > 65535) return "Choose a scale from 1 to 65,535%.";
        if (percent > 100 && !allowUpscale) return "Turn on Allow enlargement to go above 100%.";
      } else {
        const good = (n: number) => Number.isInteger(n) && n > 0 && n <= 16384;
        if (!good(width)) return "Choose a width from 1 to 16,384 px.";
        if (resizeMode !== "width" && !good(height)) return "Choose a height from 1 to 16,384 px.";
        const small = resizeMode === "exact" && !allowUpscale && files.find((f) => width > (cropping ? cropWidth : f.info.width) || height > (cropping ? cropHeight : f.info.height));
        if (small) return `${size(small)}. Turn on Allow enlargement, or choose a smaller size.`;
      }
    }
    if (targetEnabled && targetSupported) {
      if (!(Number.isFinite(targetKB) && targetBytes >= 1 && targetBytes <= 134217728)) return "Choose a maximum size up to 134 MB.";
      if (!(Number.isInteger(minQuality) && minQuality >= 1 && minQuality <= maximumQuality)) return `Choose a minimum quality from 1 to ${maximumQuality}.`;
    }
    return "Check the settings above and their displayed limits.";
  });
  const optionsValid = $derived(
    settingsValid && (outputMode === "originals" || !!outputFolder),
  );
  const sizes = (n: number) =>
    new Intl.NumberFormat(undefined, { maximumFractionDigits: 1 }).format(
      n / (n >= 1e6 ? 1e6 : 1e3),
    ) + (n >= 1e6 ? " MB" : " KB");
  const stages: Record<string, string> = {
    waiting: "Waiting for another job…",
    reading: "Reading your image…",
    decoding: "Opening your image…",
    transforming: "Editing your image…",
    analysing: "Extracting image colours…",
    encoding: "Creating a new image…",
    validating: "Checking the result…",
    committing: "Saving a separate copy…",
  };
  function message(e: unknown) {
    return typeof e === "string" ? e : "The operation could not be completed.";
  }
  function loadPreview() {
    const ticket = ++previewTicket;
    previewAbort?.abort();
    previewAbort = new AbortController();
    const signal = previewAbort.signal;
    inputPreview = null;
    outputPreview = null;
    if (!selected) {
      previewLoading = false;
      return;
    }
    previewLoading = true;
    const inputId = selected.id,
      outputId = output?.id;
    void (async () => {
      if (ticket !== previewTicket) return;
      try {
        const before = await requestPreview(inputId, 2048, signal);
        if (ticket !== previewTicket) return;
        inputPreview = before;
        const afterPreview = outputId
          ? await requestPreview(outputId, 2048, signal)
          : null;
        if (ticket !== previewTicket) return;
        outputPreview = afterPreview;
      } catch {
        /* A preview is optional; processing remains available. */
      } finally {
        if (ticket === previewTicket) previewLoading = false;
      }
    })();
  }
  $effect(() => {
    selectedId;
    previewZoom = "fit";
    previewPan = { x: 0.5, y: 0.5 };
    after = false;
    showingEdit = false;
    untrack(() => { if (editAbort) void cancel(); });
  });
  $effect(() => {
    selectedId;
    output?.id;
    void loadPreview();
  });
  $effect(() => {
    if (colourBlocked) {
      resize = false;
      canvasEnabled = false;
      borderEnabled = false;
      textWatermarkEnabled = false;
      imageWatermarkEnabled = false;
      adjusting = false;
      allowDownscale = false;
    }
  });
  function acceptImages(picked: FileItem[]) {
    if (picked.map((f) => f.id).join() === files.map((f) => f.id).join())
      return;
    const fromHome=home||allTools, firstFiles=!files.length;
    clearPreviewCache();
    editedPreview = null;
    showingEdit = false;
    files = picked;
    // A short batch starts as the compact strip; a long one opens the list so order and selection are visible.
    if (fromHome || firstFiles) filesCollapsed = picked.length <= 4;
    const pickedIds = new Set(picked.map((file) => file.id));
    markedFiles = markedFiles.filter((id) => pickedIds.has(id));
    if (!pickedIds.has(markAnchor)) markAnchor = "";
    cropping = imageToolId==="crop";
    if(cropping&&files.length)resetCrop();
    // Areas already marked stay with their images when more are added.
    redactAreas = Object.fromEntries(Object.entries(redactAreas).filter(([id]) => files.some((f) => f.id === id)));
    redactSelected = null;
    if (redacting && files.length) {
      const f = files[0].info.format;
      format = f === "jpeg" || f === "webp" ? f : "png";
    }
    if(fromHome)needsTool=true;
    if (!files.some((f) => f.id === selectedId)) selectedId = files[0]?.id ?? "";
    results = [];
    failures = [];
    after = false;
    activity = false;
    home = false;
    allTools = false;
    settings = false;
    status = files.length
      ? `${files.length} image${files.length === 1 ? "" : "s"} selected.`
      : "Choose a few images to begin.";
  }
  function receiveDrop(update: ImageDropUpdate) {
    if (update.state === "hover") {
      dropState = "hover";
      dropCount = update.count;
      return;
    }
    if (update.state === "leave") {
      if (dropState !== "loading") dropState = "idle";
      return;
    }
    if (update.state === "loading") {
      dropState = "loading";
      choosing = true;
      error = "";
      status = "Opening your files…";
      void tick().then(() =>
        document
          .querySelector<HTMLButtonElement>(".drop-message button")
          ?.focus(),
      );
      return;
    }
    dropState = "idle";
    choosing = false;
    if (update.state === "files") {
      noteSkipped(update.skipped ?? []);
      waitingFiles = 0;
      // The Files workspace collects the dropped files once it opens.
      openFiles();
      return;
    }
    if (update.state === "pdfs") {
      noteSkipped(update.skipped ?? []);
      waitingPdfs = 0;
      waitingFiles = update.others ?? 0;
      // The PDF workspace collects the dropped documents; the person picks the tool.
      navigateTool(6);
      pdfMode = "";
      return;
    }
    if (update.state === "accepted") {
      acceptImages(update.files);
      waitingPdfs = update.pdfs ?? 0;
      waitingFiles = update.others ?? 0;
      noteSkipped(update.skipped ?? []);
      if (dropSmoke) {
        dropSmoke = false;
        if (!pdfSmoke) void tick().then(() => run());
      }
    } else if (update.state === "cancelled")
      status = "Selection cancelled. Your previous images are unchanged.";
    else if (update.state === "failed") {
      error = update.message;
      status = "Your previous images are unchanged.";
    }
  }
  async function cancelDrop() {
    status = "Stopping image selection…";
    try {
      await invoke("cancel_image_drop");
    } catch (e) {
      error = message(e);
    }
  }
  $effect(() => {
    if (!dropReady) return;
    void invoke("enable_image_drop", {
      enabled: !settings && !animations && !utilities && !pdfTools && !filesView && !activity && !busy && !utilityBusy,
      append: combineImages && files.length > 0,
      catalog: home || allTools,
    }).catch(() => {
      error = "Native image drops could not start. Use Choose images.";
    });
  });
  async function choose(append=false) {
    choosing = true;
    error = "";
    try {
      const picked = await invoke<FileItem[]>("choose_images", { append });
      acceptImages(picked);
    } catch (e) {
      error = message(e);
    } finally {
      choosing = false;
    }
  }
  /** Home's universal chooser: images open the image tools, PDFs the page organiser. */
  /** The host hands the chosen files to the same route Wirl's More tools uses. */
  async function chooseAny(folder = false) {
    choosing = true;
    error = "";
    try {
      await invoke(folder ? "choose_any_folder" : "choose_any_files");
    } catch (e) {
      error = message(e);
    } finally {
      choosing = false;
    }
  }
  type HandoffCategory = Exclude<Destination, "home" | "all" | "history" | "settings">;
  type HandoffInput = { name: string; format: string; category: HandoffCategory };
  type Handoff = { tool: string | null; files: FileItem[] | null; pdfs: number; others: number; skipped: string[]; inputs: HandoffInput[]; folders?: { name: string; files: number; bytes: number }[]; problems?: string[]; more: boolean };
  /** How far a large selection or folder has been read; a total of 0 means still counting. */
  let opening = $state<{ completed: number; total: number } | null>(null);
  let openedFolders = $state<NonNullable<Handoff["folders"]>>([]);
  const openedFrom = $derived(openedFolders.length ? `From ${openedFolders.map((f) => `${f.name} (${f.files.toLocaleString()} ${f.files === 1 ? "file" : "files"}, ${formatBytes(f.bytes)})`).join(", ")}.` : "");
  let handoffWaiting = $state(false), handoffTaking = $state(false), handoffRevision = $state(0);
  let receivedHandoff = $state<Handoff>();
  let handedInputs = $state<HandoffInput[]>([]);
  let mixedHandoff = $state(false);
  let pdfCatalogSelection = $state<{ names: string[]; problems: string[]; status: string }>({ names: [], problems: [], status: "" });
  const handoffGroups = $derived.by(() => {
    const groups = new Map<HandoffCategory, HandoffInput[]>();
    for (const input of handedInputs) {
      const group = groups.get(input.category);
      if (group) group.push(input);
      else groups.set(input.category, [input]);
    }
    return [...groups];
  });
  const displayedFiles = $derived.by(() => {
    const group = handoffGroups.find(([category]) => category === filesFamily.category)?.[1];
    if (!group || filesFamily.category === "utilities") return filesSelection;
    const formats = new Set(group.map((file) => file.format));
    return filesSelection.filter((file) => formats.has(file.format));
  });
  function toolsForFiles(formats: string[]) {
    return toolRegistry.filter((tool) => tool.input_formats.some((format) => format === "any_regular_file" || formats.includes(format))).map((tool) => tool.id);
  }
  /** Tools that need at least two files, so one file never suggests them. */
  const joinsFiles = new Set(["pdf-merge", "document-merge", "sheet-merge", "csv-merge", "audio-merge", "video-merge", "combine", "file-compare", "duplicates"]);
  function handoffSuggestions(category: HandoffCategory, group: HandoffInput[]) {
    const matches = toolsForFiles(group.map((file) => file.format));
    return toolRegistry.filter((tool) =>
      tool.categories.includes(category) && matches.includes(tool.id)
      && (category !== "images" || allowedTools?.includes(tool.id))
      && (group.length > 1 || !joinsFiles.has(tool.id)),
    ).slice(0, 5);
  }
  /** Files and a tool handed over by Wirl, a file manager or a second launch. */
  $effect(() => {
    if (handoffTaking || !dropReady || busy || utilityBusy || choosing) return;
    if (receivedHandoff) {
      const handed = receivedHandoff;
      receivedHandoff = undefined;
      void showHandoff(handed);
    } else if (handoffWaiting) {
      handoffWaiting = false;
      void takeHandoff();
    }
  });
  async function takeHandoff() {
    handoffTaking = true;
    try {
      const progress = new Channel<{ completed: number; total: number }>();
      progress.onmessage = (p) => { opening = p; };
      receivedHandoff = await invoke<Handoff | null>("accept_handoff", { progress }) ?? undefined;
    } catch {
      setTimeout(() => { handoffWaiting = true; }, 1000);
    } finally {
      handoffTaking = false;
      opening = null;
    }
  }
  async function showHandoff(handed: Handoff) {
    handoffTaking = true;
    try {
      remember();
      navigateTool(4, false);
      await tick();
      handoffRevision++;
      pdfCatalogSelection = { names: [], problems: [], status: "" };
      // The next page shows the note itself unless it is a tool or the Images page.
      const announce = !!handed.tool || (handed.inputs.length > 0 && handed.inputs.every((file) => file.category === "images"));
      noteSkipped(handed.skipped, announce);
      openedFolders = handed.folders ?? [];
      if (handed.problems?.length) {
        skippedNote = [handed.problems.join(" "), skippedNote].filter(Boolean).join(" ");
        if (announce) notify("warning", handed.inputs.length ? "Some of the folder was left out" : "The folder wasn’t opened", handed.problems.join(" "), "folder", { stay: true });
      }
      handedInputs = handed.inputs;
      if (handed.files) acceptImages(handed.files);
      if (handed.tool) {
        activateImageTool(handed.tool, undefined, false);
      } else {
        // More tools starts from the files, so the tool used before must not stay open.
        pdfMode = "";
        filesTool = "";
        const first = handedInputs[0]?.category;
        if (first && handedInputs.every((file) => file.category === first)) {
          if (first === "images") needsTool = true;
          go(first, "", false);
        } else if (first || handed.skipped.length || handed.problems?.length) {
          navigateTool(20, false);
        }
      }
      waitingPdfs = handed.tool?.startsWith("pdf-") || pdfTools ? 0 : handed.pdfs;
      waitingFiles = filesView ? 0 : handed.others;
      if (handed.more) handoffWaiting = true;
    } finally {
      handoffTaking = false;
    }
  }
  /** Search and palette destinations. */
  function go(to: Destination, query = "", record = true) {
    const index = { home: 4, all: 10, images: 0, pdf: 6, documents: 11, presentations: 17, spreadsheets: 12, data: 13, archives: 14, audio: 15, video: 16, utilities: 2, history: 1, settings: 5 }[to];
    if (to === "all") { catalogQuery = query; catalogGroup = "All"; catalogFilter = "All tools"; }
    navigateTool(index, record);
  }
  /** Local History powers Home's recently used list; nothing leaves the computer. */
  let recentRuns = $state<HistoryEntry[]>([]);
  $effect(() => {
    if (!home) return;
    historyVersion;
    void invoke<HistoryView>("history_list").then((view) => { recentRuns = view?.entries?.slice(0, 5) ?? []; }).catch(() => { recentRuns = []; });
  });
  /** Crop, text, repair and size-limit tools share the document workspace but belong with PDF. */
  const pdfFileTool = $derived(filesView && filesTool.startsWith("pdf-"));
  const pdfSwitcher = (value: string) => ({ label: "PDF tool", value, disabled: utilityBusy, options: toolRegistry.filter((t) => t.categories.includes("pdf")).map((t) => ({ value: t.id, label: t.title })), onchange: (id: string) => {
    // Tools of one workspace keep the files that are open in it.
    const same = pdfTools ? pdfToolIds.includes(id) : id.startsWith("pdf-") && !pdfToolIds.includes(id);
    if (!same) return activateImageTool(id);
    remember();
    if (pdfTools) pdfMode = id; else filesTool = id;
  } });
  const crumbs = $derived.by((): Crumb[] => {
    if (home) return [{ label: "Home" }];
    if (allTools) return [{ label: mixedHandoff ? "Opened files" : "All tools" }];
    if (settings) return [{ label: "Settings" }];
    if (activity) return [{ label: tools.find((t) => t.index === 1)?.title ?? "History" }];
    if (utilities) return [{ label: "File utilities", title: "All file utilities", disabled: utilityBusy, onclick: () => { remember(); navigateTool(2); } }, { label: "Verify a file" }];
    if (filesView) {
      if (!filesTool) return [{ label: filesFamily.title }];
      if (pdfFileTool) return [{ label: "PDF", title: "All PDF tools", disabled: utilityBusy, onclick: () => navigateTool(6) }, { label: "", switcher: pdfSwitcher(filesTool) }];
      return [
        { label: filesFamily.title, title: `All ${filesFamily.title.toLowerCase()} tools`, disabled: utilityBusy, onclick: () => { remember(); filesTool = ""; } },
        { label: "", switcher: { label: `${filesFamily.title} tool`, value: filesTool, disabled: utilityBusy, options: toolRegistry.filter((t) => t.categories.includes(filesFamily.category)).map((t) => ({ value: t.id, label: t.title })), onchange: (id) => { remember(); filesTool = id; } } },
      ];
    }
    if (pdfTools) {
      if (!pdfMode) return [{ label: "PDF" }];
      return [
        { label: "PDF", title: "All PDF tools", disabled: utilityBusy, onclick: () => { remember(); pdfMode = ""; } },
        { label: "", switcher: pdfSwitcher(pdfMode) },
      ];
    }
    const special = imagePdf || combineImages || splitImage || animations;
    const root: Crumb = { label: "Images", title: "All image tools", disabled: busy || utilityBusy || choosing, onclick: () => { if (!needsTool || special) { remember(); navigateTool(0, false); needsTool = true; } } };
    if (needsTool && !special) return [{ label: "Images" }];
    if (files.length && !special) {
      return [root, { label: "", switcher: { label: "Image tool", value: imageToolId, searchable: true, disabled: busy || choosing, options: toolSwitchOptions, onchange: (id) => { if (id === "all") { remember(); imageToolId = "all"; } else activateImageTool(id); } } }];
    }
    return [root, { label: imagePdf ? "Images to PDF" : combineImages ? "Combine images" : splitImage ? "Split image" : animations ? "Extract GIF frames" : selectedTool?.title ?? "Image editor" }];
  });
  const homeFamilies = $derived([
    { to: "images" as Destination, title: "Images", icon: "image", sample: "Convert, compress, resize, crop", count: toolsIn("images").length },
    { to: "pdf" as Destination, title: "PDF", icon: "pdf", sample: "Merge, split, organise, protect", count: toolsIn("pdf").length },
    ...fileFamilies.filter((f) => f.id !== "utilities").map((f) => ({ to: f.id as Destination, title: f.title, icon: f.icon, sample: ({ documents: "Word, OpenDocument, Markdown, e-books", presentations: "PowerPoint and OpenDocument slides", spreadsheets: "Excel, CSV: convert, merge, clean", data: "JSON, YAML, XML, Base64", archives: "Zip, unzip, TAR.GZ", audio: "Convert, trim, join, normalise", video: "Convert, compress, soundtrack" } as Record<string, string>)[f.id], count: toolsIn(f.category).length })),
    { to: "utilities" as Destination, title: "File utilities", icon: "utilities", sample: "Rename, find duplicates, compare, verify", count: toolsIn("utilities").length },
  ]);
  /** Example requests on Home; each fills the search so the result shows first. */
  const tryRequests = ["png to jpg", "compress under 200 KB", "merge pdfs", "word to pdf", "unzip a file", "wav to mp3"];
  function tryRequest(request: string) {
    homeQuery = request;
    homeSearch?.focus();
  }
  const homeFormats = ["JPG", "PNG", "WebP", ...(isMac ? ["HEIC"] : []), "AVIF", "PDF", "DOCX", "XLSX", "CSV", "JSON", "ZIP", "MP3", "MP4"];
  const popularTools = POPULAR.map((id) => toolRegistry.find((t) => t.id === id)).filter((t): t is (typeof toolRegistry)[number] => !!t);
  const usedTools = $derived(mostUsed().map((id) => toolRegistry.find((t) => t.id === id)).filter((t): t is (typeof toolRegistry)[number] => !!t));
  const favouriteTools = $derived(toolPrefs.favourites.map((id) => toolRegistry.find((t) => t.id === id)).filter((t): t is (typeof toolRegistry)[number] => !!t));
  /** File-first: the most useful next steps for what was chosen, when compatible. */
  const suggestedTools = $derived.by(() => {
    if (!files.length) return [];
    const order = files.length === 1 ? ["compress", "convert", "resize", "crop", "metadata", "split"] : ["combine", "images-pdf", "compress", "convert", "resize", "metadata"];
    return order.filter((id) => !allowedTools || allowedTools.includes(id)).slice(0, 5).map((id) => toolRegistry.find((t) => t.id === id)).filter((t): t is (typeof toolRegistry)[number] => !!t);
  });
  const relativeTime = (ms: number) => {
    const minutes = Math.round((Date.now() - ms) / 60000);
    if (minutes < 1) return "just now";
    if (minutes < 60) return `${minutes} min ago`;
    const hours = Math.round(minutes / 60);
    if (hours < 24) return `${hours} h ago`;
    const days = Math.round(hours / 24);
    return days === 1 ? "yesterday" : `${days} days ago`;
  };
  async function inspectMetadata() {
    if (busy || choosing || !metadataTarget) return;
    const id = metadataTarget;
    busy = true;
    metadataLoading = true;
    error = "";
    status = "Reading image metadata…";
    const progress = new Channel<{ stage: string }>();
    progress.onmessage = (event) => {
      status =
        event.stage === "waiting" ? stages.waiting : "Reading image metadata…";
    };
    try {
      const result = await invoke<MetadataReport>("inspect_image_metadata", {
        id,
        progress,
      });
      if (metadataTarget === id) {
        metadataResult = result;
        metadataResultId = id;
      }
      status = `${result.total_fields} metadata fields inspected. No files were changed.`;
    } catch (e) {
      error = message(e);
      status = "Your files are unchanged.";
    } finally {
      busy = false;
      metadataLoading = false;
    }
  }
  async function extractPalette() {
    if (busy || choosing || !paletteTarget || !selected?.info.editable) return;
    const id = paletteTarget;
    busy = true;
    paletteLoading = true;
    error = "";
    status = "Extracting image colours…";
    const progress = new Channel<{ stage: string }>();
    progress.onmessage = (event) => {
      status = stages[event.stage] ?? "Analysing image…";
    };
    try {
      const result = await invoke<Palette>("extract_palette", {
        id,
        colours: paletteSize,
        progress,
      });
      if (paletteTarget === id) {
        paletteResult = result;
        paletteResultId = id;
      }
      status = `${result.colours.length} palette colours are ready. No files were changed.`;
    } catch (e) {
      error = message(e);
      status = "Your files are unchanged.";
    } finally {
      busy = false;
      paletteLoading = false;
    }
  }
  async function chooseOutputFolder() {
    choosing = true;
    error = "";
    try {
      const folder = await invoke<OutputFolder | null>(
        "choose_output_directory",
      );
      if (folder) {
        outputFolder = folder;
        outputMode = "folder";
      }
    } catch (e) {
      error = message(e);
    } finally {
      choosing = false;
    }
  }
  async function chooseWatermark() {
    choosing = true;
    error = "";
    try {
      watermarkImage = await invoke<FileItem | null>("choose_watermark");
    } catch (e) {
      error = message(e);
    } finally {
      choosing = false;
    }
  }
  async function clear() {
    try {
      await invoke("clear_selection");
      clearPreviewCache();
      editedPreview = null;
      showingEdit = false;
      files = [];
      markedFiles = [];
      markAnchor = "";
      cropping = false;
      selectedId = "";
      results = [];
      failures = [];
      status = "Choose a few images to begin.";
      error = "";
      after = false;
    } catch (e) {
      error = message(e);
    }
  }
  /*
   * Editing tools refresh their preview by themselves shortly after a change,
   * through the same engine that saves the file. It never blocks the controls:
   * any other work stops it first.
   */
  const PREVIEWS_ITSELF = ["rotate", "adjust", "enhance", "watermark", "canvas"];
  /** Larger pictures are previewed on request only. */
  const AUTO_PIXELS = 40_000_000;
  let refreshing = $state(false);
  let autoRun: { stop: AbortController; done: Promise<void> } | null = null;
  const changesPicture = $derived(
    rotate !== 0 || straighten !== 0 || flipH || flipV || canvasEnabled || borderEnabled || textWatermarkEnabled || imageWatermarkEnabled ||
      (adjusting && (!sameTone(tone, NEUTRAL) || sharpen > 0 || denoise > 0 || autoLevels)),
  );
  const previewsItself = $derived(
    PREVIEWS_ITSELF.includes(imageToolId) && !!selected?.info.editable && selected.info.width * selected.info.height <= AUTO_PIXELS,
  );
  async function stopRefresh() {
    const running = autoRun;
    if (!running) return;
    running.stop.abort();
    await native("cancel_job").catch(() => {});
    await running.done;
  }
  /** Commands that run beside a refreshing preview; anything else stops it first. */
  const BESIDE = ["compatible_image_tools", "history_list", "enable_image_drop", "keep_images", "cancel_job", "reveal_result"];
  async function invoke<T>(command: string, args?: Record<string, unknown>): Promise<T> {
    if (autoRun && !BESIDE.includes(command)) await stopRefresh();
    return native<T>(command, args);
  }
  $effect(() => {
    const signature = editSignature;
    if (!imageWorkspace || !previewsItself || busy || choosing) return;
    // The saved copy already shows these settings.
    if (output && savedWith === saveSignature) return;
    if (!changesPicture) {
      untrack(() => { if (showingEdit) { showingEdit = false; after = false; comparing = false; } });
      return;
    }
    if (!settingsValid || flattenBlocked || exportBlocked || untrack(() => editedSignature === signature && !!currentEdit)) return;
    const timer = setTimeout(() => void refreshPreview(), 300);
    return () => { clearTimeout(timer); void stopRefresh(); };
  });
  async function refreshPreview() {
    await stopRefresh();
    if (busy || choosing || !selected) return;
    const id = selected.id, signature = editSignature, stop = new AbortController();
    const args = { id, format, options: $state.snapshot(previewOptions), attachments: { watermark_id: imageWatermarkEnabled ? watermarkImage?.id : null }, progress: new Channel<unknown>() };
    refreshing = true;
    const work = (async () => {
      try {
        const result = await runPreviewOperation(() => native<EditedPreview>("preview_edits", args), stop.signal);
        if (stop.signal.aborted || selectedId !== id) return;
        const first = !currentEdit;
        editedPreview = result;
        editedSignature = signature;
        showingEdit = true;
        if (first) after = true;
        status = "Edit preview ready. Nothing saved.";
        if (error === refreshProblem) error = "";
        refreshProblem = "";
      } catch (e) {
        // Shown in place, where a wrong setting (such as text that doesn't fit) can be fixed.
        if (!stop.signal.aborted) error = refreshProblem = message(e);
      }
    })();
    const run = { stop, done: work };
    autoRun = run;
    await work;
    if (autoRun === run) { autoRun = null; refreshing = false; }
  }
  // Shown state: while it is set, the Preview button returns so the person can try again.
  let refreshProblem = $state("");
  async function previewEdits() {
    if (
      busy ||
      choosing ||
      !selected ||
      flattenBlocked ||
      exportBlocked ||
      !settingsValid
    )
      return;
    busy = true;
    await stopRefresh();
    editingPreview = true;
    error = "";
    // A new preview opens fitted, unless the user picks a zoom while it is being made.
    const zoomWhenStarted = previewZoom;
    const controller = new AbortController();
    editAbort = controller;
    const id = selected.id,
      signature = editSignature;
    const previewFormat = format,
      options = previewOptions;
    const watermark = imageWatermarkEnabled ? watermarkImage?.id : null;
    status = "Preparing an edit preview. Nothing will be saved…";
    const progress = new Channel<{ input_id: string; stage: string }>();
    progress.onmessage = (event) => {
      if (editingPreview)
        status =
          event.stage === "committing"
            ? "Finalizing edit preview…"
            : `${stages[event.stage] ?? "Processing…"} Preview only.`;
    };
    try {
      const result = await runPreviewOperation(
        () =>
          invoke<EditedPreview>("preview_edits", {
            id,
            format: previewFormat,
            options,
            attachments: { watermark_id: watermark },
            progress,
          }),
        controller.signal,
      );
      if (controller.signal.aborted) {
        status = "Preview stopped. Nothing saved.";
        return;
      }
      editedPreview = result;
      editedSignature = signature;
      if (selectedId === id) {
        showingEdit = true;
        after = true;
        comparing = false;
        if (previewZoom === zoomWhenStarted) previewZoom = "fit";
      }
      status = "Edit preview ready. Nothing saved.";
      refreshProblem = "";
    } catch (e) {
      if (controller.signal.aborted) status = "Preview stopped. Nothing saved.";
      else {
        error = message(e);
        status = "The preview could not be prepared. Nothing saved.";
      }
    } finally {
      editingPreview = false;
      editAbort = undefined;
      busy = false;
    }
  }
  async function run() {
    if (
      busy ||
      !files.length ||
      flattenBlocked ||
      exportBlocked ||
      !optionsValid
    )
      return;
    busy = true;
    savedWith = saveSignature;
    await stopRefresh();
    comparing = false;
    error = "";
    results = [];
    failures = [];
    after = false;
    editedPreview = null;
    showingEdit = false;
    status = "Preparing your new files…";
    const progress = new Channel<{ input_id: string; stage: string }>();
    progress.onmessage = (event) => {
      if (busy)
        status = `${stages[event.stage] ?? "Processing…"} ${files.find((f) => f.id === event.input_id)?.name ?? ""}`;
    };
    try {
      const receipt = await invoke<Receipt>("run_job", {
        ids: files.map((f) => f.id),
        attachments: {
          watermark_id: imageWatermarkEnabled ? watermarkImage?.id : null,
          output_directory_id:
            outputMode === "folder" ? outputFolder?.id : null,
          redactions: Object.fromEntries(
            files
              .map((f) => [f.id, redactionsFor(f.id)] as const)
              .filter(([, areas]) => areas.length),
          ),
        },
        format,
        options: imageOptions,
        progress,
      });
      results = receipt.results;
      failures = receipt.failures;
      if (results.length || failures.length)
        void recordHistory({
          operation: imageToolId,
          title: selectedTool?.title ?? "Image editor",
          files: files.length,
          failed: failures.length,
          cancelled: receipt.cancelled,
          input_formats: [...new Set(files.map((f) => f.info.format))],
          input_bytes: files.reduce((n, f) => n + (f.info.bytes ?? 0), 0),
          outputs: results.map((r) => ({ id: r.id, bytes: r.bytes, width: r.width, height: r.height })),
          settings: historySettings(),
        });
      status = receipt.cancelled
        ? results.length ? `Stopped. ${results.length} finished file${results.length === 1 ? "" : "s"} kept.` : "Stopped. Nothing was saved."
        : `${results.length} new file${results.length === 1 ? " is" : "s are"} ready${failures.length ? `; ${failures.length} could not be processed` : ""}.`;
      after = !!results.length;
    } catch (e) {
      error = message(e);
      status = "Your original files are unchanged.";
    } finally {
      busy = false;
    }
  }
  let historyVersion = $state(0);
  /** Settings safe to reuse later: session-only tokens are dropped. */
  function historySettings() {
    const v = captureSettings();
    const left = [v.imageWatermarkEnabled && "the watermark picture", v.outputMode === "folder" && "the output folder"].filter(Boolean);
    return { ...v, outputFolder: null, outputMode: v.outputMode === "folder" ? "originals" : v.outputMode, watermarkImage: null, imageWatermarkEnabled: false, left };
  }
  async function recordHistory(record: Record<string, unknown>) {
    try {
      await invoke("history_record", { record });
      historyVersion++;
    } catch {
      /* History is optional; processing results are unaffected. */
    }
  }
  function repeatFromHistory(entry: HistoryEntry) {
    if (busy || utilityBusy || choosing) return;
    noteUse(entry.operation);
    if (entry.operation === "all") {
      remember();
      navigateTool(0, false);
      imageToolId = "all";
      needsTool = false;
    } else activateImageTool(entry.operation);
    const saved = entry.settings as ReturnType<typeof captureSettings> | null;
    const usable = !!saved && typeof saved === "object" && "format" in saved;
    // What History does not keep has to be chosen again, and is named.
    const again: string[] = usable ? [...((saved as { left?: string[] }).left ?? [])] : [];
    if (usable) {
      restoreSettings({ ...captureSettings(), ...saved, outputFolder: null, watermarkImage: null });
      if (cropping && files.length && !cropValid) { resetCrop(); again.push("the crop"); }
    }
    if (outputDefault.folder) { outputFolder = outputDefault.folder; outputMode = "folder"; }
    const missing = again.filter((x) => x !== "the output folder" || !outputDefault.folder);
    status = !usable ? `${entry.title} is open.`
      : `${entry.title} is ready with the settings you used before.${missing.length ? ` Choose ${missing.join(" and ")} again.` : ""}`;
  }
  async function cancel() {
    editAbort?.abort();
    status = "Stopping after the current safe checkpoint…";
    try {
      await invoke("cancel_job");
    } catch (e) {
      error = message(e);
    }
  }
  async function reveal(id: string) {
    try {
      await invoke("reveal_result", { id });
    } catch (e) {
      error = message(e);
    }
  }
  async function showLicenses(thirdParty = false) {
    try {
      licenseTitle = thirdParty ? "Third-party notices" : "Apache License 2.0";
      licenses = await invoke<string>("license_text", { thirdParty });
    } catch (e) {
      error = message(e);
    }
  }
  let appearanceTicket = 0;
  async function changeAppearance(
    value: AppearancePreference,
    control: HTMLElement,
  ) {
    const ticket = ++appearanceTicket;
    const focused = await getCurrentWindow()
      .isFocused()
      .catch(() => false);
    if (ticket !== appearanceTicket) return;
    await revealAppearance(() => window.StudioAppearance.set(value), control, {
      forceFallback: !focused,
    });
  }
  async function syncAppearance() {
    appearance = window.StudioAppearance.preference();
    dark = window.StudioAppearance.theme() === "dark";
    await getCurrentWindow()
      .setTheme(appearance === "system" ? null : appearance)
      .catch(() => {
        error = "The window appearance could not be updated.";
      });
  }
  let navWidth = $state(216),
    fileWidth = $state(240),
    settingsWidth = $state(312);
  let filesCollapsed = $state(false),
    focusPreview = $state(false);
  let previewPan = $state({ x: 0.5, y: 0.5 });
  function captureSettings() {
    return $state.snapshot({
      format,
      colourPolicy,
      width,
      resize,
      resizeMode,
      height,
      percent,
      allowUpscale,
      cropping,
      cropX,
      cropY,
      cropWidth,
      cropHeight,
      cropAspect,
      canvasEnabled,
      canvasWidth,
      canvasHeight,
      canvasAnchor,
      canvasTransparent,
      canvasColour,
      borderEnabled,
      borderWidth,
      borderColour,
      metadataOpen,
      metadataPolicy,
      paletteOpen,
      paletteSize,
      outputMode,
      outputFolder,
      namingEnabled,
      nameTemplate,
      nameIndex,
      imageWatermarkEnabled,
      watermarkImage,
      imageMarkWidth,
      imageMarkOpacity,
      imageMarkMargin,
      imageMarkAnchor,
      imageMarkUpscale,
      textWatermarkEnabled,
      watermarkText,
      watermarkSize,
      watermarkOpacity,
      watermarkMargin,
      watermarkAnchor,
      watermarkColour,
      watermarkAngle, watermarkRepeat, watermarkGap,
      imageMarkAngle, imageMarkRepeat, imageMarkGap,
      tone: { ...tone },
      straighten,
      adjusting,
      sharpen,
      denoise,
      autoLevels,
      background,
      quality,
      avifQuality,
      heicQuality,
      webpCompression,
      webpQuality,
      pngCompression,
      dpiEnabled,
      dpi,
      gifAlpha,
      gifCutoff,
      iconSizes,
      targetEnabled,
      targetKB,
      minQuality,
      allowDownscale,
      rotate,
      flipH,
      flipV,
      moreEditsOpen,
      exportOptionsOpen,
    });
  }
  function restoreSettings(v: ReturnType<typeof captureSettings>) {
    format = v.format;
    colourPolicy = v.colourPolicy;
    width = v.width;
    resize = v.resize;
    resizeMode = v.resizeMode;
    height = v.height;
    percent = v.percent;
    allowUpscale = v.allowUpscale;
    cropping = v.cropping;
    cropX = v.cropX;
    cropY = v.cropY;
    cropWidth = v.cropWidth;
    cropHeight = v.cropHeight;
    cropAspect = v.cropAspect;
    canvasEnabled = v.canvasEnabled;
    canvasWidth = v.canvasWidth;
    canvasHeight = v.canvasHeight;
    canvasAnchor = v.canvasAnchor;
    canvasTransparent = v.canvasTransparent;
    canvasColour = v.canvasColour;
    borderEnabled = v.borderEnabled;
    borderWidth = v.borderWidth;
    borderColour = v.borderColour;
    metadataOpen = v.metadataOpen;
    metadataPolicy = v.metadataPolicy;
    paletteOpen = v.paletteOpen;
    paletteSize = v.paletteSize;
    outputMode = v.outputMode;
    outputFolder = v.outputFolder;
    namingEnabled = v.namingEnabled;
    nameTemplate = v.nameTemplate;
    nameIndex = v.nameIndex;
    imageWatermarkEnabled = v.imageWatermarkEnabled;
    watermarkImage = v.watermarkImage;
    imageMarkWidth = v.imageMarkWidth;
    imageMarkOpacity = v.imageMarkOpacity;
    imageMarkMargin = v.imageMarkMargin;
    imageMarkAnchor = v.imageMarkAnchor;
    imageMarkUpscale = v.imageMarkUpscale;
    textWatermarkEnabled = v.textWatermarkEnabled;
    watermarkText = v.watermarkText;
    watermarkSize = v.watermarkSize;
    watermarkOpacity = v.watermarkOpacity;
    watermarkMargin = v.watermarkMargin;
    watermarkAnchor = v.watermarkAnchor;
    watermarkColour = v.watermarkColour;
    adjusting = v.adjusting;
    // History kept these one by one before looks existed.
    const older = Object.fromEntries(Object.entries(v).filter(([key]) => key in NEUTRAL)) as Partial<Tone>;
    setTone({ ...NEUTRAL, ...older, ...v.tone });
    straighten = v.straighten ?? 0;
    ({ watermarkAngle = 0, watermarkRepeat = false, watermarkGap = 80, imageMarkAngle = 0, imageMarkRepeat = false, imageMarkGap = 80 } = v);
    sharpen = v.sharpen ?? 0;
    denoise = v.denoise ?? 0;
    autoLevels = v.autoLevels ?? false;
    background = v.background;
    quality = v.quality;
    avifQuality = v.avifQuality ?? 70;
    heicQuality = v.heicQuality ?? 80;
    webpCompression = v.webpCompression;
    webpChosen = true;
    webpQuality = v.webpQuality;
    pngCompression = v.pngCompression;
    dpiEnabled = v.dpiEnabled ?? false;
    dpi = v.dpi ?? 300;
    gifAlpha = v.gifAlpha;
    gifCutoff = v.gifCutoff;
    iconSizes = v.iconSizes;
    targetEnabled = v.targetEnabled;
    targetKB = v.targetKB;
    minQuality = v.minQuality;
    allowDownscale = v.allowDownscale;
    rotate = v.rotate;
    flipH = v.flipH;
    flipV = v.flipV;
    moreEditsOpen = v.moreEditsOpen;
    exportOptionsOpen = v.exportOptionsOpen;
  }
  type Route = {
    index: number;
    tool: string;
    catalog: boolean;
    options: ReturnType<typeof captureSettings>;
    /** The pictures the settings were for. */
    pictures: string;
  };
  let history = $state<Route[]>([]),
    future = $state<Route[]>([]);
  function route(): Route {
    return {
      index: home
        ? 4
        : allTools
          ? 10
        : settings
          ? 5
          : imagePdf
            ? 7
          : combineImages
            ? 8
          : splitImage
            ? 9
            : pdfTools
            ? 6
            : filesView
            ? filesIndex
            : animations
              ? 3
              : utilities
                ? 19
                : activity
                  ? 1
                  : 0,
      tool: pdfTools ? pdfMode : filesView ? filesTool : imageToolId,
      catalog: needsTool,
      options: captureSettings(),
      pictures: pictureIds(),
    };
  }
  function remember() {
    history = [...history, route()].slice(-40);
    future = [];
  }
  function restore(r: Route) {
    navigateTool(r.index, false);
    if (r.index === 6) pdfMode = r.tool;
    else if (familyForIndex(r.index)) filesTool = r.tool;
    else imageToolId = r.tool;
    needsTool = r.catalog;
    restoreSettings(r.options);
    // A crop is pixels of the pictures it was drawn on, so it never moves to others.
    if (cropping && files.length && r.pictures !== pictureIds()) resetCrop();
  }
  const pictureIds = () => files.map((f) => f.id).join();
  /** Settings and History can be read while files are worked on, and only the way back to that work is open. */
  const visiting = $derived((busy || utilityBusy) && !choosing && (settings || activity));
  function backToWork() {
    while (visiting && history.length) travel();
  }
  /** Where the last work was started, so its notice can lead back to the result from anywhere. */
  let workRoute: Route | undefined;
  /** Another tool was opened in the same workspace since, which clears the result there. */
  let workReplaced = false;
  $effect(() => {
    if (busy || utilityBusy) untrack(() => { if (!visiting) { workRoute = route(); workReplaced = false; } });
  });
  $effect(() => {
    const tools = { pdf: pdfMode, files: filesTool, images: imageToolId };
    if (!workRoute || busy || utilityBusy) return;
    const place = workRoute.index === 6 ? "pdf" : familyForIndex(workRoute.index) ? "files" : "images";
    if (tools[place] !== workRoute.tool) workReplaced = true;
  });
  function showResult() {
    if (busy || utilityBusy) return backToWork();
    if (!workRoute) return;
    if (workReplaced) return navigateTool(1);
    remember();
    restore(workRoute);
  }
  function travel(forward = false) {
    if (choosing || ((busy || utilityBusy) && (forward || !visiting))) return;
    const list = forward ? future : history;
    if (!list.length) return;
    const target = list[list.length - 1];
    if (forward) {
      history = [...history, route()];
      future = future.slice(0, -1);
    } else {
      future = [...future, route()];
      history = history.slice(0, -1);
    }
    restore(target);
  }
  let sidebarCollapsed = $state(false);
  let interfaceScale = $state(1);
  let lastScaleKey = -Infinity;
  async function setInterfaceScale(value: number) {
    interfaceScale = clampScale(value);
    interfaceScale = await applyScale(interfaceScale);
  }
  let navigationButton: HTMLButtonElement | undefined = $state();
  function navigateTool(index: number, record=true) {
    if (choosing || ((busy || utilityBusy) && record && ![1, 5].includes(index))) return;
    if(record)remember();
    if(index===0 && record)needsTool=true;
    if(index===0 && !record && matchMedia('(max-width: 1400px)').matches)sidebarCollapsed=true;
    if(index===4 && !matchMedia('(max-width: 850px)').matches){try{sidebarCollapsed=localStorage.getItem('filewirl-sidebar')==='compact';}catch{}}
    imagePdf = index === 7;
    combineImages = index === 8;
    splitImage = index === 9;
    // Going back names its own tool. Blanking it first would reset that tool's settings and result.
    if (record && index === 6 && !pdfTools) pdfMode = "";
    pdfTools = index === 6;
    if (pdfTools) waitingPdfs = 0;
    const family = familyForIndex(index);
    if (record && family && (!filesView || filesIndex !== index)) filesTool = "";
    filesView = !!family;
    if (family) { filesIndex = index; waitingFiles = 0; }
    home = index === 4;
    mixedHandoff = index === 20;
    allTools = index === 10 || mixedHandoff;
    settings = index === 5;
    animations = index === 3;
    utilities = index === 19;
    activity = index === 1;
    aboutDialog?.close();
    if (matchMedia("(max-width: 850px)").matches) sidebarCollapsed = true;
    void tick().then(() =>
      document.querySelector<HTMLElement>("main > section h1, main > div:not([hidden]) h1")?.focus(),
    );
  }
  function closeSidebar() {
    sidebarCollapsed = true;
    try {
      localStorage.setItem("filewirl-sidebar", "compact");
    } catch {}
    void tick().then(() => navigationButton?.focus());
  }
  function toggleSidebar() {
    sidebarCollapsed = !sidebarCollapsed;
    try {
      localStorage.setItem(
        "filewirl-sidebar",
        sidebarCollapsed ? "compact" : "expanded",
      );
    } catch {}
  }
  onMount(() => {
    void loadUpdates();
    void loadPerformance();
    try {
      const saved = localStorage.getItem("filewirl-sidebar");
      sidebarCollapsed = saved
        ? saved === "compact"
        : matchMedia("(max-width: 850px)").matches;
    } catch {}
    const shortcuts = (event: KeyboardEvent) => {
      // Option+arrow moves by word in macOS text fields, so Alt is only for other systems.
      if(!isMac && event.altKey && ['ArrowLeft','ArrowRight'].includes(event.key)){event.preventDefault();travel(event.key==='ArrowRight');return;}
      if ((event.metaKey||event.ctrlKey)&&['[',']'].includes(event.key)){event.preventDefault();travel(event.key===']');return;}
      if (!(event.metaKey || event.ctrlKey) || event.altKey) return;
      if (event.key.toLowerCase() === "k") {
        event.preventDefault();
        // Home has its own prominent search; everywhere else opens the palette.
        if (home && homeSearch && !searchOpen) homeSearch.focus();
        else searchOpen = !searchOpen;
      } else if (/^[1-5]$/.test(event.key)) {
        event.preventDefault();
        // Home, Images, PDF, File utilities, History: the sidebar order.
        navigateTool([4, 0, 6, 2, 1][Number(event.key) - 1]);
      } else if (event.key === "\\") {
        event.preventDefault();
        toggleSidebar();
      }
    };
    const compactWindow = matchMedia("(max-width: 850px)");
    const resizeNavigation = () => {
      // The window's width decides here: the saved choice and the focus stay as they are.
      if (compactWindow.matches) sidebarCollapsed = true;
      else {
        try {
          sidebarCollapsed =
            localStorage.getItem("filewirl-sidebar") === "compact";
        } catch {}
      }
    };
    compactWindow.addEventListener("change", resizeNavigation);
    addEventListener("keydown", shortcuts);
    // Capture phase: interface scale wins over focused canvases and inputs.
    const scaleKeys = (event: KeyboardEvent) => {
      const action = scaleShortcut(event);
      if (action === null) return;
      event.preventDefault();
      event.stopPropagation();
      if (event.repeat && action === 0) return;
      lastScaleKey = performance.now();
      void setInterfaceScale(action === 0 ? 1 : stepScale(interfaceScale, action));
    };
    addEventListener("keydown", scaleKeys, { capture: true });
    // macOS View menu items arrive here; a key press that WebKit already
    // handled can also reach the menu, so ignore an immediate repeat.
    const zoomMenu = new Channel<number>();
    zoomMenu.onmessage = (action) => {
      if (performance.now() - lastScaleKey < 250) return;
      void setInterfaceScale(action === 0 ? 1 : stepScale(interfaceScale, action > 0 ? 1 : -1));
    };
    void invoke("subscribe_interface_zoom", { updates: zoomMenu }).catch(() => {});
    void setInterfaceScale(savedScale());
    addEventListener("studio-appearance", syncAppearance);
    const escapeDrop = (event: KeyboardEvent) => {
      if (event.key === "Escape" && dropState === "loading") {
        event.preventDefault();
        void cancelDrop();
      } else if (
        event.key === "Escape" &&
        !sidebarCollapsed &&
        compactWindow.matches &&
        !document.querySelector("dialog[open]")
      ) {
        event.preventDefault();
        closeSidebar();
      }
    };
    addEventListener("keydown", escapeDrop);
    void (async () => {
      try {
        await syncAppearance();
        const updates = new Channel<ImageDropUpdate>();
        updates.onmessage = receiveDrop;
        await invoke("subscribe_image_drop", { updates });
        const initial = await invoke<{
          host_settings?: boolean;
          image_pdf?: boolean;
          files: FileItem[];
          format?: Format;
          watermark?: FileItem;
          destination?: OutputFolder;
          smoke: boolean;
          checksum: boolean;
          animation?: boolean;
          all_frames?: boolean;
          palette?: boolean;
          metadata?: boolean;
          preview?: boolean;
          edit_preview?: boolean;
          drop_smoke?: boolean;
          resize?: {
            png_compression?: PngCompression | null;
            dpi?: number | null;
            webp_compression?: WebpCompression | null;
            quality?: number | null;
            target_bytes?: number | null;
            min_quality?: number;
            allow_downscale?: boolean;
            icon_sizes?: number[];
            gif_transparency?: GifTransparency | null;
            colour_policy: "preserve" | "srgb";
            metadata?: MetadataPolicy;
            name_template?: string;
            name_index?: number;
            image_watermark?: {
              width_percent: number;
              opacity: number;
              anchor: string;
              margin: number;
              allow_upscale: boolean;
              layout?: { angle: number; repeat_gap: number | null };
            };
            text_watermark?: {
              text: string;
              font_size: number;
              opacity: number;
              anchor: string;
              margin: number;
              colour: number[];
              layout?: { angle: number; repeat_gap: number | null };
            };
            canvas?: {
              width: number;
              height: number;
              anchor: string;
              background: number[];
            };
            border?: { width: number; colour: number[] };
            adjustments?: {
              grayscale: boolean;
              exposure: number;
              contrast: number;
              saturation: number;
              sharpen?: number;
              denoise?: number;
              auto_levels?: boolean;
            } & Partial<Tone>;
            background?: number[];
            width?: number;
            height?: number;
            resize_percent?: number;
            keep_aspect: boolean;
            allow_upscale: boolean;
            rotate: number;
            straighten?: number;
            flip_horizontal: boolean;
            flip_vertical: boolean;
          };
          crop?: { x: number; y: number; width: number; height: number };
        }>("selection");
        if (initial.format) format = initial.format;
        dropSmoke = !!initial.drop_smoke;
        if (initial.animation) {
          animationSmoke = true;
          allFramesSmoke = !!initial.all_frames;
          animations = true;
        }
        hostSettings = !!initial.host_settings;
        imagePdf = !!initial.image_pdf;
        pdfSmoke = !!initial.image_pdf && (initial.smoke || !!initial.drop_smoke);
        files = initial.files;
        home = !initial.files.length && !initial.animation && !initial.checksum && !initial.smoke && !initial.drop_smoke && !initial.image_pdf;
        watermarkImage = initial.watermark ?? null;
        await loadOutputDefault();
        outputFolder = initial.destination ?? outputDefault.folder;
        if (outputFolder) outputMode = "folder";
        selectedId = files[0]?.id ?? "";
        if (initial.resize) {
          const value = initial.resize;
          if (value.webp_compression) {
            webpCompression = value.webp_compression;
            webpChosen = true;
          }
          if (value.target_bytes != null) {
            targetEnabled = true;
            targetKB = value.target_bytes / 1000;
          }
          if (value.min_quality != null) minQuality = value.min_quality;
          if (value.allow_downscale != null)
            allowDownscale = value.allow_downscale;
          if (value.quality !== null && value.quality !== undefined) {
            if (format === "webp") webpQuality = value.quality;
            else if (format === "avif") avifQuality = value.quality;
            else if (format === "heic") heicQuality = value.quality;
            else quality = value.quality;
          }

          if (value.png_compression) pngCompression = value.png_compression;
          if (value.dpi) {
            dpiEnabled = true;
            dpi = value.dpi;
          }
          if (value.icon_sizes?.length) iconSizes = value.icon_sizes.join(",");
          if (value.gif_transparency) {
            gifAlpha = value.gif_transparency.mode;
            if (value.gif_transparency.mode === "threshold")
              gifCutoff = value.gif_transparency.cutoff;
          }
          colourPolicy = value.colour_policy;
          resize = !!(value.width || value.height || value.resize_percent);
          if (value.metadata) metadataPolicy = value.metadata;
          if (value.name_template) {
            namingEnabled = true;
            nameTemplate = value.name_template;
            nameIndex = value.name_index ?? 1;
          }
          if (value.image_watermark) {
            const mark = value.image_watermark;
            imageWatermarkEnabled = true;
            imageMarkWidth = mark.width_percent;
            imageMarkOpacity = mark.opacity;
            imageMarkAnchor = mark.anchor;
            imageMarkMargin = mark.margin;
            imageMarkUpscale = mark.allow_upscale;
            imageMarkAngle = mark.layout?.angle ?? 0;
            imageMarkRepeat = !!mark.layout?.repeat_gap;
            imageMarkGap = mark.layout?.repeat_gap ?? 80;
          }
          if (value.text_watermark) {
            const mark = value.text_watermark;
            textWatermarkEnabled = true;
            watermarkText = mark.text;
            watermarkSize = mark.font_size;
            watermarkOpacity = mark.opacity;
            watermarkAnchor = mark.anchor;
            watermarkMargin = mark.margin;
            watermarkAngle = mark.layout?.angle ?? 0;
            watermarkRepeat = !!mark.layout?.repeat_gap;
            watermarkGap = mark.layout?.repeat_gap ?? 80;
            watermarkColour =
              "#" +
              mark.colour.map((v) => v.toString(16).padStart(2, "0")).join("");
          }
          if (value.canvas) {
            canvasEnabled = true;
            canvasWidth = value.canvas.width;
            canvasHeight = value.canvas.height;
            canvasAnchor = value.canvas.anchor;
            canvasTransparent = value.canvas.background[3] === 0;
            canvasColour =
              "#" +
              value.canvas.background
                .slice(0, 3)
                .map((v) => v.toString(16).padStart(2, "0"))
                .join("");
          }
          if (value.border) {
            borderEnabled = true;
            borderWidth = value.border.width;
            borderColour =
              "#" +
              value.border.colour
                .slice(0, 3)
                .map((v) => v.toString(16).padStart(2, "0"))
                .join("");
          }
          if (value.adjustments) {
            adjusting = true;
            const known = Object.fromEntries(Object.entries(value.adjustments).filter(([key]) => key in NEUTRAL)) as Partial<Tone>;
            setTone({ ...NEUTRAL, ...known, exposure: value.adjustments.exposure / 10 });
            sharpen = value.adjustments.sharpen ?? 0;
            denoise = value.adjustments.denoise ?? 0;
            autoLevels = value.adjustments.auto_levels ?? false;
          }
          if (value.background)
            background =
              "#" +
              value.background
                .map((v) => v.toString(16).padStart(2, "0"))
                .join("");
          resizeMode = value.resize_percent
            ? "percent"
            : !value.keep_aspect
              ? "exact"
              : value.height
                ? "fit"
                : "width";
          width = value.width ?? 1200;
          height = value.height ?? 1200;
          percent = value.resize_percent ?? 50;
          allowUpscale = value.allow_upscale;
          rotate = value.rotate;
          straighten = (value.straighten ?? 0) / 10;
          flipH = value.flip_horizontal;
          flipV = value.flip_vertical;
        }
        if (initial.crop) {
          cropping = true;
          cropX = initial.crop.x;
          cropY = initial.crop.y;
          cropWidth = initial.crop.width;
          cropHeight = initial.crop.height;
        }
        moreEditsOpen = adjusting || canvasEnabled || borderEnabled || textWatermarkEnabled || imageWatermarkEnabled;
        exportOptionsOpen = outputMode === "folder" || namingEnabled;
        dropReady = true;
        const handoffs = new Channel<null>();
        handoffs.onmessage = () => { handoffWaiting = true; };
        void invoke("subscribe_handoff", { updates: handoffs }).catch(() => {});
        checksumSmoke = initial.checksum;
        utilities = initial.checksum;
        if (
          initial.smoke &&
          !initial.checksum &&
          !initial.animation &&
          !initial.image_pdf &&
          !error
        ) {
          if (initial.palette) paletteOpen = true;
          if (initial.metadata) metadataOpen = true;
          await tick();
          if (initial.metadata) metadataButton?.click();
          else if (initial.palette) void extractPalette();
          else if (initial.edit_preview) void previewEdits();
          else if (!initial.preview) void run();
        }
      } catch {
        error =
          "Open Studio from the built desktop app to use local file tools.";
      }
    })();
    return () => {
      compactWindow.removeEventListener("change", resizeNavigation);
      removeEventListener("keydown", shortcuts);
      removeEventListener("keydown", scaleKeys, { capture: true });
      removeEventListener("studio-appearance", syncAppearance);
      removeEventListener("keydown", escapeDrop);
      if (dropReady)
        void invoke("enable_image_drop", { enabled: false }).catch(() => {});
    };
  });
  const navGroups = $derived.by(() => {
    const isCurrent = (tool: (typeof tools)[number]) =>
      !aboutOpen && (tool.index === 4 ? home : tool.index === 10 ? allTools : !home && !allTools && !settings && (tool.index === 2 ? utilities || (filesView && filesIndex === 2) : tool.index === 1 ? activity : tool.index === 6 ? pdfTools || pdfFileTool : familyForIndex(tool.index) ? filesView && filesIndex === tool.index && !pdfFileTool : !utilities && !activity && !pdfTools && !filesView));
    const item = (tool: (typeof tools)[number]) => ({ index: tool.index, title: tool.title, icon: tool.icon, current: isCurrent(tool), count: tool.index === 0 ? files.length : tool.index === 1 ? results.length : 0 });
    const home_ = tools.filter((t) => t.index === 4 || t.index === 10);
    const library = tools.filter((t) => t.index === 1);
    const categories = tools.filter((t) => ![4, 10, 1].includes(t.index));
    return [{ items: home_.map(item) }, { caption: "Categories", items: categories.map(item) }, { caption: "Library", items: library.map(item) }];
  });
  /* The image workspace shows once images are chosen and a tool is picked. */
  const imageWorkspace = $derived(!needsTool && !activity && files.length > 0);
  $effect(() => {
    showWork.run = showResult;
  });
  // The image tools' own bar leaves with their page, so a run seen from Settings or History is told here.
  let imagesAway = false;
  $effect(() => {
    const away = settings || activity, what = files.length === 1 ? "1 file" : `${files.length} files`;
    if (busy && away) {
      imagesAway = true;
      notify("processing", `Working on ${what}`, undefined, "tool-run", { actions: [{ label: "Show", run: backToWork }] });
    } else if (imagesAway) {
      imagesAway = false;
      if (!away || /\b(stopped|cancell?ed)\b/i.test(status)) dismissKey("tool-run");
      else if (failures.length && results.length) notify("partial", "Finished with some problems", status, "tool-run", { actions: [{ label: "Show result", run: showResult }] });
      else if (error || failures.length) notify("error", "That didn’t finish", error || status, "tool-run");
      else notify("success", `Finished ${what}`, undefined, "tool-run", { actions: [{ label: "Show result", run: showResult }] });
    }
  });
  let trayOpen = $state(false);
  let thumbs = $state<Record<string, string>>({});
  const thumbRequested = new Set<string>(), thumbFailed = new Set<string>();
  $effect(() => {
    if (!imageWorkspace) return;
    const controller = new AbortController();
    const wanted = files.filter((f) => f.info.editable && !thumbRequested.has(f.id)).slice(0, 80);
    void (async () => {
      for (const f of wanted) {
        if (controller.signal.aborted) return;
        const uri = await requestPreview(f.id, 96, controller.signal, true).catch(() => null);
        // An abandoned request is asked again; one that failed gets a second try.
        if (controller.signal.aborted) return;
        if (uri) thumbs[f.id] = uri;
        if (uri || thumbFailed.has(f.id)) thumbRequested.add(f.id);
        else thumbFailed.add(f.id);
      }
    })();
    return () => controller.abort();
  });
  const imageManagerItems = $derived<ManagerItem[]>(files.map((f) => ({
    id: f.id,
    name: f.name,
    kind: f.info.format.toUpperCase(),
    meta: `${f.info.width} × ${f.info.height}${f.info.bytes ? ` · ${sizes(f.info.bytes)}` : ""}`,
    thumb: thumbs[f.id],
    status: results.some((r) => r.input_id === f.id) ? "done" : failures.some((x) => x.input_id === f.id) ? "failed" : "ready",
  })));
</script>


<div
  class:dark
  class:image-workspace={!needsTool && !imagePdf && !combineImages && !splitImage && !pdfTools && !filesView && !home && !allTools && !settings && !animations &&
    !utilities &&
    !activity &&
    files.length > 0}
  class:sidebar-collapsed={sidebarCollapsed}
  class:files-collapsed={filesCollapsed}
  class:focus-preview={focusPreview}
  class:animation-mode={animations}
  style={`--nav-width:${navWidth}px;--file-width:${fileWidth}px;--settings-width:${settingsWidth}px`}
  class="studio"
>
  {#if !sidebarCollapsed}<button
      class="nav-scrim"
      aria-label="Dismiss navigation"
      tabindex="-1"
      onclick={closeSidebar}
    ></button>{/if}
  <Sidebar
    groups={navGroups}
    collapsed={sidebarCollapsed}
    disabled={busy || utilityBusy || choosing}
    navigationBusy={busy || utilityBusy}
    {dark}
    settingsCurrent={settings && !aboutOpen}
    aboutCurrent={aboutOpen}
    version={updates.version || appVersion}
    {logo}
    {modKey}
    onnavigate={navigateTool}
    onsearch={() => (searchOpen = true)}
    onabout={openAbout}
    ontheme={(event) => changeAppearance(dark ? "light" : "dark", event.currentTarget as HTMLElement)}
    onclose={closeSidebar}
  />
  <CommandPalette bind:open={searchOpen} disabled={busy || utilityBusy || choosing} selected={selectedFormats} onselect={activateImageTool} onnavigate={go} />
  <PanelHandle label="Navigation width" bind:value={navWidth} min={192} max={280} initial={216} storageKey="filewirl-nav-width"/>
  <main id="workspace" data-cat={navGroups.flatMap((g) => g.items).find((i) => i.current)?.icon}>
    <TopBar
      {crumbs}
      collapsed={sidebarCollapsed}
      {modKey}
      canBack={!!history.length && !choosing && ((!busy && !utilityBusy) || visiting)}
      canForward={!!future.length && !busy && !utilityBusy && !choosing}
      onToggle={toggleSidebar}
      onBack={() => travel()}
      onForward={() => travel(true)}
      bind:toggleButton={navigationButton}
    >
      {#snippet status()}{#if handoffTaking}<span class="handoff-progress" role="status">{opening?.total ? `Reading ${opening.completed.toLocaleString()} of ${opening.total.toLocaleString()} files…` : opening ? `Looking in the folder… ${opening.completed.toLocaleString()} files` : "Opening selected files…"}</span>{#if opening}<button class="text-link" onclick={() => void invoke("cancel_handoff")}>Cancel</button>{/if}{/if}{/snippet}
    </TopBar>
    {#if utilities || utilityOpened}
      <div hidden={!utilities}>
        <ChecksumWorkspace bind:busy={utilityBusy} smoke={checksumSmoke} />
      </div>
    {/if}
    {#if animations || animationOpened}<div hidden={!animations}>
        <AnimationWorkspace
          bind:busy={utilityBusy}
          smoke={animationSmoke}
          {allFramesSmoke}
        />
      </div>{/if}
    {#if home}
      <Home
        bind:query={homeQuery}
        bind:input={homeSearch}
        locked={busy || utilityBusy || choosing}
        {selectedFormats}
        {dropState}
        {dropCount}
        formats={homeFormats}
        {tryRequests}
        tools={popularTools}
        used={usedTools}
        favourites={favouriteTools}
        families={homeFamilies}
        recent={recentRuns}
        release={pendingRelease() ? { name: pendingRelease()!.name, tag: pendingRelease()!.tag, current: updates.result?.current } : null}
        {error}
        totalTools={toolRegistry.length}
        {relativeTime}
        onchoose={() => chooseAny()}
        onfolder={() => chooseAny(true)}
        onselect={activateImageTool}
        onnavigate={go}
        ontry={tryRequest}
        onopentool={(id) => { noteUse(id); activateImageTool(id); }}
        onrepeat={repeatFromHistory}
        onupdate={openAbout}
        onremind={remindLater}
        ondismiss={dismissRelease}
      />
    {:else if allTools && mixedHandoff}
      <section class="heading"><div><h1 tabindex="-1">Opened files</h1>{#if handoffGroups.length}<p>{openedFrom || "Choose a file type to see its tools."}</p>{/if}</div>
        {#if handoffGroups.length && !handoffGroups.some(([category]) => category === "utilities")}<button class="secondary" onclick={() => go("utilities")}>Use all files in File utilities</button>{/if}
      </section>
      {#if skippedNote}<p class="catalog-notice" role="status">{skippedNote}</p>{/if}
      {#each handoffGroups as [category, group] (category)}
        {@const family = tools.find((tool) => tool.index === (category === "images" ? 0 : category === "pdf" ? 6 : familyForCategory(category)?.index))}
        <section class="opened-file-group" aria-label={family?.title ?? category}>
          <header class="catalog-section family">
            <OperationIcon kind={family?.icon ?? "document"} size={28} />
            <h2>{family?.title ?? category}</h2>
            <p>{group.length} {group.length === 1 ? "file" : "files"}</p>
            <button class="catalog-more" onclick={() => go(category)} disabled={busy || utilityBusy || choosing}>View {family?.title ?? category} tools</button>
          </header>
          <ul class="opened-file-list">{#each group.slice(0, 12) as file}<li title={file.name}>{file.name}</li>{/each}{#if group.length > 12}<li class="more">and {(group.length - 12).toLocaleString()} more</li>{/if}</ul>
          <div class="home-chips">
            {#each handoffSuggestions(category, group) as tool (tool.id)}
              <button class="recent-chip" disabled={busy || utilityBusy || choosing} onclick={() => { noteUse(tool.id); activateImageTool(tool.id); }}>
                <OperationIcon kind={tool.icon} size={20} />{tool.title}
              </button>
            {/each}
          </div>
        </section>
      {/each}
    {:else if allTools}
      <section class="heading"><div><h1 tabindex="-1">All tools</h1><p>Every tool Filewirl offers today. Search by task or format, or filter by file type.</p></div></section>
      <ToolCatalog layout="all" onselect={activateImageTool} onopen={(family)=>{remember();navigateTool(family==="images"?0:family==="pdf"?6:fileFamilies.find(f=>f.id===family)?.index??2);}} disabled={busy||utilityBusy||choosing} bind:query={catalogQuery} bind:group={catalogGroup} bind:filter={catalogFilter}/>
    {:else if settings}
      <div class="settings-layout">
        <nav class="settings-nav" aria-label="Settings sections">
          <h1 tabindex="-1">Settings</h1>
          <p class="settings-sub">Everything stays on this computer.</p>
          {#each [["general","General","M12 3v3m0 12v3M3 12h3m12 0h3M5.6 5.6l2.1 2.1m8.6 8.6 2.1 2.1m0-12.8-2.1 2.1m-8.6 8.6-2.1 2.1M12 9a3 3 0 1 0 0 6 3 3 0 0 0 0-6"],["appearance","Appearance","M12 3a9 9 0 1 0 9 9c0-.5-.4-1-1-1a4 4 0 0 1-4-4c0-.6-.5-1-1-1-.7-.2-2-3-3-3z"],["output","Files and output","M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"],["performance","Performance","M4 17a8 8 0 1 1 16 0M12 17l4-5"],["wirl","Wirl and startup","M13 3 5 14h6l-1 7 8-11h-6z"],["privacy","Privacy and history","M12 3 5 6v5c0 4.5 3 8 7 10 4-2 7-5.500 7-10V6zm-3 9 2 2 4-4"],["updates","Updates","M20 12a8 8 0 1 1-2.500-5.800M20 4v5h-5"],["shortcuts","Keyboard shortcuts","M3 7h18v10H3zM7 11h.01M11 11h.01M15 11h.01M8 14h8"],["advanced","Advanced","M4 6h10M18 6h2M4 12h4M12 12h8M4 18h12M20 18h0M14 4v4M8 10v4M16 16v4"]] as [id,label,icon]}
            <button class="settings-tab" aria-current={settingsSection===id?"page":undefined} onclick={()=>{settingsSection=id;}}>
              <svg viewBox="0 0 24 24" width="18" height="18" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d={icon}/></svg>{label}
            </button>
          {/each}
        </nav>
        <section class="preferences" aria-label="Studio settings">
          <section class="pref-group" id="pref-general-panel" hidden={settingsSection!=="general"} aria-labelledby="pref-general"><header class="pref-head"><h2 id="pref-general">General</h2><p>Search, the tools Home remembers and how things are set now.</p></header>
            <div class="pref-row"><div><strong>Find any tool</strong><p>Search understands everyday requests, such as “make this photo smaller” or “word to pdf”.</p></div>
              <button class="secondary" onclick={()=>{searchOpen=true;}}><kbd>{modKey}</kbd> <kbd>K</kbd> Search</button></div>
            <div class="pref-row"><div><strong>Favourite and most used tools</strong><p>{toolPrefs.favourites.length} favourite{toolPrefs.favourites.length===1?"":"s"} and {toolPrefs.recent.length} recent tool{toolPrefs.recent.length===1?"":"s"} remembered on this computer. Home puts the ones you use most first.</p></div>
              <button class="secondary" disabled={!toolPrefs.favourites.length&&!toolPrefs.recent.length} onclick={async()=>{if(await ask({title:"Forget favourites and most used tools?",body:"Your files and History are not affected.",action:"Forget",danger:true}))resetToolPrefs();}}>Reset</button></div>
            <h3 class="pref-sub">At a glance</h3>
            <div class="pref-glance">
              {#each [
                ["appearance", "Appearance", `${appearance === "system" ? "System" : appearance === "dark" ? "Dark" : "Light"} · ${Math.round(interfaceScale * 100)}%`],
                ["output", "New files go", outputDefault.folder ? outputDefault.folder.name : "Beside the originals"],
                ["privacy", "History", settingsHistory ? (settingsHistory.enabled ? "On, kept on this computer" : "Off") : "Kept on this computer"],
                ["shortcuts", "Keyboard", `${modKey} K finds any tool`],
              ] as [id, label, value] (id)}
                <button type="button" onclick={() => (settingsSection = id)}><span>{label}</span><strong title={value}>{value}</strong></button>
              {/each}
            </div>
            <h3 class="pref-sub">Support Filewirl</h3>
            <div class="pref-row"><div><strong>Help keep Filewirl free</strong><p>Optional, and nothing is locked either way. Both links open in your browser.</p></div>
              <SupportButtons onsupport={openSupport} /></div>
            <div class="pref-row"><div><strong>Support note</strong><p>A small note at the bottom of Home, at most once every three days and never while files are being worked on. Your choice is kept on this computer.</p></div>
              <label class="pref-switch"><input type="checkbox" checked={supportNote} onchange={(event)=>{allowSupportNote(event.currentTarget.checked);supportNote=supportNoteAllowed();event.currentTarget.checked=supportNote;}}/> Show</label></div>
          </section>
          <section class="pref-group" id="pref-appearance-panel" hidden={settingsSection!=="appearance"} aria-labelledby="pref-appearance"><header class="pref-head"><h2 id="pref-appearance">Appearance</h2><p>Colours, text size and the sidebar.</p></header>
            <div class="pref-row"><div><strong id="pref-theme">Theme</strong><p>{appearance === "system" ? "Following your computer’s appearance." : `Always ${appearance}.`}</p></div>
              <div class="theme-cards" role="radiogroup" aria-labelledby="pref-theme">
                {#each [["system","System"],["light","Light"],["dark","Dark"]] as [value,label]}
                  <label class={`theme-card t-${value}`}><input type="radio" name="appearance-preference" {value} checked={appearance===value} onchange={(event) => changeAppearance(value as AppearancePreference, event.currentTarget)}/><span class="theme-prev" aria-hidden="true"><i></i><i></i><i></i></span><span>{label}</span></label>
                {/each}
              </div></div>
            <div class="pref-row"><div><strong>Interface size</strong><p>Text, controls and panels scale together. {modKey} + and {modKey} − also work; {modKey} 0 resets.</p></div>
              <div class="scale-control" role="group" aria-label="Interface size">
                <button aria-label="Smaller interface" onclick={()=>setInterfaceScale(stepScale(interfaceScale,-1))} disabled={interfaceScale<=minScale}><svg viewBox="0 0 16 16" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" aria-hidden="true"><path d="M3.5 8h9"/></svg></button>
                <output aria-live="polite" aria-label="Current interface size">{Math.round(interfaceScale*100)}%</output>
                <button aria-label="Larger interface" onclick={()=>setInterfaceScale(stepScale(interfaceScale,1))} disabled={interfaceScale>=maxScale}><svg viewBox="0 0 16 16" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" aria-hidden="true"><path d="M3.5 8h9M8 3.5v9"/></svg></button>
                <button class="scale-reset" onclick={()=>setInterfaceScale(1)} disabled={interfaceScale===1}>Reset</button>
              </div></div>
            <div class="pref-row"><div><strong>Sidebar</strong><p>Show labels, or only icons for more room. {modKey} \ switches.</p></div>
              <div class="segmented" role="radiogroup" aria-label="Sidebar">
                <label><input type="radio" name="sidebar-preference" checked={!sidebarCollapsed} onchange={()=>{if(sidebarCollapsed)toggleSidebar();}}/>Labels</label>
                <label><input type="radio" name="sidebar-preference" checked={sidebarCollapsed} onchange={()=>{if(!sidebarCollapsed)toggleSidebar();}}/>Icons</label>
              </div></div>
          </section>
          <section class="pref-group" id="pref-output-panel" hidden={settingsSection!=="output"} aria-labelledby="pref-output"><header class="pref-head"><h2 id="pref-output">Files and output</h2><p>Where results go and what happens to your originals.</p></header>
            <div class="pref-row"><div><strong>Where new files go</strong><p>{outputDefault.folder ? `Studio tools start with the folder “${outputDefault.folder.name}”. Wirl’s quick actions still save beside the originals.` : "Beside the originals, unless you choose a folder here or in a tool."} A name that’s taken gets a number; existing files are never replaced.</p>{#if outputDefault.missing}<p class="pref-note">The saved folder “{outputDefault.missing}” is not there, so files go beside the originals.</p>{/if}</div>
              <div class="pref-actions">
                <button class="secondary" disabled={busy||utilityBusy} onclick={()=>changeOutputDefault(chooseOutputDefault)}>Choose folder…</button>
                {#if outputDefault.folder||outputDefault.missing}<button class="secondary" disabled={busy||utilityBusy} onclick={()=>changeOutputDefault(clearOutputDefault)}>Beside originals</button>{/if}
              </div></div>
            <div class="pref-row"><div><strong>Originals</strong><p>Every tool writes new files and checks them before saving. Only Rename files can change an original’s name, and only after you confirm.</p></div></div>
          </section>
          <section class="pref-group" id="pref-performance-panel" hidden={settingsSection!=="performance"} aria-labelledby="pref-performance"><header class="pref-head"><h2 id="pref-performance">Performance</h2><p>How much of this computer Filewirl may use.</p></header>
            <PerformancePanel />
          </section>
          <section class="pref-group" id="pref-wirl-panel" hidden={settingsSection!=="wirl"} aria-labelledby="pref-wirl"><header class="pref-head"><h2 id="pref-wirl">Wirl and startup</h2><p>Quick actions outside the main window.</p></header>
            <div class="pref-row"><div><strong>Wirl</strong><p>{onMac ? "Quick actions from the menu bar and Finder: when Wirl appears, its quality preset, and whether Filewirl starts when you log in." : "Drag files and drop them on an action, without opening Studio first. It’s also in the tray and your file manager’s menu."}</p></div>
              {#if hostSettings}<button class="secondary" onclick={async()=>{try{await invoke("open_wirl_settings");}catch(e){error=message(e);}}}>Open Wirl settings</button>{:else if onMac}<p class="pref-note">Available in the Filewirl app, or from the Wirl menu-bar icon.</p>{/if}</div>
            <DesktopSettings />
          </section>
          <section class="pref-group" id="pref-privacy-panel" hidden={settingsSection!=="privacy"} aria-labelledby="pref-privacy"><header class="pref-head"><h2 id="pref-privacy">Privacy and history</h2><p>What is kept, and where.</p></header>
            <div class="pref-row"><div><strong>Offline by design</strong><p>Files are processed on this computer. Nothing is uploaded and there is no usage tracking.</p></div></div>
            <div class="pref-row"><div><strong>History</strong><p>{settingsHistory ? (settingsHistory.enabled ? `On, kept for ${settingsHistory.retention_days ? `${settingsHistory.retention_days} days` : "until cleared"} · ${settingsHistory.entries.length} ${settingsHistory.entries.length === 1 ? "entry" : "entries"}` : "Off. Nothing new is recorded.") : "A private list of what you made, on this computer."}</p></div>
              <div class="pref-actions">
                {#if settingsHistory}<label class="pref-switch"><input type="checkbox" aria-label="Keep history" checked={settingsHistory.enabled} disabled={savingHistory} onchange={(event) => setHistoryEnabled(event.currentTarget)}/> Keep</label>{/if}
                <button class="secondary" onclick={()=>navigateTool(1)}>Open History</button>
              </div></div>
            {#if historySettingsError}<p class="pref-note" role="alert">{historySettingsError}</p>{/if}
          </section>
          <section class="pref-group" id="pref-updates-panel" hidden={settingsSection!=="updates"} aria-labelledby="pref-updates"><header class="pref-head"><h2 id="pref-updates">Updates</h2><p>Check for new versions, and choose how they arrive.</p></header>
            <UpdatePanel variant="settings" />
          </section>
          <section class="pref-group" id="pref-shortcuts-panel" hidden={settingsSection!=="shortcuts"} aria-labelledby="pref-shortcuts"><header class="pref-head"><h2 id="pref-shortcuts">Keyboard shortcuts</h2><p>Everything here can be done from the keyboard.</p></header>
            <dl class="pref-shortcuts"><dt>Find a tool</dt><dd><kbd>{modKey}</kbd><kbd>K</kbd></dd><dt>Home · Images · PDF · File utilities · History</dt><dd><kbd>{modKey}</kbd><kbd>1–5</kbd></dd><dt>Show or hide the sidebar</dt><dd><kbd>{modKey}</kbd><kbd>\</kbd></dd><dt>Back · Forward</dt><dd><kbd>{modKey}</kbd><kbd>[</kbd> · <kbd>{modKey}</kbd><kbd>]</kbd></dd><dt>Interface size</dt><dd><kbd>{modKey}</kbd><kbd>+</kbd> · <kbd>{modKey}</kbd><kbd>−</kbd> · <kbd>{modKey}</kbd><kbd>0</kbd></dd></dl>
          </section>
          <section class="pref-group" id="pref-advanced-panel" hidden={settingsSection!=="advanced"} aria-labelledby="pref-advanced"><header class="pref-head"><h2 id="pref-advanced">Advanced</h2><p>Encoders, diagnostics and starting over.</p></header>
            <div class="pref-row"><div><strong>Audio and video encoders</strong><p>{writable || "WAV and FLAC are always built in. Other formats depend on this installation."}</p></div></div>
            {#if codecs.length}
              <div class="pref-row"><div><strong>Phone video: H.264, HEVC and AAC</strong>
                <p>Filewirl's bundled engine includes none of these. It uses what this computer has, and only when it is there.</p>
                {#each codecs as c (c.codec)}<p><strong>{c.codec}</strong>Opens with: {routes(c.decode)}. Saves with: {routes(c.encode)}.{#each c.notes as note}{` ${note}`}{/each}</p>{/each}
              </div></div>
            {/if}
            <div class="pref-row"><div><strong>Welcome tour</strong><p>What Filewirl does, how it keeps your files private, where results go and how to open files.</p></div>
              <button class="secondary" onclick={showWelcome}>Show welcome</button></div>
            <div class="pref-row"><div><strong>About and licences</strong><p>Version, author and the open-source software Filewirl uses.</p></div>
              <button class="secondary" onclick={openAbout}>About Filewirl</button></div>
            <div class="pref-row"><div><strong>Temporary files</strong><p>Removes what an interrupted job left in the system’s temporary folder, once it is an hour old.</p></div>
              <button class="secondary" disabled={busy||utilityBusy} onclick={clearTemporary}>Clear</button></div>
            <div class="pref-row"><div><strong>Diagnostics</strong><p>Version, system and encoders, to paste into a bug report. Nothing is sent.</p></div>
              <button class="secondary" onclick={copyDiagnostics}>Copy</button></div>
            <div class="pref-row"><div><strong>Reset settings</strong><p>Back to the defaults. History, favourites and your files stay.</p></div>
              <button class="secondary" disabled={busy||utilityBusy} onclick={resetSettingsToDefaults}>Reset…</button></div>
            {#if diagnosticsText}<textarea readonly rows="6" style="width:100%;box-sizing:border-box" aria-label="Diagnostics text" value={diagnosticsText}></textarea>{/if}
          </section>
        </section>
      </div>
    {/if}
    <!-- Combine, Split and Images to PDF share the image chooser and drops; their failures show here. -->
    {#if error && (imagePdf || combineImages || splitImage)}<div role="alert" use:intoView class="error">{error}</div>{/if}
    {#if pdfOpened || imagePdf}<div hidden={!imagePdf}><ImagesPdfWorkspace {files} hovering={dropState === "hover"} onchoose={(append=false)=>choose(append)} onclear={clear} onsaved={(saved)=>recordHistory({operation:"images-pdf",title:"Images to PDF",files:files.length,failed:0,cancelled:false,input_formats:[...new Set(files.map(f=>f.info.format))],input_bytes:files.reduce((n,f)=>n+(f.info.bytes??0),0),outputs:[{id:saved.id,bytes:saved.bytes,width:0,height:0}],settings:null})} bind:busy={utilityBusy} smoke={pdfSmoke}/></div>{/if}
    {#if combineOpened || combineImages}<div hidden={!combineImages}><CombineWorkspace {files} hovering={dropState === "hover"} active={combineImages} request={combinePreset} onchoose={(append=false)=>choose(append)} onclear={clear} onsaved={(saved)=>recordHistory({operation:"combine",title:"Combine images",files:saved.images,failed:0,cancelled:false,input_formats:[...new Set(files.map(f=>f.info.format))],input_bytes:files.reduce((n,f)=>n+(f.info.bytes??0),0),outputs:[{id:saved.id,bytes:saved.bytes,width:saved.width,height:saved.height}],settings:null})} bind:busy={utilityBusy}/></div>{/if}
    {#if splitOpened || splitImage}<div hidden={!splitImage}><SplitWorkspace {files} hovering={dropState === "hover"} active={splitImage} preset={splitPreset} onchoose={()=>choose(false)} onclear={clear} onsaved={(saved,file)=>recordHistory({operation:"split",title:"Split image",files:1,failed:0,cancelled:false,input_formats:[file.info.format],input_bytes:file.info.bytes??0,outputs:[{id:saved.id,bytes:saved.bytes,width:0,height:0}],settings:null})} bind:busy={utilityBusy}/></div>{/if}
    {#snippet otherFiles()}
      {#if waitingFiles}<p><OperationIcon kind="document" size={22}/><span>{waitingFiles === 1 ? "1 other file" : `${waitingFiles} other files`} from the same selection {waitingFiles === 1 ? "is" : "are"} ready in the file tools.</span><button class="secondary" onclick={openFiles} disabled={busy||utilityBusy||choosing}>Open {waitingFiles === 1 ? "file" : "files"}</button></p>{/if}
    {/snippet}
    {#if pdfTools || pdfToolsOpened}<div hidden={!pdfTools}>
      {#if !pdfMode}
        <section class="heading"><div><h1 tabindex="-1">PDF tools</h1><p>{pdfCatalogSelection.names.length ? "Choose what to do with your selection." : "Arrange, compress and protect documents."}</p></div></section>
        {#if pdfCatalogSelection.names.length}
          <ul class="opened-file-list" aria-label="Selected PDFs">{#each pdfCatalogSelection.names as name}<li title={name}>{name}</li>{/each}</ul>
        {/if}
        {#if skippedNote}<p class="catalog-notice" role="status">{skippedNote}</p>{/if}
        {#if waitingFiles}<div class="selection-groups" role="status">{@render otherFiles()}</div>{/if}
        {#if pdfCatalogSelection.problems.length || pdfCatalogSelection.status}
          <div class="catalog-notice" role="status">
            {#if pdfCatalogSelection.status}<p>{pdfCatalogSelection.status}</p>{/if}
            {#each pdfCatalogSelection.problems as problem}<p>{problem}</p>{/each}
          </div>
        {/if}
        <ToolCatalog category="pdf" allowed={pdfCatalogSelection.names.length ? toolsForFiles(["pdf"]) : undefined} disabled={utilityBusy} onselect={activateImageTool}/>
      {/if}
      {#key handoffRevision}
        <div hidden={!pdfMode}><PdfToolsWorkspace mode={pdfWorkspaceMode} pages={pdfPagesPreset} format={pdfFormatPreset} active={pdfTools && !!pdfMode} browsing={pdfTools && !pdfMode} bind:catalogSelection={pdfCatalogSelection} bind:busy={utilityBusy} onsaved={recordPdf}/></div>
      {/key}
    </div>{/if}
    {#if filesView || filesOpened}<div hidden={!filesView}>
      {#if !filesTool}<section class="heading"><div><span class="heading-icon"><OperationIcon kind={filesFamily.icon} size={36} /></span><h1 tabindex="-1">{filesFamily.title}</h1><p>{displayedFiles.length ? "Choose what to do with your selection." : filesFamily.description}</p></div>
          {#if displayedFiles.length}<div class="selection-bar"><span class="selection-count" title={displayedFiles.map((f) => f.name).join(", ")}>{displayedFiles.length === 1 ? displayedFiles[0].name : `${displayedFiles.length} files`} selected</span><button class="text-link" onclick={() => filesWorkspace?.clearAll()} disabled={utilityBusy}>Clear</button></div>{/if}</section>
        {#if skippedNote}<p class="catalog-notice" role="status">{skippedNote}</p>{/if}
        {#if displayedFiles.length}
          <ul class="opened-file-list" aria-label="Selected files">{#each displayedFiles as file}<li title={file.name}>{file.name}</li>{/each}</ul>
        {/if}
        <ToolCatalog category={filesFamily.category} formats={displayedFiles.map((f) => f.format)} allowed={handedInputs.length && displayedFiles.length ? toolsForFiles(displayedFiles.map((f) => f.format)) : undefined} disabled={utilityBusy} onselect={activateImageTool}/>{/if}
      {#key handoffRevision}
        <div hidden={!filesTool}><FilesWorkspace bind:this={filesWorkspace} bind:selection={filesSelection} family={filesFamily} bind:tool={filesTool} preset={filesPreset} active={filesView} bind:busy={utilityBusy} systemMedia={onMac} bind:arriving={filesArriving} onsaved={recordFiles} onfamily={(f)=>{filesIndex=f.index;}}/></div>
      {/key}
    </div>{/if}
    {#if !imagePdf && !combineImages && !splitImage && !home && !allTools && !settings && !utilities && !animations && !pdfTools && !filesView}
      {#snippet imgNotices()}
      {#if error && !(imageToolId === "palette" && !needsTool && files.length && !activity)}<div role="alert" use:intoView class="error">{error}</div>{/if}
      {#if !activity&&(waitingPdfs||waitingFiles||skippedNote)&&!home}<div class="selection-groups" role="status">
          {@render otherFiles()}
          {#if waitingPdfs}<p><OperationIcon kind="pdf" size={22}/><span>{waitingPdfs === 1 ? "1 PDF" : `${waitingPdfs} PDFs`} from the same selection {waitingPdfs === 1 ? "is" : "are"} ready in PDF tools.</span><button class="secondary" onclick={()=>{ navigateTool(6); pdfMode = ""; }} disabled={busy||utilityBusy||choosing}>Open {waitingPdfs === 1 ? "PDF" : "PDFs"}</button></p>{/if}
          {#if skippedNote}<p><span>{skippedNote}</span><button class="text-link" onclick={()=>(skippedNote="")}>Dismiss</button></p>{/if}
        </div>{/if}
      {#each failures as failure}<div role="alert" class="error">
          <strong>{failure.name}</strong> — {failure.message}
        </div>{/each}
      {/snippet}
      {#if !imageWorkspace}
      <section class="heading" class:tool-identity={!!selectedTool && !needsTool && !activity}>
        <div>
          {#if selectedTool && !needsTool && !activity}<span class="heading-icon"><OperationIcon kind={selectedTool.icon} size={36} /></span>{/if}
          <h1 tabindex="-1">{activity ? "History" : needsTool?"Images":selectedTool?.title??"Image tools"}</h1>
          <p>
            {activity
              ? "Open, find or repeat your recent work."
              : needsTool?(files.length?"Choose what to do with your selection.":"Convert, refine and create. All on your computer."):selectedTool?.description??"Edit, compare, and save new copies."}
          </p>
        </div>
        {#if files.length&&!activity&&needsTool}<div class="selection-bar">
          {#if needsTool}<button class="selection-summary" aria-expanded={selectionOpen} aria-controls="selection-details" onclick={()=>selectionOpen=!selectionOpen}>
            <span class="selection-stack" aria-hidden="true">{#each files.slice(0,3) as file (file.id)}<ImageThumbnail id={file.id}/>{/each}</span>
            <span>{files.length} {files.length===1?"image":"images"} selected</span><span class="chevron" aria-hidden="true">{selectionOpen?"▴":"▾"}</span>
          </button>{:else}<span class="selection-count">{files.length} {files.length===1?"image":"images"} selected</span>{/if}
          <button class="text-link" onclick={clear} disabled={busy || choosing}>Clear</button>
          <button class="choose" onclick={() => choose(true)} disabled={busy || choosing}>
            {choosing ? "Opening chooser…" : "+ Add images"}
          </button>
        </div>{/if}
      </section>
      {/if}
      {#if files.length&&!activity&&needsTool&&selectionOpen}<ul id="selection-details" class="selection-details" aria-label="Selected images">
        {#each files as file (file.id)}<li>
          <ImageThumbnail id={file.id}/>
          <span class="selection-name" title={file.name}>{file.name}</span>
          <span class="selection-meta">{file.info.format.toUpperCase()} · {file.info.width} × {file.info.height}{file.info.bytes?` · ${sizes(file.info.bytes)}`:""}</span>
          <button class="selection-remove" aria-label={`Remove ${file.name} from the selection`} title="Remove from selection (the file stays on your computer)" onclick={()=>removeFile(file.id)} disabled={busy||choosing}>×</button>
        </li>{/each}
      </ul>{/if}
      {#if !imageWorkspace}{@render imgNotices()}{/if}
      {#if needsTool&&!activity&&suggestedTools.length}<section class="suggested-tools" aria-labelledby="suggested-heading"><h2 id="suggested-heading">Suggested for {files.length === 1 ? "this image" : `these ${files.length} images`}</h2><div class="home-chips">{#each suggestedTools as tool (tool.id)}<button class="recent-chip" disabled={busy||utilityBusy||choosing||checkingTools} onclick={()=>{noteUse(tool.id);activateImageTool(tool.id);}}><OperationIcon kind={tool.icon} size={20} />{tool.title}</button>{/each}</div></section>{/if}
      {#if needsTool&&!activity}<div class="category-intro"><button class="preview-edit" onclick={()=>{remember();needsTool=false;imageToolId="all";if(matchMedia('(max-width: 1400px)').matches)sidebarCollapsed=true;}}>Full image editor</button><p>Choose a focused tool below, or combine edits in one workspace.</p></div><ToolCatalog bind:query={imageQuery} category="images" allowed={allowedTools} disabled={busy||utilityBusy||choosing||checkingTools} onselect={activateImageTool}/>
      {:else if activity}
        {#if results.length}<section class="session" aria-label="Completed files">
          <h2 class="session-title">This session</h2>
          {#each results as result}<article>
              <span class="file-glyph" aria-hidden="true">↗</span>
              <div>
                <h2>{result.name}</h2>
                <p>
                  {result.width} × {result.height} · {sizes(result.bytes)} · separate
                  copy
                </p>
              </div>
              <button
                onclick={() => reveal(result.id)}
                aria-label={`Show ${result.name} in folder`}
              >
                Show in folder
              </button>
            </article>{/each}
        </section>{/if}
        <HistoryWorkspace version={historyVersion} onrepeat={repeatFromHistory} disabled={busy || utilityBusy || choosing} />
      {:else if !files.length}
        <DropStart icon={selectedTool?.icon ?? "convert"} title="Drop images here" label="Choose images" hovering={dropState === "hover"} note={imageInputs(isMac).join(" · ")}>
          {#snippet actions()}<button class="choose" onclick={() => choose()} disabled={choosing}>{choosing ? "Reading…" : "Choose images"}</button>{/snippet}
        </DropStart>
      {:else}
        <ToolWorkspace hasStage={true} settingsTitle="Settings">
          {#snippet wsHeader()}
            <ToolHeader icon={selectedTool?.icon ?? "convert"} title={selectedTool?.title ?? "Image tools"} description={selectedTool?.description ?? ""} />
          {/snippet}
          {#snippet wsNotices()}{@render imgNotices()}{/snippet}
          {#snippet wsTray()}
            <FileTray
              items={imageManagerItems}
              activeId={selectedId}
              bind:expanded={trayOpen}
              total={sizes(files.reduce((sum, f) => sum + (f.info.bytes || 0), 0))}
              ordered={true}
              busy={busy || choosing}
              {choosing}
              selectable={files.length > 1}
              canReplace={false}
              onactivate={(id) => { if (id !== selectedId) selectedId = id; }}
              onmove={(id, to) => { const at = files.findIndex((f) => f.id === id); const target = files[to]; if (at >= 0 && target) reorderFile(id, target.id); }}
              onremove={(ids) => { markedFiles = ids; removeMarked(); }}
              onadd={() => choose(true)}
              onclear={clear}
            />
          {/snippet}
          {#snippet wsStage()}
          <section class="preview-area" aria-label="Image preview">
            <div class="stage-frame">
            <div class="preview-toolbar" class:reserved={!(output || currentEdit)} inert={!(output || currentEdit)}>
                <div
                  class="view-switch"
                  aria-label="Preview version"
                >
                  <button
                    class:active={!after && !comparing}
                    onclick={() => {
                      after = false;
                      comparing = false;
                    }}
                    aria-pressed={!after && !comparing}
                  >
                    Before
                  </button>{#if output}<button
                      class:active={after && !showingEdit && !comparing}
                      onclick={() => {
                        after = true;
                        showingEdit = false;
                        comparing = false;
                      }}
                      aria-pressed={after && !showingEdit && !comparing}
                    >
                      After
                    </button>{/if}{#if currentEdit}<button
                      class:active={after && showingEdit && !comparing}
                      aria-pressed={after && showingEdit && !comparing}
                      onclick={() => {
                        showingEdit = true;
                        after = true;
                        comparing = false;
                      }}
                    >
                      Edit preview
                    </button>{/if}{#if inputPreview && activeCopyPreview}<button
                      class:active={comparing}
                      aria-pressed={comparing}
                      onclick={() => (comparing = true)}
                    >
                      Compare
                    </button>{/if}
                </div>
            </div>
            {#if comparing && selected && activeCopy && selected.info.width===activeCopy.width && selected.info.height===activeCopy.height}<div class="comparison-controls"><button aria-pressed={!wipeComparison} onclick={()=>wipeComparison=false}>Side by side</button><button aria-pressed={wipeComparison} onclick={()=>wipeComparison=true}>Before / after slider</button>{#if wipeComparison}<label>Reveal edited<input aria-label="Reveal edited image" type="range" min="0" max="100" bind:value={comparisonSplit}/></label>{/if}</div>{/if}
            <div
              class="image-stage"
              class:crop-stage={(cropping || redacting) &&
                !after &&
                !comparing &&
                !!inputPreview}
              class:comparison-stage={comparing &&
                !!inputPreview &&
                !!activeCopyPreview}
            >
              {#if previewLoading}<p>
                  Preparing preview…
                </p>{:else if comparing && inputPreview && activeCopyPreview && selected && activeCopy}
                {#if wipeComparison && selected.info.width===activeCopy.width && selected.info.height===activeCopy.height}
                  <ImageViewer source={inputPreview} name={`Original ${selected.name}`} comparisonSource={activeCopyPreview} split={comparisonSplit} bind:zoom={previewZoom} bind:pan={previewPan} onfit={p=>fitPercent=p}/>
                {:else}
                <div
                  class="comparison"
                  aria-label={showingEdit
                    ? "Original and edit preview"
                    : "Original and saved result"}
                >
                  <figure>
                    <ImageViewer
                      source={inputPreview}
                      name={`Original ${selected.name}`}
                      onfit={p=>fitPercent=p}
                      bind:zoom={previewZoom}
                      bind:pan={previewPan}
                    />
                    <figcaption>
                      <strong>Original</strong><span>
                        {selected.info.width} × {selected.info.height} · {sizes(
                          selected.info.bytes,
                        )}
                      </span>
                    </figcaption>
                  </figure>
                  <figure>
                    <ImageViewer
                      source={activeCopyPreview}
                      name={`${showingEdit ? "Preview" : "Saved"} ${activeCopy.name}`}
                      bind:zoom={previewZoom}
                      bind:pan={previewPan}
                    />
                    <figcaption>
                      <strong>
                        {showingEdit ? "Edit preview" : "Saved copy"}
                      </strong><span>
                        {activeCopy.width} × {activeCopy.height} · {sizes(
                          activeCopy.bytes,
                        )}
                      </span>
                    </figcaption>
                  </figure>
                </div>{/if}
              {:else if after && activeCopyPreview}<ImageViewer
                  source={activeCopyPreview}
                  name={`${showingEdit ? "Edit preview" : "New copy"} of ${selected?.name}`}
                  onfit={p=>fitPercent=p}
                  bind:zoom={previewZoom}
                      bind:pan={previewPan}
                />
              {:else if !after && inputPreview}
                {#if redacting && selected}
                  <RedactPreview
                    source={inputPreview}
                    name={selected.name}
                    width={selected.info.width}
                    height={selected.info.height}
                    areas={redactAreas[selected.id] ?? []}
                    selected={redactSelected}
                    style={redactStyle}
                    disabled={busy}
                    onchange={(areas) => (redactAreas[selected!.id] = areas)}
                    onselect={(index) => (redactSelected = index)}
                  />
                {:else if !cropping}<ImageViewer
                    source={inputPreview}
                    name={`Original ${selected?.name}`}
                    onfit={p=>fitPercent=p}
                    bind:zoom={previewZoom}
                      bind:pan={previewPan}
                  />
                {:else}<img
                    src={inputPreview}
                    alt={`Original ${selected?.name}`}
                    draggable="false"
                  />{/if}
                {#if cropping && selected}
                  <CropPreview
                    source={inputPreview}
                    aspect={cropRatio}
                    name={selected.name}
                    width={selected.info.width}
                    height={selected.info.height}
                    crop={{
                      x: cropX,
                      y: cropY,
                      width: cropWidth,
                      height: cropHeight,
                    }}
                    disabled={busy}
                    onchange={(value) => {
                      cropX = value.x;
                      cropY = value.y;
                      cropWidth = value.width;
                      cropHeight = value.height;
                    }}
                  />
                {/if}
              {:else}<div class="no-preview">
                  <span aria-hidden="true">▧</span>
                  <p>
                    {selected?.info.icc
                      ? "Preview is not available for this colour profile."
                      : "Preview is not available for this image."}
                  </p>
                  <small>Processing validates the actual file.</small>
                </div>{/if}
            </div>
            {#if inputPreview && (!(cropping || redacting) || after || comparing) && !previewLoading}
              <PreviewZoom bind:zoom={previewZoom} {fitPercent} oncenter={() => { previewPan = { x: 0.5, y: 0.5 }; }} />
            {/if}
            </div>
            <div class="image-caption">
              <strong>
                {comparing
                  ? showingEdit
                    ? "Original and edit preview"
                    : "Original and saved copy"
                  : after && activeCopy
                    ? activeCopy.name
                    : selected?.name}
              </strong><span>
                {comparing
                  ? showingEdit
                    ? "Trial encode · nothing saved"
                    : "Scaled previews · sizes from the actual files"
                  : after && activeCopy
                    ? `${activeCopy.width} × ${activeCopy.height} · ${sizes(activeCopy.bytes)}`
                    : `${selected?.info.width} × ${selected?.info.height} · ${sizes(selected?.info.bytes ?? 0)}`}
              </span>
            </div>
            <div class="preview-notes">
            {#if selected?.info.format === "ico"}<p class="icon-note">
                Using the largest of {selected.info.icon_images?.length ?? 1} ICO
                images ({selected.info.width} × {selected.info.height}). Other
                images remain in the original.
              </p>{/if}
            {#if currentEdit && showingEdit}<p
                class="edit-preview-note"
                role="status"
              >
                {refreshing
                  ? "Updating the preview…"
                  : editStale
                    ? "Settings changed. Update the edit preview."
                    : "Preview only. Nothing saved."}
                {#if currentEdit.webp_compression === "lossy"}
                  Lossy WebP · quality {currentEdit.quality}.{/if}
              </p>{/if}
            {#if output && !showingEdit}<div class="result-note">
                <span>
                  ✓ New copy saved{selected && selected.info.bytes > 0
                    ? output.bytes < selected.info.bytes
                      ? output.bytes / selected.info.bytes > 0.99
                        ? " · less than 1% smaller"
                        : ` · ${Math.floor((1 - output.bytes / selected.info.bytes) * 100)}% smaller`
                      : output.bytes > selected.info.bytes
                        ? " · larger than the original"
                        : " · same size"
                    : ""}
                  {#if output.webp_compression === "lossy"}
                    · lossy WebP · quality {output.quality}{/if}
                  {#if output.metadata_retained?.length}
                    · {output.metadata_retained.length} EXIF {output
                      .metadata_retained.length === 1
                      ? "field"
                      : "fields"} retained{/if}
                </span><button onclick={() => reveal(output.id)}>
                  Show in folder
                </button>
              </div>{/if}
            </div>
          </section>
          {/snippet}
          {#snippet wsSettings()}
            <SettingsPanel title="Settings" onreset={resetImageSettings} {busy}>
              {#if files.some(f => f.info.format === "svg")}<p class="help svg-policy">
                SVGs become images at their natural size (96 DPI) before edits. Text uses Filewirl Sans; outline text first to keep exact lettering. Linked/embedded images, external resources, scripts and animation are unsupported.
              </p>{/if}
            <fieldset disabled={busy}>
              <legend class="sr-only">Image settings</legend>
              {#snippet metadataSection()}
              <div hidden={!["all","metadata"].includes(imageToolId)}>
              <MetadataPanel
                bind:open={metadataOpen}
                bind:source={metadataSource}
                bind:policy={metadataPolicy}
                bind:inspectButton={metadataButton}
                result={metadataResult}
                disabled={busy || choosing}
                loading={metadataLoading}
                savedAvailable={!!output}
                oninspect={inspectMetadata}
              />
              </div>
              {/snippet}
              <!-- The metadata tool shows what it is named for before the output format. -->
              {#if imageToolId === "metadata"}{@render metadataSection()}<hr />{/if}
              <div hidden={!["all","convert","compress","icons","metadata"].includes(imageToolId)}>
              <h3 class="set-title">Format</h3>
              <FormatPicker bind:value={format} formats={conversionOutputChoices} describe={false} />
              <p class="help">{formatHelp[format]}</p>
              {#if exportBlocked}<p class="error">{profileProblem}</p>
              {:else if profileLost}<p class="help">{formatLabels[format]} can’t hold a photo’s colour profile, so colours are converted to sRGB. They look the same on most screens.</p>{/if}
              {#if format === "gif"}
                <div class="input-row"><span aria-hidden="true">GIF transparency</span><ChoiceSelect label="GIF transparency" bind:value={gifAlpha} options={[{ value: "threshold", label: "Hard edges" }, { value: "matte", label: "Matte background" }, { value: "preserve", label: "Keep binary transparency" }]} /></div>
                {#if gifAlpha === "threshold"}
                  <Stepper label="Alpha cutoff" min={1} max={255} defaultValue={128} bind:value={gifCutoff} help="Alpha below the cutoff becomes transparent; all other pixels become opaque." />
                {:else if gifAlpha === "matte"}
                  <ColorField label="GIF matte" bind:value={background} defaultValue="#ffffff" />
                {:else}<p class="help">
                    Keeps fully transparent or opaque pixels. Partial
                    transparency requires Hard edges or a matte background.
                  </p>{/if}
              {/if}
              {#if format === "ico"}
                <TextField label="Icon sizes" bind:value={iconSizes} maxlength={95} help="Comma-separated sizes, 1–256 pixels; up to 16 different sizes. Each square contains a centred image with transparent padding." error={iconSizesValid ? "" : "Choose distinct icon sizes from 1 to 256 pixels."} />
                <Toggle label="Allow enlargement" bind:checked={allowUpscale} disabledReason={colourBlocked ? "This colour profile cannot be resized yet." : ""} />
              {/if}
              {#if format === "webp"}
                <h3 class="set-title">Compression</h3>
                <Segmented label="Compression" hideLabel bind:value={webpCompression} onchange={() => (webpChosen = true)} options={[{ value: "lossless", label: "Lossless" }, { value: "lossy", label: "Smaller file" }]} />
                {#if webpCompression === "lossy"}{#key imageResets}<PresetChoice label="Quality" bind:value={webpQuality} presets={qualityPresets(65, 80, 92)} min={1} max={100} />{/key}
                  <p class="help">Colours change slightly to save space. Use Preview to compare sizes.</p>
                {:else}<p class="help">Keeps every pixel exactly. Files are larger.</p>{/if}
              {/if}
              {#if format === "avif"}<h3 class="set-title">Compression</h3>{#key imageResets}<PresetChoice label="Quality" bind:value={avifQuality} presets={qualityPresets(55, 70, 85)} min={1} max={100} />{/key}{/if}
              {#if format === "heic"}<h3 class="set-title">Compression</h3>{#key imageResets}<PresetChoice label="Quality" bind:value={heicQuality} presets={qualityPresets(65, 80, 92)} min={1} max={100} />{/key}{/if}
              {#if format === "jpeg"}<h3 class="set-title">Compression</h3>{#key imageResets}<PresetChoice label="Quality" bind:value={quality} presets={qualityPresets(70, 85, 93)} min={1} max={100} />{/key}{/if}
              {#if targetSupported}
                <Toggle label="Set a size limit" bind:checked={targetEnabled} />
                {#if targetEnabled}
                  <Segmented label="Common limits" bind:value={targetKB} options={[{ value: 100, label: "100 KB" }, { value: 200, label: "200 KB" }, { value: 500, label: "500 KB" }, { value: 1000, label: "1 MB" }]} />
                  {#if format === "avif"}<p class="help">AVIF is slow to encode, and a size limit takes several tries.</p>{/if}
                  {#key imageResets}<SizeField label="Maximum size" bind:value={targetKB} units={[{ id: "KB", factor: 1 }, { id: "MB", factor: 1000 }]} min={0.001} max={134217.728} help="1 KB is 1,000 bytes." />{/key}
                  <Toggle label="Allow smaller dimensions" bind:checked={allowDownscale} disabledReason={colourBlocked ? "This colour profile cannot be resized yet." : ""} />
                  <p class="help">
                    The chosen quality is the maximum; the search keeps the best
                    fitting quality. Dimensions change only when allowed. If no
                    result fits, nothing is saved.
                  </p>
                {/if}
              {/if}
              <details class="edit-disclosure" bind:open={exportAdvanced}>
                <summary>Advanced</summary>
              <Segmented label="Colour profile" bind:value={colourPolicy} options={[{ value: "preserve", label: "Keep original" }, { value: "srgb", label: "Convert to sRGB" }]} />
              {#if format === "jpeg"}<ColorField label="JPEG background" bind:value={background} defaultValue="#ffffff" />{/if}
              {#if format === "png"}
                <Segmented label="PNG compression" bind:value={pngCompression} options={[{ value: "fast", label: "Fast" }, { value: "balanced", label: "Balanced" }, { value: "high", label: "High effort" }]} help="All levels keep every pixel. Higher effort may take longer." />
              {/if}
              {#if format === "jpeg" || format === "png"}
                <Toggle label="Set print resolution" bind:checked={dpiEnabled} />
                {#if dpiEnabled}
                  <Stepper label="Pixels per inch (DPI)" min={1} max={10000} defaultValue={300} bind:value={dpi} />
                  <p class="help">
                    Changes the printed size only; pixels stay the same.
                    {#if files[0]?.info.width && dpiValid}At {dpi} DPI, {files[0].info.width} px prints
                      {(files[0].info.width / dpi * 2.54).toFixed(1)} cm wide.{/if}
                  </p>
                {/if}
              {/if}
              {#if targetSupported && targetEnabled}
                <Stepper label="Minimum quality" min={1} max={maximumQuality} defaultValue={Math.min(40, maximumQuality)} bind:value={minQuality} />
              {/if}
              </details>
              </div>
              <div hidden={!["all","redact"].includes(imageToolId)}>
                {#if imageToolId === "all"}
                  <Toggle label="Blur or hide areas" bind:checked={redacting} onchange={() => (redactSelected = null)} />
                {/if}
                {#if redacting}
                  <p class="help">
                    Drag over faces, number plates or text to hide them. Each
                    image keeps its own areas. Hidden pixels are replaced in the
                    saved copy, so they can't be recovered from it.
                  </p>
                  <div class="redact-styles" role="radiogroup" aria-label="How to hide">
                    {#each [["pixelate", "Pixelate", "Large blocks"], ["blur", "Blur", "Soft, detail removed"], ["fill", "Black box", "Solid black"]] as [value, label, note]}
                      <label class="redact-style">
                        <input type="radio" name="redact-style" {value} bind:group={redactStyle} />
                        <span class={`redact-swatch ${value}`} aria-hidden="true"></span>
                        <span><strong>{label}</strong><small>{note}</small></span>
                      </label>
                    {/each}
                  </div>
                  {#if redactStyle !== "fill"}
                    <SliderField label="Strength" min={10} max={100} step={5} bind:value={redactStrength} defaultValue={50} unit="%" />
                  {/if}
                  {#if selected}
                    {@const list = redactAreas[selected.id] ?? []}
                    <div class="redact-list-head">
                      <strong>{list.length === 1 ? "1 area" : `${list.length} areas`} in this image</strong>
                      <button type="button" onclick={addRedaction} disabled={busy || list.length >= 64}>Add area</button>
                    </div>
                    {#if list.length}
                      <ol class="redact-list">
                        {#each list as area, i}
                          <li class:selected={redactSelected === i}>
                            <button type="button" class="redact-pick" aria-pressed={redactSelected === i} onclick={() => (redactSelected = i)}>
                              Area {i + 1}<small>{area.width} × {area.height} px</small>
                            </button>
                            <button type="button" class="redact-remove" aria-label={`Remove area ${i + 1}`} onclick={() => { redactAreas[selected.id] = list.filter((_, j) => j !== i); redactSelected = null; }}>×</button>
                          </li>
                        {/each}
                      </ol>
                      <button type="button" class="crop-reset" onclick={() => { redactAreas[selected.id] = []; redactSelected = null; }}>Clear this image</button>
                    {/if}
                  {/if}
                  {#if files.length > 1}<p class="help">
                      {redactCount} {redactCount === 1 ? "area" : "areas"} across {files.length} images. Images without areas are saved unchanged apart from the format.
                    </p>{/if}
                  {#if !redactCount}<p class="help">Draw at least one area to continue.</p>{/if}
                  <hr />
                {/if}
              </div>
              <div hidden={!["all","crop"].includes(imageToolId)}>
              <hr />
              <Toggle label="Crop image" bind:checked={cropping} onchange={toggleCrop} />
              {#if cropping}
                <AspectPicker label="Crop aspect" bind:value={cropAspect} onchange={applyCropAspect} options={[{ value: "free", label: "Freeform", ratio: null }, ...Object.entries(cropRatios).map(([name, ratio]) => ({ value: name, label: name, ratio: ratio as [number, number], disabled: files.some((f) => f.info.width < ratio[0] || f.info.height < ratio[1]), reason: "An image is smaller than this shape." }))]} />
                <p class="help">
                  Drag a corner or edge to resize, drag inside to move, or enter
                  pixels. Crop happens before resize and rotation.
                </p>
                <div class="field-grid">
                  <Stepper compact label="X" min={0} max={16384} bind:value={cropX} onchange={() => syncCropSize("width")} />
                  <Stepper compact label="Y" min={0} max={16384} bind:value={cropY} onchange={() => syncCropSize("height")} />
                  <Stepper compact label="Crop width" min={cropRatio?.[0] ?? 1} max={16384} step={cropRatio?.[0] ?? 1} bind:value={cropWidth} onchange={() => syncCropSize("width")} />
                  <Stepper compact label="Crop height" min={cropRatio?.[1] ?? 1} max={16384} step={cropRatio?.[1] ?? 1} bind:value={cropHeight} onchange={() => syncCropSize("height")} />
                </div>
                <button class="crop-reset" type="button" onclick={resetCrop}>
                  Reset crop
                </button>
                {#if files.length > 1}<p class="help">
                    The same pixel rectangle applies to every image, so it starts
                    no larger than the smallest one.
                  </p>{/if}
                {#if !cropValid}<p class="error">
                    Keep the crop inside every selected image.
                  </p>{/if}
                <hr />
              {/if}
              </div>
              <div hidden={!["all","resize"].includes(imageToolId)}>
              <Toggle label="Resize image" bind:checked={resize} disabledReason={colourBlocked ? "This colour profile cannot be resized yet." : ""} />
              {#if resize}
                <div class="input-row resize-method"><span aria-hidden="true">Resize method</span><ChoiceSelect label="Resize method" bind:value={resizeMode} options={[{ value: "width", label: "Maximum width" }, { value: "fit", label: "Fit within bounds" }, { value: "exact", label: "Exact dimensions" }, { value: "percent", label: "Percentage" }]} /></div>
                {#if resizeMode !== "percent"}
                  <div class="size-presets" role="group" aria-label="Common sizes">
                    {#each commonSizes as size}
                      <button type="button" aria-pressed={width === size && (resizeMode === "width" || height === size)} onclick={() => { width = size; height = size; }}>{size} px</button>
                    {/each}
                  </div>
                {/if}
                {#if resizeMode === "percent"}
                  <Stepper label="Scale (%)" min={1} max={65535} defaultValue={50} bind:value={percent} />
                {:else}
                  <Stepper label="Width (px)" min={1} max={16384} defaultValue={1200} bind:value={width} />
                  {#if resizeMode !== "width"}
                    <Stepper label="Height (px)" min={1} max={16384} defaultValue={1200} bind:value={height} />
                  {/if}
                {/if}
                <p class="help">
                  {resizeMode === "exact"
                    ? "Exact dimensions can stretch the image."
                    : "Proportions stay the same."} Pictures are not enlarged
                  unless you allow it under Advanced.
                </p>
                <details class="edit-disclosure" bind:open={resizeAdvanced}>
                  <summary>Advanced</summary>
                  <Toggle label="Allow enlargement" bind:checked={allowUpscale} help="Enlargement interpolates pixels; it does not restore detail." />
                </details>
                {#if !allowUpscale && resizeMode === "percent" && percent > 100}<p
                    class="error"
                  >
                    Enable enlargement for a scale above 100%.
                  </p>{/if}
                {#if !allowUpscale && resizeMode === "exact"}<p class="help">
                    Both dimensions must fit every selected image, after
                    cropping.
                  </p>{/if}
              {/if}
              </div>
              <details class="edit-disclosure" class:primary-edits={imageToolId!=="all"} bind:open={moreEditsOpen} hidden={!["all","adjust","enhance","watermark","canvas"].includes(imageToolId)}>
                <summary>{imageToolId==="all"?"More image edits":selectedTool?.title??"Edit settings"}</summary>
              <div hidden={!["all","adjust","enhance"].includes(imageToolId)}>
              {#if imageToolId === "all" || colourBlocked}<Toggle label="Adjust colours" bind:checked={adjusting} disabledReason={colourBlocked ? "This colour profile cannot be adjusted yet." : ""} />{/if}
              {#if adjusting}
                {#snippet detail()}
                  <h3 class="set-title">Detail</h3>
                  <Toggle label="Auto levels" bind:checked={autoLevels} help="Stretches the tones to full black and white." />
                  <SliderField label="Sharpen" min={0} max={100} bind:value={sharpen} defaultValue={0} />
                  <SliderField label="Reduce noise" min={0} max={100} bind:value={denoise} defaultValue={0} />
                {/snippet}
                {#if imageToolId === "enhance"}{@render detail()}{/if}
                <h3 class="set-title">Looks</h3>
                <LookPicker {tone} onpick={setTone} />
                <h3 class="set-title">Light</h3>
                <SliderField label="Exposure" min={-5} max={5} step={0.1} bind:value={exposure} defaultValue={0} unit="EV" />
                <SliderField label="Contrast" min={-100} max={100} bind:value={contrast} defaultValue={0} />
                <SliderField label="Highlights" min={-100} max={100} bind:value={highlights} defaultValue={0} />
                <SliderField label="Shadows" min={-100} max={100} bind:value={shadows} defaultValue={0} />
                <h3 class="set-title">Colour</h3>
                <SliderField label="Temperature" min={-100} max={100} bind:value={temperature} defaultValue={0} valuetext={(v) => (v ? `${Math.abs(v)} ${v > 0 ? "warmer" : "cooler"}` : "unchanged")} />
                <SliderField label="Tint" min={-100} max={100} bind:value={tint} defaultValue={0} valuetext={(v) => (v ? `${Math.abs(v)} ${v > 0 ? "pinker" : "greener"}` : "unchanged")} />
                <SliderField label="Saturation" min={-100} max={100} bind:value={saturation} defaultValue={0} disabledReason={grayscale ? "Grayscale removes all colour." : ""} />
                <SliderField label="Vibrance" min={-100} max={100} bind:value={vibrance} defaultValue={0} disabledReason={grayscale ? "Grayscale removes all colour." : ""} />
                <SliderField label="Sepia" min={0} max={100} bind:value={sepia} defaultValue={0} />
                <Toggle label="Grayscale" bind:checked={grayscale} />
                {#if imageToolId !== "enhance"}{@render detail()}{/if}
                <button
                  class="crop-reset"
                  type="button"
                  onclick={resetAdjustments}
                >
                  Reset adjustments
                </button>
              {/if}
              </div>
              <div hidden={!["all","canvas"].includes(imageToolId)}>
              <hr />
              <Toggle label="Canvas size" bind:checked={canvasEnabled} disabledReason={colourBlocked ? "This colour profile cannot be resized yet." : ""} />
              {#if canvasEnabled}
                <div class="field-grid">
                  <Stepper compact label="Canvas width" min={1} max={16384} bind:value={canvasWidth} unit="px" />
                  <Stepper compact label="Canvas height" min={1} max={16384} bind:value={canvasHeight} unit="px" />
                </div>
                <AnchorPicker label="Image position" bind:value={canvasAnchor} />
                <Toggle label="Transparent canvas" bind:checked={canvasTransparent} />
                {#if !canvasTransparent}<ColorField label="Canvas colour" bind:value={canvasColour} defaultValue="#ffffff" />{/if}
                <p class="help">
                  A smaller canvas crops the edges. Applies after rotation and
                  colour adjustments.
                </p>
              {/if}
              <Toggle label="Add border" bind:checked={borderEnabled} disabledReason={colourBlocked ? "This colour profile cannot be edited yet." : ""} />
              {#if borderEnabled}
                <Stepper label="Border width" min={1} max={8192} defaultValue={16} bind:value={borderWidth} unit="px" />
                <ColorField label="Border colour" bind:value={borderColour} defaultValue="#ffffff" />
                <p class="help">Adds the same number of pixels around every edge.</p>
              {/if}
              </div>
              <div hidden={!["all","watermark"].includes(imageToolId)}>
              {#if imageToolId==='watermark'}<div class="watermark-modes" role="group" aria-label="Watermark content"><button aria-pressed={textWatermarkEnabled&&!imageWatermarkEnabled} onclick={()=>{textWatermarkEnabled=true;imageWatermarkEnabled=false;}}>Text</button><button aria-pressed={imageWatermarkEnabled&&!textWatermarkEnabled} onclick={()=>{textWatermarkEnabled=false;imageWatermarkEnabled=true;}}>Image</button><button aria-pressed={imageWatermarkEnabled&&textWatermarkEnabled} onclick={()=>{textWatermarkEnabled=true;imageWatermarkEnabled=true;}}>Both</button></div>{/if}
              <hr />
              <div hidden={imageToolId==='watermark'}><Toggle label="Text watermark" bind:checked={textWatermarkEnabled} disabledReason={colourBlocked ? "This colour profile cannot be edited yet." : ""} /></div>
              {#if textWatermarkEnabled}
                <label class="input-row">
                  Watermark text<textarea
                    rows="3"
                    maxlength="2048"
                    placeholder="For example © Your name"
                    bind:value={watermarkText}></textarea>
                </label>
                <Stepper label="Text size (px)" min={8} max={512} defaultValue={32} bind:value={watermarkSize} />
                <SliderField label="Text opacity" min={1} max={100} bind:value={watermarkOpacity} defaultValue={80} unit="%" />
                <SliderField label="Text angle" min={-180} max={180} bind:value={watermarkAngle} defaultValue={0} unit="°" />
                <Toggle label="Repeat text over the picture" bind:checked={watermarkRepeat} />
                {#if watermarkRepeat}
                  <SliderField label="Text spacing" min={10} max={1000} step={10} bind:value={watermarkGap} defaultValue={80} unit="px" />
                {:else}
                  <AnchorPicker label="Text position" bind:value={watermarkAnchor} />
                  <Stepper label="Text margin (px)" min={0} max={16384} defaultValue={24} bind:value={watermarkMargin} />
                {/if}
                <ColorField label="Text colour" bind:value={watermarkColour} defaultValue="#ffffff" />
                <p class="help">
                  Uses the included Filewirl Sans font. Up to eight lines. Text
                  must fit inside the finished canvas; unavailable characters
                  produce an error.
                </p>
              {/if}
              <div hidden={imageToolId==='watermark'}><Toggle label="Image watermark" bind:checked={imageWatermarkEnabled} disabledReason={colourBlocked ? "This colour profile cannot be edited yet." : ""} /></div>
              {#if imageWatermarkEnabled}
                <button
                  class="choose watermark-picker"
                  onclick={chooseWatermark}
                  disabled={busy || choosing}
                >
                  Choose watermark image
                </button>
                {#if watermarkImage}<p class="help">
                    {watermarkImage.name} · {watermarkImage.info.width} × {watermarkImage
                      .info.height}
                  </p>{:else}<p class="help">
                    Choose a local image to enable export.
                  </p>{/if}
                <SliderField label="Image width" min={1} max={100} bind:value={imageMarkWidth} defaultValue={20} unit="%" />
                <SliderField label="Image opacity" min={1} max={100} bind:value={imageMarkOpacity} defaultValue={80} unit="%" />
                <SliderField label="Image angle" min={-180} max={180} bind:value={imageMarkAngle} defaultValue={0} unit="°" />
                <Toggle label="Repeat image over the picture" bind:checked={imageMarkRepeat} />
                {#if imageMarkRepeat}
                  <SliderField label="Image spacing" min={10} max={1000} step={10} bind:value={imageMarkGap} defaultValue={80} unit="px" />
                {:else}
                  <AnchorPicker label="Watermark position" bind:value={imageMarkAnchor} />
                  <Stepper label="Image margin (px)" min={0} max={16384} defaultValue={24} bind:value={imageMarkMargin} />
                {/if}
                <Toggle label="Enlarge watermark if needed" bind:checked={imageMarkUpscale} />
                <p class="help">
                  Fits within the chosen percentage of the finished image width
                  and available height. Keeps proportions, transparency and the
                  selected original. Applies before the text watermark.
                </p>
              {/if}
              </div>
              </details>
              <hr />
              {#if imageToolId !== "metadata"}{@render metadataSection()}{/if}
              <div hidden={!["all","palette"].includes(imageToolId)}>
              <PalettePanel
                bind:open={paletteOpen}
                bind:source={paletteSource}
                bind:colours={paletteSize}
                showAction={imageToolId !== "palette"}
                result={paletteResult}
                disabled={busy || choosing}
                loading={paletteLoading}
                supported={!!selected?.info.editable}
                savedAvailable={!!output}
                onextract={extractPalette}
              />
              </div>
              <div hidden={!["all","rotate"].includes(imageToolId)}>
              <Segmented label="Rotation" bind:value={rotate} options={[{ value: 0, label: "None" }, { value: 90, label: "90° right" }, { value: 180, label: "180°" }, { value: 270, label: "90° left" }]} />
              <SliderField label="Straighten" min={-45} max={45} step={0.1} bind:value={straighten} defaultValue={0} unit="°" disabledReason={colourBlocked ? "This colour profile cannot be straightened yet." : ""} valuetext={(v) => (v ? `${Math.abs(v)} degrees ${v > 0 ? "right" : "left"}` : "level")} />
              {#if straighten}<p class="help">The picture keeps its shape; the corners are trimmed so none are empty.</p>{/if}
              <div class="flips">
                <Toggle label="Flip left to right" bind:checked={flipH} />
                <Toggle label="Flip top to bottom" bind:checked={flipV} />
              </div>
              </div>
              <details class="edit-disclosure" bind:open={exportOptionsOpen} hidden={imageToolId==="palette"}>
                <summary>Export options</summary>
              <Segmented label="Save new files" bind:value={outputMode} options={[{ value: "originals", label: "Beside originals" }, { value: "folder", label: "Selected folder" }]} />
              {#if outputMode === "folder"}
                <button
                  class="choose watermark-picker"
                  onclick={chooseOutputFolder}
                  disabled={busy || choosing}
                >
                  Choose output folder
                </button>
                <p class="help">
                  {outputFolder
                    ? outputFolder.name
                    : "Choose a folder to enable export."}
                </p>
              {/if}
              <Toggle label="Custom filenames" bind:checked={namingEnabled} />
              {#if namingEnabled}
                <TextField label="Filename template" bind:value={nameTemplate} maxlength={240} help={"Use {name}, {width}, {height}, {format} and {n}. The extension is added. Existing files receive a number and are never replaced."} />
                <Stepper label="Start number" min={1} max={1000000} defaultValue={1} bind:value={nameIndex} />
              {/if}
              </details>
              <div class="policy" hidden={imageToolId==="palette"}>
                <div class="policy-row"><span>Metadata</span><strong>{metadataKept ? `Kept: ${metadataLabels}` : "Removed for privacy"}</strong></div>
                <details class="policy-details"><summary>Details</summary>
                  <p>{metadataKept ? `Keeping ${metadataLabels}; other metadata is removed.` : "Camera, location and editing details are removed."} {colourOut === "srgb" ? "Colours are converted to sRGB." : "Supported colour profiles are kept."} {format === "jpeg" ? "JPEG saves a re-encoded copy." : "Rotation is applied to the pixels."}</p>
                </details>
              </div>
            </fieldset>
            </SettingsPanel>
          {/snippet}
          {#snippet wsFooter()}
            <ToolActionBar failure={error} partialNote={failures.length ? status : ""}
              count={files.length}
              outputSummary={imageToolId === "palette" ? "Colour palette · Preview only" : `${formatLabels[format]} · ${outputMode === 'folder' ? 'Chosen folder' : 'Original folder'}`}
              {status}
              problem={imageToolId === "palette" ? error : exportBlocked ? profileProblem : flattenBlocked ? "A see-through picture with this colour profile can’t be saved as JPEG. Choose PNG or WebP." : !optionsValid ? settingsHelp : ""}
              problemRole={imageToolId === "palette" ? "alert" : "status"}
              primaryLabel={imageToolId === 'palette' ? 'Extract colours' : imageToolId === 'all' ? `Create ${files.length === 1 ? 'new copy' : `${files.length} new copies`}` : imageToolId === 'compress' ? 'Compress images' : imageToolId === 'convert' ? 'Convert images' : `Export ${files.length === 1 ? 'image' : `${files.length} images`}`}
              primaryDisabled={imageToolId === "palette" ? choosing || !selected?.info.editable : choosing || flattenBlocked || exportBlocked || !optionsValid}
              secondaryLabel={imageToolId === "palette" || (previewsItself && !refreshProblem) ? "" : editStale ? "Update preview" : "Preview"}
              secondaryDisabled={choosing || flattenBlocked || exportBlocked || !settingsValid}
              secondaryAriaLabel={editStale ? "Update edit preview" : "Preview selected image"}
              onprimary={() => { if (imageToolId === "palette") void extractPalette(); else void run(); }}
              onsecondary={imageToolId === "palette" ? undefined : () => { void previewEdits(); }}
              oncancel={() => { void cancel(); }}
              cancelAriaLabel="Cancel operation"
              {busy}
            />
          {/snippet}
        </ToolWorkspace>
      {/if}
      {#if !imageWorkspace}
      <footer class="statusbar" class:status-hidden={activity}>
        <span role="status" aria-live="polite">{status}</span>
      </footer>
      {/if}
    {/if}
  </main>
  <Onboarding />
  <dialog
    bind:this={aboutDialog}
    onclose={() => { licenses = ""; aboutOpen = false; }}
    onkeydown={(event) => { if (event.key === "Escape") closeAbout(); }}
    aria-labelledby="about-title"
    class="about-sheet"
  >
    <header class="about-bar">
      <h2 id="about-title" tabindex="-1">About Filewirl</h2>
      <button class="about-close" onclick={closeAbout} aria-label="Close About">
        <svg width="16" height="16" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" aria-hidden="true"><path d="m5 5 10 10M15 5 5 15" /></svg>
        <span>Close</span>
      </button>
    </header>
    <div class="about-body">
      <section class="about-hero" aria-label="This version">
        <div class="about-aurora" aria-hidden="true"></div>
        <img src={logo} width="104" height="104" alt="Filewirl" />
        <p class="about-name">Filewirl <span>Studio</span></p>
        <p class="about-tagline">All your file tools. One app.</p>
        <p class="about-chips"><span class="about-chip">Version <span class="mono">{updates.version || appVersion}</span></span><span class="about-chip ok"><i aria-hidden="true"></i>Works offline</span><span class="about-chip">Apache-2.0</span></p>
        <div class="about-update-slot"><UpdatePanel variant="about" /></div>
        <dl class="about-numbers">
          {#each [[toolRegistry.length, "tools"], [homeFamilies.length, "kinds of file work"], [3, "systems: macOS, Windows, Linux"], [0, "files uploaded"]] as [number, what] (what)}
            <div><dt>{what}</dt><dd>{number}</dd></div>
          {/each}
        </dl>
      </section>
      <ul class="about-points" aria-label="How Filewirl treats your files">
        <li><svg viewBox="0 0 24 24" width="26" height="26" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M5 12.5a7 7 0 0 1 14 0M8 15.500a4 4 0 0 1 8 0M12 19h.01M3 3l18 18"/></svg><div><strong>Works offline</strong><span>Files never leave this computer. Nothing is uploaded.</span></div></li>
        <li><svg viewBox="0 0 24 24" width="26" height="26" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect x="8" y="3" width="11" height="14" rx="2"/><path d="M5 7v11a3 3 0 0 0 3 3h8"/></svg><div><strong>Originals stay untouched</strong><span>Results are saved as new copies, never over your files.</span></div></li>
        <li><svg viewBox="0 0 24 24" width="26" height="26" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M12 3 5 6v5c0 4.500 3 8 7 10 4-2 7-5.500 7-10V6zM9 12l2 2 4-4"/></svg><div><strong>No account, no tracking</strong><span>No sign-in, no daily limits, no analytics.</span></div></li>
      </ul>
      <section class="about-grid">
        <div class="about-card">
          <h3>Open source</h3>
          <p>Filewirl is free software under the Apache-2.0 license. The name and logo are covered by separate branding terms.</p>
          <div class="about-actions">
            <button class="secondary" aria-pressed={!!licenses && licenseTitle !== "Third-party notices"} onclick={() => showLicenses(false)}>Software license</button>
            <button class="secondary" aria-pressed={!!licenses && licenseTitle === "Third-party notices"} onclick={() => showLicenses(true)}>Third-party notices</button>
          </div>
          <div class="about-credit">
          <h4>Created by</h4>
          <p class="about-creator"><a
            href="https://filewirl.app/about#creator"
            onclick={async (event) => {
              event.preventDefault();
              try {
                await invoke("open_author_page");
              } catch (e) {
                error = message(e);
              }
            }}>Rohit Kumar Pulamarasetty</a></p>
        </div>
          <p class="legal">Copyright © 2026 Rohit Kumar Pulamarasetty.</p>
        </div>
        <div class="about-card">
          <h3>Links</h3>
          <nav class="about-linklist" aria-label="Filewirl links">
            {#each [["website","Website","Product pages and downloads"],["source","Source code","Read or build Filewirl yourself"],["issues","Report a problem","Open an issue with details"],["releases","Release notes","What changed in each version"]] as [page,label,hint] (page)}
              <button onclick={async()=>{try{await openPage(page as "website");}catch(e){error=message(e);}}}><span><strong>{label}</strong><small>{hint}</small></span><svg viewBox="0 0 16 16" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M6 3.5 10.5 8 6 12.5"/></svg></button>
            {/each}
          </nav>
        </div>
        <div class="about-card about-support">
          <svg viewBox="0 0 24 24" width="30" height="30" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M5 9h11v5.5A4.5 4.5 0 0 1 11.500 19h-2A4.500 4.500 0 0 1 5 14.500zM16 10.500h1.500a2.500 2.500 0 0 1 0 5H16M8 3.500c-.8 1 .8 1.800 0 2.800m4-2.800c-.8 1 .8 1.800 0 2.800"/></svg>
          <div><h3>Support Filewirl</h3><p>Filewirl is free. If it helps you, you can support its creator. Both links open in your browser.</p></div>
          <SupportButtons onsupport={openSupport} />
        </div>
      </section>
      {#if licenses}<section class="about-card about-licenses"><h3>{licenseTitle}</h3><textarea class="licenses" aria-label={licenseTitle} readonly value={licenses}></textarea></section>{/if}
    </div>
  </dialog>
    <ConfirmDialog />
    <Toaster />
</div>

{#if dropState !== "idle"}
  <section
    class="native-drop"
    class:loading={dropState === "loading"}
    aria-label="File drop"
  >
    <div class="drop-frame"></div>
    <div class="drop-message">
      <NavIcon kind="document" />
      <h2>
        {dropState === "loading"
          ? "Opening your files…"
          : `Drop ${dropCount === 1 ? "your file" : `${dropCount} files`}`}
      </h2>
      <p>
        {dropState === "loading"
          ? "Checking the files. Your previous selection stays safe."
          : "Images, PDFs and other files open in the tools that fit. Everything stays on your computer."}
      </p>
      {#if dropState === "loading"}<button onclick={cancelDrop}>
          Cancel selection
        </button>{/if}
    </div>
  </section>
{/if}
