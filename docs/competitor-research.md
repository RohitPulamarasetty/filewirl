# Source research

Research snapshot: 30 November 2026. This is evidence for the architecture decision, not a claim that Filewirl is implemented. The complete product specification will be established after the research gate closes.

## Scope and evidence

All 15 requested repositories were accessible through GitHub and shallow-cloned outside Filewirl. Two additional native macOS projects were discovered and pinned. The source review below is targeted: it covers selected manifests, entry points, gestures, routing, jobs, output handling, licensing, tests and release configuration. It is **not an exhaustive audit of every relevant subsystem**. Do not mark phase 2 complete from this document alone.

Local research material is outside the repository, in the adjacent `filewirl-research` directory: pinned checkouts, repository metadata, sampled issues, latest-release asset metadata, build logs and independent CLI results. No competitor code has been incorporated into Filewirl. No competitor installers, package install scripts, global hooks, or engine installers were run. One inspected Swift command-line product was built and exercised against generated fixtures.

Evidence levels:

- **Source:** observed implementation at a pinned revision; behavior still needs runtime validation.
- **Runtime:** executed locally; only the stated cases are verified.
- **Upstream:** documentation or release metadata; not independently measured.
- **Proposal:** a Filewirl design consequence awaiting architecture review.

## What the product must improve

Online utilities make individual tasks discoverable and reduce installation friction. Filewirl must retain that task clarity while eliminating upload/download steps. This is a product hypothesis, not a user-study finding. Validate it with students preparing size-limited uploads, developers preparing assets, and people assembling PDF reports.

Radial conversion, offline processing and optional engines already exist in competing products. They cannot alone establish differentiation. Stronger opportunities are verifiable byte limits, predictable outputs, a truthful capability registry, explicit partial-batch results, accessible alternatives to gestures, and optional engines with inspectable provenance. These are proposed product priorities, not unique inventions.

## Native interaction findings

### macOS

Dropwheel uses `NSPasteboard(name: .drag)`, its change counter, current mouse-button state and modifiers. A 30 Hz timer runs continuously, supplemented by a global mouse-drag monitor. MediaShift instead starts polling on mouse-down/drag and stops at release. This is a promising idle-work reduction; its energy benefit has not been measured here.

MediaShift uses a borderless nonactivating `NSPanel` and an `NSView` registered for file URLs. SwiftUI draws below the drag receiver. The panel is clamped to the current screen's visible frame. The source delays closing after mouse-up because drag destination callbacks can arrive later. Filewirl must model a real drag session and its termination explicitly rather than infer a successful drop from mouse-up alone.

Clamping a circular window at an edge moves its center away from the pointer. A claim that the pointer always begins inside its cancellation hub needs geometry tests at all four corners and on very small visible frames. Coordinate-space conversion, mixed display scaling, negative screen origins and Spaces remain untested locally.

Dropwheel's selected-Finder shortcut invokes AppleScript and reports Automation permission failures. This is distinct from receiving a file through a native drop or Service. Filewirl should offer an ordinary file picker and explicit Service/Quick Action before requiring access to Finder selection. Do not assume a hotkey grants access to selection in arbitrary applications.

Convrt observes mouse, modifier and keyboard events with `NSEvent` global monitors. Monitoring keys is a separate permission question from monitoring mouse movement. A source comment claiming permission-free interaction is not sufficient runtime evidence for every event type or OS version.

### Windows

Vertex has Windows-only low-level mouse and keyboard hooks, a separately modeled drag session and native Tauri drag events. Its non-Windows `start_drag_detector` is a no-op at the pinned revision. Cross-platform compilation therefore cannot establish equivalent gesture support.

OrbitConvert's shake detector explicitly documents that a mouse hook cannot distinguish a file drag from an arbitrary left-button drag; it is experimental and off by default. Filewirl must validate file payloads in `IDropTarget`, avoid acting on a gesture alone, and preserve unrelated dragging behavior.

FlowShift reads Explorer selection and uses native capture/cancel messages for particular gestures. The admknight Morph checkout includes a synthetic-copy selection fallback and clipboard snapshot/restore. Filewirl should not adopt clipboard mutation as a default shortcut mechanism. Shell-provided selections and explicit drop payloads are preferable; any fallback needs separate opt-in and interference testing.

### Linux

Filee's Wayland support explicitly distinguishes X11/XWayland from native Wayland and recognizes compositor-specific cursor-positioning support. Convertino's Linux adapter distinguishes Wayland and X11 clipboard tools. Neither is evidence that arbitrary global file dragging works uniformly across Linux desktops.

The baseline should be in-app drop and file picker; file-manager actions, registered shortcuts, tray behavior and cursor overlays need separate GNOME, KDE, X11 and Wayland validation. Portal support and compositor policy are runtime capabilities, not build-time platform booleans.

## Processing and safety findings

### Output transactions

Swivel separates advisory filename selection from final commitment: a private staging directory, cancellation checks, and `renamex_np(..., RENAME_EXCL)` prevent same-volume replacement at commit time. Its runner checks output existence, but independent content validation must still be a separate Filewirl requirement. Its cross-volume copy fallback also needs separate review before reuse.

Vertex stages a route in a private destination-volume directory, checks cancellation between steps, validates output type and uses `persist_noclobber` for keep-both semantics. Its validators distinguish legitimately empty text from invalid empty binary output. Output validation must be format-specific; merely checking nonzero size or magic bytes does not demonstrate complete document integrity.

Dropwheel's `Naming.unique` selects a name by checking existence. That alone does not reserve the name against another writer. Morph's inspected jobs use deterministic hidden temporary names and ordinary rename operations. These observations motivate explicit concurrent-writer and cancellation tests; they are not a completed vulnerability assessment of either application.

OrbitConvert separates output planning from committing, retries collisions, stages cross-volume copies and protects input paths. Its signature validator tolerates weak signatures and related container families. Filewirl should independently decode or parse outputs and check semantic properties such as image dimensions, PDF page counts and media streams before reporting completion.

**Proposed invariant:** read-only original → bounded worker → private staging beside destination → independent validation → exclusive final commit → completion notification. On failure/cancel, remove only the job's own staging files. Recheck identity for symlinks/hardlinks and destination changes. Multi-output operations need a documented transaction boundary; ordinary per-file renames do not make a set of outputs atomic.

### Target-size compression

MediaShift's `SizeSearch` tries a descending dimension ladder and bisects quality, checking actual encoded `Data.count`. It keeps the best successful encoding and checks cancellation between attempts. This is more meaningful than predicting output size from a quality slider.

Filewirl should define byte units explicitly, keep a known-under-limit candidate, cap work and remeasure the final file. Quality is not guaranteed to map monotonically to size for all encoders. If no acceptable candidate fits, report the limit rather than silently reducing dimensions without consent or reporting an estimate as a result. Required cases: already-small inputs, tiny impossible budgets, alpha flattening, orientation, colour profiles, non-monotonic encoder results and cancelled searches.

### Jobs, capabilities and routing

Filee separates a catalog, weighted route planner, queue, engine gates, platform services and output reservations. Its planner caps chains and excludes special transformations unless explicitly requested. ConvertX exposes converter input/output mappings but couples its registry to imports and a server/database model. Filewirl should adopt explicit capability metadata without inheriting server architecture or claiming every pair in a format list can convert.

A route should encode semantic loss, metadata behavior, animation/frame support, engine availability and required user decisions. Start with verified direct routes. A cheapest-path search is insufficient if it loses pages, animation, text shaping, colour information or transparency unexpectedly.

Morph limits concurrent work across jobs; Dropwheel uses a two-operation queue. Filewirl needs a memory budget as well as a CPU count limit. A small number of enormous decoded images can exhaust memory. Pending work should be bounded, cancellation should reach queued work, and subprocess cancellation must terminate and reap children. No inspected source establishes Filewirl's future cancellation guarantee.

Squoosh's worker bridge serializes work, kills a worker when aborted and unloads it after an idle timeout. Its comparison UI and per-codec licensing are useful references. Browser worker behavior does not establish native sandboxing or desktop memory targets.

VERT has browser/WASM engines and an explicit `vertd` upload API. A claim that all VERT paths are local would be incorrect. Filewirl's offline registry must never route a file to a remote service as an unnoticed fallback.

### Archives and engine packs

OrbitConvert's archive extractor checks entry names, Windows reserved names, link entries, CRCs, entry count, actual bytes and expansion ratios. Its default budget is not automatically appropriate for a lightweight utility. Filewirl must define smaller interactive defaults with an explicit way to raise them, and test path traversal, absolute paths, symlink pivots, alternate streams, nested archives, disk exhaustion and cancellation.

Filee represents optional packages by version, architecture, download size and SHA-256, and has an offline installation path. Platform engine availability differs; for example, some downloads require user-supplied system packages. The inspected source's installed sizes are estimates, not measured Filewirl sizes.

Clementine's inspected installer fetches latest/unpinned archives, extracts a named binary and removes its quarantine flag; no signature or expected-digest verification appears in that installer. This installer was not executed. Filewirl should require a trusted signed manifest plus per-artifact hashes, bounded safe extraction, platform/architecture verification, atomic versioned installation and rollback. Do not remove quarantine as an installation shortcut.

## Verified local experiment

Target: Swivel `acc93dd00932725c6f52e2af487a76c6db74e661`, native `ConverterCore` package with no external package dependencies or build plugins.

| Check | Actual result |
| --- | --- |
| `swift build --product swivel` | Passed, local Apple Silicon with Swift 6.3.3 |
| `swift test --filter JobRunnerTests` | Failed during compilation: `no such module 'XCTest'`; no tests executed |
| Unicode PNG → JPEG with a pre-existing same-name JPEG | Exit 0; distinct `फोटो sample 2.jpg` output |
| Repeat identical conversion | Exit 0; distinct `फोटो sample 3.jpg` output |
| Independent output decode | Pillow 12.3.0 loaded both JPEGs, each 96 × 64 |
| Original preservation | Original SHA-256 unchanged; existing output sentinel unchanged |
| Corrupt PNG | Exit 1; no JPEG output created |

Only command-line processing was exercised. No native wheel, Finder integration, accessibility, multi-monitor behavior, memory/latency target, large-file handling or offline-network isolation was verified. The source test suite failure is an environment/toolchain limitation, not evidence that those test cases fail at runtime. Command Line Tools are selected; full Xcode is not installed in `/Applications`.

## Footprint evidence

GitHub latest-release metadata was sampled during this research. These are **upstream compressed asset byte counts**, rounded to decimal MB, not installed sizes, independently inspected packages, core-only measurements or comparable benchmarks.

| Product | Sample upstream release asset | Size |
| --- | --- | ---: |
| Swivel v1.0.0 | `Swivel.dmg` | 3.1 MB |
| Vertex 1.2.2 | `Vertex_1.2.2_x64-setup.exe` | 12.5 MB |
| File Converter v2.2 | `FileConverter-2.2-x64-setup.msi` | 60.5 MB |
| Convertino v1.4.2 | `convertino-macos-arm64.zip` | 74.1 MB |
| OrbitConvert v0.3.7 | `OrbitConvert-0.3.7-win-x64.msi` | 96.6 MB |
| Filee v2.5.0 | `Filee-2.5.0-linux-arm64.tar.gz` | 141.7 MB |
| admknight Morph v0.14.0 | `Halodrop-0.14.0-win-Setup.exe` | 162.6 MB |
| Stirling-PDF v3.5.0 | `Stirling-PDF-macos-universal.dmg` | 292.7 MB |
| FlowShift v2.4.1 | `FlowShift241-Setup.exe` | 991.2 MB |

The range supports investigating optional engines and native system services, but does not prove a particular framework will meet Filewirl's 15–25 MB download, 50 MB installed, 30 MB background RAM, 1% idle CPU and 150 ms p95 warm-Wirl targets. All Filewirl metrics remain unmeasured.

## Licensing decision and candidate dependencies

Original Filewirl software uses the official Apache-2.0 text. This is an engineering licensing choice, not legal or trademark clearance.

| License considered | Relevant tradeoff | Decision |
| --- | --- | --- |
| MIT | Short, permissive, attribution; no equivalent explicit contributor patent clause | Valid alternative; Apache's express patent terms favored |
| Apache-2.0 | Permissive with express patent grant, change/notice obligations, no trademark grant | Selected for original software |
| MPL-2.0 | File-level source obligations and patent provisions | Useful for some dependencies; not selected for original code |
| GPL-3.0 | Strong copyleft when distributing combined covered works | Not selected; do not copy GPL code into Apache-only files |
| AGPL-3.0 | Strong copyleft plus network-use provisions | Not selected; research is not code reuse |

Compatibility is directional: Apache-2.0 code can be included in GPLv3 works, but that does not let Filewirl relicense GPL source as Apache-only. An optional executable is not an automatic exemption from its license. Audit exact versions, linkage, codec build flags, package contents and source/relinking obligations before distribution.

- **Rust `image`:** candidate shared raster primitives; enable only needed codecs. WebP encode quality, HEIC/AVIF, metadata, ICC profiles and animation need explicit investigation rather than assumed support.
- **libwebp:** candidate for lossy/lossless WebP, with its own license, patent and third-party notices audited at the chosen version.
- **qpdf:** candidate PDF structural operations and encryption; upstream documents Apache-2.0. Not a renderer, OCR engine or universal visual compressor.
- **PDFium / platform PDF services:** investigate rendering fidelity and platform availability separately from structural edits. Retain all component notices.
- **FFmpeg:** optional media pack candidate. Upstream documents LGPL/GPL configuration differences and redistribution requirements. No `--enable-nonfree` distribution; codec/patent review remains necessary.
- **LibreOffice:** optional Office-to-PDF candidate. Upstream documents MPL-2.0 with additional component licenses; inspect each shipped build. Rendering fidelity, macro/external-link handling, isolated user profiles and startup cost need testing.
- **OCR / background removal / transcription:** engine and model weights require separate license and provenance checks. No model selected or downloaded.
- **Stirling-PDF:** root license is MIT with explicit path exclusions. The inspected desktop editor license imposes separate restrictions. Do not treat the entire repository or desktop distribution as MIT.
- **Fonts and branding:** no external font adopted yet; supplied logo preserved. Keep brand terms separate.

Primary licensing references: [Apache-2.0](https://www.apache.org/licenses/LICENSE-2.0), [Apache/GPL compatibility](https://www.apache.org/licenses/GPL-compatibility.html), [MPL FAQ](https://www.mozilla.org/en-US/MPL/2.0/FAQ/), [FFmpeg legal](https://ffmpeg.org/legal.html), [qpdf license](https://qpdf.readthedocs.io/en/stable/license.html), [LibreOffice licenses](https://www.libreoffice.org/licenses/).

## Architecture shortlist — decision pending

| Approach | Why investigate | Main unresolved cost or risk |
| --- | --- | --- |
| Shared Rust core, native platform UIs | Shared registry/jobs/output safety with native lifecycle and drag destinations; no bundled browser required | Three UI adapters, FFI lifecycle, accessibility work, release-toolchain complexity |
| Rust + Tauri, native Wirl host where needed | Shared Studio UI; system webviews; demonstrated small upstream Windows installer | Webview process memory, cross-OS rendering, GTK/WebKit system dependencies, native focus/drop bridge |
| Swift/AppKit macOS first with portable worker protocol | Strongest directly inspected macOS interaction references; system codecs and PDF APIs | Risk of duplicating processing logic later; cross-platform core must be designed before production |
| Rust + lightweight toolkit (egui/Slint or justified alternative) | Shared compiled UI without a webview | Native drag integration, screen-reader behavior, text/input quality, rendering footprint; exact toolkit license |
| .NET/Avalonia with native adapters | Several broad competitors demonstrate modular engines and platform services | Self-contained runtime and codec footprint; targets require measurement |
| Electron | Broad ecosystem and shared UI | Bundled Chromium conflicts with lightweight intent; no extraordinary justification found |
| Python/Tkinter | Fast experiments | Does not satisfy the intended product experience or deployment strategy |

No desktop framework has been selected. Missing local Cargo is setup work, not a reason to reject Rust. No runtime has been installed solely to make a preferred option appear available. Compare both background-only and Studio-open footprints, including child processes and system-runtime prerequisites.

Primary platform references: [Apple drag destination](https://developer.apple.com/documentation/appkit/nsdraggingdestination), [Windows IDropTarget](https://learn.microsoft.com/en-us/windows/win32/api/oleidl/nn-oleidl-idroptarget), [desktop portals](https://flatpak.github.io/xdg-desktop-portal/docs/), [Tauri process model](https://tauri.app/concept/process-model/), [Tauri size guidance](https://tauri.app/concept/size/), [Rust image API](https://docs.rs/image/latest/image/).

## Open evidence required before phase 3 closes

1. Finish tracing the important code paths beyond this targeted pass: subprocess lifetime/resource limits, engine installation authenticity, file detection, image/colour/animation semantics, PDF preservation, worker isolation, archive security, update rollback and platform packaging.
2. Evaluate the native competitor experience where feasible, without installing unreviewed binaries or granting broad permissions silently. Record any unavailable environment. Inspect issues by subsystem; the current five-item-per-repository sample is not a complete bug survey.
3. Define the full feature matrix from the supplied requirements: exact input/output edges, engine, platform, options, errors, security, licensing and validation per operation. Preserve long-term scope while separating release milestones.
4. Compare realistic architecture options with an explicit measurement plan. Select processing engines and UI adapters on evidence; reserve native gesture spikes for phase 5 after website/design planning as requested.
5. Resolve PDF structural editing versus rendering/OCR/compression engines; HEIC/AVIF availability; animated formats; Office fidelity; archive formats; model licensing. Do not create a universal format-to-format promise.
6. Establish one authoritative product/architecture specification, including accessibility, UI flows, platform fallbacks, resource budgets, test corpus, output transactions, packaging, signing, updates and release gates.
7. Only after these gates: website research, composition exploration, licensed typography specimens, faithful logo derivatives, browser review and GitHub presentation. Do not manufacture downloads, screenshots, benchmarks or demonstrations to fill unfinished sections.

## Pinned source index

The following index identifies actual inspected source files; it does not assert that every line or repository subsystem was audited. Follow commit-pinned links rather than moving default branches.

### [KnifeLemon/Filee](https://github.com/KnifeLemon/Filee/tree/9e0888fe45d4a2d2aa39598e3be146b823fbb020)

`9e0888fe45d4a2d2aa39598e3be146b823fbb020` · MIT; .NET/Avalonia.

- [src/Filee.App/Services/Triggers/GestureDetector.cs](https://github.com/KnifeLemon/Filee/blob/9e0888fe45d4a2d2aa39598e3be146b823fbb020/src/Filee.App/Services/Triggers/GestureDetector.cs)
- [src/Filee.Core/Conversion/RoutePlanner.cs](https://github.com/KnifeLemon/Filee/blob/9e0888fe45d4a2d2aa39598e3be146b823fbb020/src/Filee.Core/Conversion/RoutePlanner.cs)
- [src/Filee.Core/Conversion/JobQueue.cs](https://github.com/KnifeLemon/Filee/blob/9e0888fe45d4a2d2aa39598e3be146b823fbb020/src/Filee.Core/Conversion/JobQueue.cs)
- [src/Filee.Engines/Infrastructure/EngineDownloads.cs](https://github.com/KnifeLemon/Filee/blob/9e0888fe45d4a2d2aa39598e3be146b823fbb020/src/Filee.Engines/Infrastructure/EngineDownloads.cs)
- [src/Filee.Platform.Linux/WaylandSupport.cs](https://github.com/KnifeLemon/Filee/blob/9e0888fe45d4a2d2aa39598e3be146b823fbb020/src/Filee.Platform.Linux/WaylandSupport.cs)

### [hasanzadee/convertino](https://github.com/hasanzadee/convertino/tree/6dba19002169cf50364524a51a2b6090c6172dd9)

`6dba19002169cf50364524a51a2b6090c6172dd9` · MIT; shared .NET core and platform adapters.

- [src/Convertino.Core/Output.cs](https://github.com/hasanzadee/convertino/blob/6dba19002169cf50364524a51a2b6090c6172dd9/src/Convertino.Core/Output.cs)
- [src/Convertino.Core/Jobs.cs](https://github.com/hasanzadee/convertino/blob/6dba19002169cf50364524a51a2b6090c6172dd9/src/Convertino.Core/Jobs.cs)
- [src/Convertino.Mac/Native/DragPasteboard.cs](https://github.com/hasanzadee/convertino/blob/6dba19002169cf50364524a51a2b6090c6172dd9/src/Convertino.Mac/Native/DragPasteboard.cs)
- [src/Convertino.Linux/LinuxPlatform.cs](https://github.com/hasanzadee/convertino/blob/6dba19002169cf50364524a51a2b6090c6172dd9/src/Convertino.Linux/LinuxPlatform.cs)
- [.github/workflows/release.yml](https://github.com/hasanzadee/convertino/blob/6dba19002169cf50364524a51a2b6090c6172dd9/.github/workflows/release.yml)

### [kanishka-sahoo/dropwheel](https://github.com/kanishka-sahoo/dropwheel/tree/eb62bb81fec4967093225e7b09438bccd5a08bc8)

`eb62bb81fec4967093225e7b09438bccd5a08bc8` · MIT; native Swift/AppKit.

- [Package.swift](https://github.com/kanishka-sahoo/dropwheel/blob/eb62bb81fec4967093225e7b09438bccd5a08bc8/Package.swift)
- [Sources/Dropwheel/main.swift](https://github.com/kanishka-sahoo/dropwheel/blob/eb62bb81fec4967093225e7b09438bccd5a08bc8/Sources/Dropwheel/main.swift)
- [Sources/Dropwheel/DragMonitor.swift](https://github.com/kanishka-sahoo/dropwheel/blob/eb62bb81fec4967093225e7b09438bccd5a08bc8/Sources/Dropwheel/DragMonitor.swift)
- [Sources/Dropwheel/Wheel.swift](https://github.com/kanishka-sahoo/dropwheel/blob/eb62bb81fec4967093225e7b09438bccd5a08bc8/Sources/Dropwheel/Wheel.swift)
- [Sources/Dropwheel/Naming.swift](https://github.com/kanishka-sahoo/dropwheel/blob/eb62bb81fec4967093225e7b09438bccd5a08bc8/Sources/Dropwheel/Naming.swift)
- [Sources/Dropwheel/Jobs.swift](https://github.com/kanishka-sahoo/dropwheel/blob/eb62bb81fec4967093225e7b09438bccd5a08bc8/Sources/Dropwheel/Jobs.swift)

### [jonathanlotan/Swivel](https://github.com/jonathanlotan/Swivel/tree/acc93dd00932725c6f52e2af487a76c6db74e661)

`acc93dd00932725c6f52e2af487a76c6db74e661` · MIT; native Swift/AppKit and shared Swift core.

- [Converter/App/main.swift](https://github.com/jonathanlotan/Swivel/blob/acc93dd00932725c6f52e2af487a76c6db74e661/Converter/App/main.swift)
- [Packages/ConverterCore/Package.swift](https://github.com/jonathanlotan/Swivel/blob/acc93dd00932725c6f52e2af487a76c6db74e661/Packages/ConverterCore/Package.swift)
- [Packages/ConverterCore/Sources/ConverterCore/JobRunner.swift](https://github.com/jonathanlotan/Swivel/blob/acc93dd00932725c6f52e2af487a76c6db74e661/Packages/ConverterCore/Sources/ConverterCore/JobRunner.swift)
- [Packages/ConverterCore/Sources/ConverterCore/OutputNamer.swift](https://github.com/jonathanlotan/Swivel/blob/acc93dd00932725c6f52e2af487a76c6db74e661/Packages/ConverterCore/Sources/ConverterCore/OutputNamer.swift)
- [Packages/ConverterCore/Sources/swivel/CLI.swift](https://github.com/jonathanlotan/Swivel/blob/acc93dd00932725c6f52e2af487a76c6db74e661/Packages/ConverterCore/Sources/swivel/CLI.swift)
- [Packages/ConverterCore/Tests/ConverterCoreTests/JobRunnerTests.swift](https://github.com/jonathanlotan/Swivel/blob/acc93dd00932725c6f52e2af487a76c6db74e661/Packages/ConverterCore/Tests/ConverterCoreTests/JobRunnerTests.swift)
- [.github/workflows/ci.yml](https://github.com/jonathanlotan/Swivel/blob/acc93dd00932725c6f52e2af487a76c6db74e661/.github/workflows/ci.yml)

### [rightform/mediashift](https://github.com/rightform/mediashift/tree/60434a793f9a7ba61fd5fd1dc9e4fd19251eee93)

`60434a793f9a7ba61fd5fd1dc9e4fd19251eee93` · MIT; native Swift/SwiftUI and modular engines.

- [Package.swift](https://github.com/rightform/mediashift/blob/60434a793f9a7ba61fd5fd1dc9e4fd19251eee93/Package.swift)
- [Sources/MediaShiftApp/DragMonitor.swift](https://github.com/rightform/mediashift/blob/60434a793f9a7ba61fd5fd1dc9e4fd19251eee93/Sources/MediaShiftApp/DragMonitor.swift)
- [Sources/MediaShiftApp/WheelController.swift](https://github.com/rightform/mediashift/blob/60434a793f9a7ba61fd5fd1dc9e4fd19251eee93/Sources/MediaShiftApp/WheelController.swift)
- [Sources/MediaShiftApp/WheelView.swift](https://github.com/rightform/mediashift/blob/60434a793f9a7ba61fd5fd1dc9e4fd19251eee93/Sources/MediaShiftApp/WheelView.swift)
- [Sources/MediaEngine/Image/SizeSearch.swift](https://github.com/rightform/mediashift/blob/60434a793f9a7ba61fd5fd1dc9e4fd19251eee93/Sources/MediaEngine/Image/SizeSearch.swift)

### [itsofficially-sreyash/Morph](https://github.com/itsofficially-sreyash/Morph/tree/11eb056e250a033ef04e391e5b4ce96f10016a5b)

`11eb056e250a033ef04e391e5b4ce96f10016a5b` · GPL-3.0-or-later; Rust/Tauri with native orb.

- [src-tauri/Cargo.toml](https://github.com/itsofficially-sreyash/Morph/blob/11eb056e250a033ef04e391e5b4ce96f10016a5b/src-tauri/Cargo.toml)
- [src-tauri/src/jobs.rs](https://github.com/itsofficially-sreyash/Morph/blob/11eb056e250a033ef04e391e5b4ce96f10016a5b/src-tauri/src/jobs.rs)
- [LICENSE](https://github.com/itsofficially-sreyash/Morph/blob/11eb056e250a033ef04e391e5b4ce96f10016a5b/LICENSE)

### [admknight/Morph](https://github.com/admknight/Morph/tree/c78ee04a3944d7034fb6e560eda48e7b2abf5cd3)

`c78ee04a3944d7034fb6e560eda48e7b2abf5cd3` · MIT; inspected checkout retains Filee module organization.

- [src/Filee.Platform.Windows/CopySelection.cs](https://github.com/admknight/Morph/blob/c78ee04a3944d7034fb6e560eda48e7b2abf5cd3/src/Filee.Platform.Windows/CopySelection.cs)
- [LICENSE](https://github.com/admknight/Morph/blob/c78ee04a3944d7034fb6e560eda48e7b2abf5cd3/LICENSE)

### [w0otdev/Vertex](https://github.com/w0otdev/Vertex/tree/da78d7ff0bea50f1fc19d027a4bc4e3580a6bf69)

`da78d7ff0bea50f1fc19d027a4bc4e3580a6bf69` · Apache-2.0; Rust/Tauri.

- [crates/app/Cargo.toml](https://github.com/w0otdev/Vertex/blob/da78d7ff0bea50f1fc19d027a4bc4e3580a6bf69/crates/app/Cargo.toml)
- [crates/app/src/drag_detector.rs](https://github.com/w0otdev/Vertex/blob/da78d7ff0bea50f1fc19d027a4bc4e3580a6bf69/crates/app/src/drag_detector.rs)
- [crates/core/src/converter.rs](https://github.com/w0otdev/Vertex/blob/da78d7ff0bea50f1fc19d027a4bc4e3580a6bf69/crates/core/src/converter.rs)
- [crates/core/src/pipeline.rs](https://github.com/w0otdev/Vertex/blob/da78d7ff0bea50f1fc19d027a4bc4e3580a6bf69/crates/core/src/pipeline.rs)
- [.github/workflows/release.yml](https://github.com/w0otdev/Vertex/blob/da78d7ff0bea50f1fc19d027a4bc4e3580a6bf69/.github/workflows/release.yml)

### [AbdlrhmanDev/OrbitConvert](https://github.com/AbdlrhmanDev/OrbitConvert/tree/00cb3273224c3299d11350f601b7c635ba6c5bdf)

`00cb3273224c3299d11350f601b7c635ba6c5bdf` · MIT; Windows .NET.

- [src/OrbitConvert.Shell/DragShakeDetector.cs](https://github.com/AbdlrhmanDev/OrbitConvert/blob/00cb3273224c3299d11350f601b7c635ba6c5bdf/src/OrbitConvert.Shell/DragShakeDetector.cs)
- [src/OrbitConvert.Core/Conversion/OutputPlanner.cs](https://github.com/AbdlrhmanDev/OrbitConvert/blob/00cb3273224c3299d11350f601b7c635ba6c5bdf/src/OrbitConvert.Core/Conversion/OutputPlanner.cs)
- [src/OrbitConvert.Core/Conversion/OutputValidator.cs](https://github.com/AbdlrhmanDev/OrbitConvert/blob/00cb3273224c3299d11350f601b7c635ba6c5bdf/src/OrbitConvert.Core/Conversion/OutputValidator.cs)
- [src/OrbitConvert.Infrastructure/Archives/SafeArchiveExtractor.cs](https://github.com/AbdlrhmanDev/OrbitConvert/blob/00cb3273224c3299d11350f601b7c635ba6c5bdf/src/OrbitConvert.Infrastructure/Archives/SafeArchiveExtractor.cs)

### [jingpanlong/FlowShift](https://github.com/jingpanlong/FlowShift/tree/039105034b63f5f387fd0594ab40dcb543cb51d9)

`039105034b63f5f387fd0594ab40dcb543cb51d9` · MIT; Windows native gesture and workspace code.

- [NativeGesture.cs](https://github.com/jingpanlong/FlowShift/blob/039105034b63f5f387fd0594ab40dcb543cb51d9/NativeGesture.cs)
- [GestureHook.cs](https://github.com/jingpanlong/FlowShift/blob/039105034b63f5f387fd0594ab40dcb543cb51d9/GestureHook.cs)
- [LICENSE.txt](https://github.com/jingpanlong/FlowShift/blob/039105034b63f5f387fd0594ab40dcb543cb51d9/LICENSE.txt)

### [Tichau/FileConverter](https://github.com/Tichau/FileConverter/tree/5dce6c0980635e3a6ae8d8acff235bcc9b1441a4)

`5dce6c0980635e3a6ae8d8acff235bcc9b1441a4` · GPL-3.0 source headers; Windows shell-oriented converter.

- [Application/FileConverter/Services/ConversionService.cs](https://github.com/Tichau/FileConverter/blob/5dce6c0980635e3a6ae8d8acff235bcc9b1441a4/Application/FileConverter/Services/ConversionService.cs)
- [Application/FileConverter/ConversionJobs/ConversionJob.cs](https://github.com/Tichau/FileConverter/blob/5dce6c0980635e3a6ae8d8acff235bcc9b1441a4/Application/FileConverter/ConversionJobs/ConversionJob.cs)

### [Stirling-Tools/Stirling-PDF](https://github.com/Stirling-Tools/Stirling-PDF/tree/86368808d3099937dc29aa79b48fa5ed4b79cd04)

`86368808d3099937dc29aa79b48fa5ed4b79cd04` · MIT root with explicit separately licensed paths; Java/PDFBox/PDFium plus frontend/engine components.

- [LICENSE](https://github.com/Stirling-Tools/Stirling-PDF/blob/86368808d3099937dc29aa79b48fa5ed4b79cd04/LICENSE)
- [app/core/src/main/java/stirling/software/SPDF/controller/api/SplitPDFController.java](https://github.com/Stirling-Tools/Stirling-PDF/blob/86368808d3099937dc29aa79b48fa5ed4b79cd04/app/core/src/main/java/stirling/software/SPDF/controller/api/SplitPDFController.java)
- [frontend/src/editor/desktop/LICENSE](https://github.com/Stirling-Tools/Stirling-PDF/blob/86368808d3099937dc29aa79b48fa5ed4b79cd04/frontend/src/editor/desktop/LICENSE)

### [GoogleChromeLabs/squoosh](https://github.com/GoogleChromeLabs/squoosh/tree/e8d35e0fb66eb16eff6fe8fc773eabcbb7128de3)

`e8d35e0fb66eb16eff6fe8fc773eabcbb7128de3` · Apache-2.0 application; individual codec licenses.

- [package.json](https://github.com/GoogleChromeLabs/squoosh/blob/e8d35e0fb66eb16eff6fe8fc773eabcbb7128de3/package.json)
- [src/client/lazy-app/worker-bridge/index.ts](https://github.com/GoogleChromeLabs/squoosh/blob/e8d35e0fb66eb16eff6fe8fc773eabcbb7128de3/src/client/lazy-app/worker-bridge/index.ts)
- [codecs/webp/LICENSE.codec.md](https://github.com/GoogleChromeLabs/squoosh/blob/e8d35e0fb66eb16eff6fe8fc773eabcbb7128de3/codecs/webp/LICENSE.codec.md)

### [C4illin/ConvertX](https://github.com/C4illin/ConvertX/tree/6c4e3eca96b831efae1932bcd77bc9914e514bd4)

`6c4e3eca96b831efae1932bcd77bc9914e514bd4` · AGPL-3.0; Bun/server and external engines.

- [src/converters/main.ts](https://github.com/C4illin/ConvertX/blob/6c4e3eca96b831efae1932bcd77bc9914e514bd4/src/converters/main.ts)
- [src/converters/ffmpeg.ts](https://github.com/C4illin/ConvertX/blob/6c4e3eca96b831efae1932bcd77bc9914e514bd4/src/converters/ffmpeg.ts)
- [Dockerfile](https://github.com/C4illin/ConvertX/blob/6c4e3eca96b831efae1932bcd77bc9914e514bd4/Dockerfile)
- [LICENSE](https://github.com/C4illin/ConvertX/blob/6c4e3eca96b831efae1932bcd77bc9914e514bd4/LICENSE)

### [VERT-sh/VERT](https://github.com/VERT-sh/VERT/tree/5f014fb6fc9fadf17ac226741dd25058a6092c96)

`5f014fb6fc9fadf17ac226741dd25058a6092c96` · AGPL-3.0; Svelte/WASM and optional server conversion.

- [package.json](https://github.com/VERT-sh/VERT/blob/5f014fb6fc9fadf17ac226741dd25058a6092c96/package.json)
- [src/lib/converters/vertd/vertd.svelte.ts](https://github.com/VERT-sh/VERT/blob/5f014fb6fc9fadf17ac226741dd25058a6092c96/src/lib/converters/vertd/vertd.svelte.ts)
- [LICENSE](https://github.com/VERT-sh/VERT/blob/5f014fb6fc9fadf17ac226741dd25058a6092c96/LICENSE)

### [Saadanjum0/clementine](https://github.com/Saadanjum0/clementine/tree/3a4b4816bcb69b5365588d18e385cb29bdfabf12)

`3a4b4816bcb69b5365588d18e385cb29bdfabf12` · MIT; additional native macOS reference.

- [Sources/Clementine/EngineInstaller.swift](https://github.com/Saadanjum0/clementine/blob/3a4b4816bcb69b5365588d18e385cb29bdfabf12/Sources/Clementine/EngineInstaller.swift)

### [atuuuuuuu/convrt](https://github.com/atuuuuuuu/convrt/tree/4017e9476bd76a5663d6918b1bf34153d500df54)

`4017e9476bd76a5663d6918b1bf34153d500df54` · MIT; canonical GitHub repository name Convrt.

- [Convrt/Wheel/DragMonitor.swift](https://github.com/atuuuuuuu/convrt/blob/4017e9476bd76a5663d6918b1bf34153d500df54/Convrt/Wheel/DragMonitor.swift)

### Commercial reference

[Tangerine’s linked App Store listing](https://apps.apple.com/us/app/tangerine-file-converter/id6813034065?mt=12) describes a local drag-and-Shift workflow and broad tools. The [product website](https://www.tangerineformac.com/) is a reference for discovery and interaction claims only. No commercial source, installer, runtime behavior or performance was audited. A similarly named [site](https://tangerineformac.app/) advertises a different modifier; do not conflate the two sites without establishing publisher identity.
