# Security and privacy audit (upgrade pass, 16 December 2026)

A follow-up to [../security-audit.md](../security-audit.md), starting from
`main` at `8afaca7` (1.0.0). Findings already recorded there are not repeated.
It is a code read plus targeted tests by the project's own tooling, not a
penetration test.

Severity follows the earlier audit: High (code execution or data loss by a
hostile file or server), Medium, Low, Info.

## Findings

| ID | Severity | Finding | Status |
| --- | --- | --- | --- |
| U-S1 | Medium | A few hundred kilobytes of nested JSON made "indent" allocate without bound | fixed |
| U-S2 | Medium | Repacking an archive had no total size, entry count or free-space limit | fixed |
| U-S3 | Medium | The media engine or Apple converter could hang forever on a file with many errors | fixed |
| U-S4 | Low | An EPUB image path with `%` before a multi-byte letter crashed the worker | fixed |
| U-S5 | Low | Cancel was not seen while passing over a large TAR entry | fixed |
| U-S6 | High | A spreadsheet of a few hundred bytes made the reader allocate up to 79 GB or write a 4 GB file | fixed |
| U-S7 | Medium | Redaction kept files carried by drawings on unmarked pages | fixed |
| U-S8 | Low | Nothing bounded the worker's memory for other parsers | fixed |

### U-S1 Indented JSON grows with the square of the depth

`crates/core/src/files/reformat.rs` checks syntax with `IgnoredAny`, which has
no recursion limit, then indents each line by its depth. A 400 KB file of
200,000 nested brackets asks for about 40 GB. Observed: `filewirl tool
data-format` on that file was still running after six minutes and ignored
SIGTERM, since this loop has no cancel check. Fixed: indenting is refused past
1,000 levels or 512 MiB of output; minifying is unchanged. Test:
`deeply_nested_json_is_not_indented_into_gigabytes`.

### U-S2 `archive-convert` had no expansion limit

S-13 bounded extraction. Repacking used a fresh budget for every entry and no
free-space check, so a ZIP or 7Z bomb converted to TAR wrote until the disk was
full. Fixed: one budget per source archive (1,000,000 entries, 64 GiB, 512 MiB
kept free). Test: `repacking_stops_at_the_expansion_limit`. The disk-space part
shares `Budget::room` with extraction and was not re-run on a full volume.

### U-S3 Undrained error pipe

`run_tool` in `crates/core/src/files/media.rs` piped standard error and read it
only after the program exited. More than one pipe buffer (64 KiB) of messages
blocks the program, and Filewirl polls it until the person cancels. Fixed by
draining on a thread. The Media Foundation bridge and the video encoder stopped
reading early (after 8,000 bytes and after the first line); they now read to the
end too. Test: `a_tool_that_reports_a_lot_of_errors_still_finishes` (a shell
stand-in; no damaged media sample that triggers it was made).

### U-S4 Slicing text at a byte offset

`percent_decode` in `office.rs` took `&text[i + 1..i + 3]`, which panics inside
a multi-byte character. Test: `a_percent_before_a_multibyte_letter_is_kept`.

### U-S5 Cancel while skipping

Extracting chosen entries, browsing and repacking a TAR read past large entries
without looking at the cancel flag. The reader now checks it. Test:
`cancelling_stops_while_a_tar_entry_is_being_passed_over`. 7z skips are still
drained by `sevenz-rust2` without a check (between entries only).

### U-S6 Spreadsheet expansion

Reproduced on macOS arm64 with the release build of 15 December, `sheet-convert
--to csv`, each run stopped after 120 s. Peak memory footprint
(`/usr/bin/time -l`):

| Input | Size | Before | After |
| --- | --- | --- | --- |
| XLSX, cells A1 and CV1000000 | 1,382 B | 6.0 GB, unfinished | refused, 7 MB |
| XLSX, one 1 MB shared string shown 4,000 times | 2,779 B | 9.8 GB, 4.0 GB CSV written | refused, 10 MB |
| ODS, two far-apart cells | 652 B | 9.2 GB, unfinished | refused, 7 MB |
| ODS, repeated row of a repeated 2 KB cell | 663 B | 79 GB, unfinished | refused, 7 MB |
| XLS, two far-apart cells | 5,632 B | not run | refused, 7 MB |
| XLS, 200 sheets on one substream | 5,632 B | not run | refused, 1.1 GB |

`crates/core/src/files/workbook.rs` measures a workbook before calamine builds
it: 20 million cells across all used rectangles, 256 MB of cell text counting
repeats, 1 GB once unpacked, 4,096 sheets. XLSX and XLSB cells are streamed
through calamine's own cell readers, ODS is scanned with the same XML library
and rules, and XLS (parsed whole on open) is opened under a 1.5 GB memory
allowance. Formula counting no longer builds calamine's formula grid. An ODS
ending in a repeat to row 1,048,576, as office programs write, still opens.
Tests are in that module. XLSB shares the XLSX path but no crafted XLSB was
run. Real workbooks past these limits are now refused.

### U-S7 Redaction and carried files

An unmarked page's form XObject kept its `/Ref` entry, and with it the embedded
file it named, so an attachment (possibly the unredacted original) survived in
the output. `/OPI` and `/PtData` survived too. These, `/EF`, and file
specification objects are now dropped. Test:
`redaction_drops_files_and_data_carried_by_kept_drawings`.

A second, independent check used pypdf 7.4.0 and pdftoppm on a hand-built file
with an incremental update, an object stream, attachments, annotations and
pop-ups, a hidden annotation, XMP, Info, outlines, names, structure text, page
labels, script, thumbnail, piece info, a shared image and a hidden layer: after
the fix every stream of the output was decompressed and none of the planted
strings was found. Not removed, by design: whatever an unmarked page draws.
Fonts kept for unmarked pages may still list characters also used on marked
ones.

### U-S8 Worker memory ceiling

The `filewirl` program now counts its allocations and stops with a
`resource_limit` error past 8 GB (`crates/core/src/memory.rs`). Measured other
cases: a PDF whose content stream inflates to 3 GB renders at a 3.3 GB peak in
39 s; oversized PNG, SVG `use` expansion, huge PDF page sizes and a 1 GB DOCX
part were already refused. When the ceiling is hit the process exits at once,
so a `.filewirl-*` staging file or folder can be left in the destination, as
after a crash. Studio's own process has no ceiling; it does its parsing in the
worker.

## Checked and held

* `cargo audit --deny warnings` and `cargo deny check` for Studio, `cargo
  audit --deny warnings` for the engine and CLI, `npm audit
  --package-lock-only` for Studio and the website: no findings.
* `scripts/check-security-config.py` and `scripts/make-sbom.py --check` pass.
* Archive entry paths, links and no-clobber publishing: unchanged and sound.
* The libheif loader (added after the earlier audit) searches only the system
  loader path on Unix and the program folder and System32 on Windows.
* FFmpeg discovery ignores relative `PATH` entries.
* Every Studio `invoke` call matches its Rust command name and argument names
  (checked by script, 96 commands).

## Privacy

No new network code, telemetry or logging was found in the engine, CLI or
Studio. The offline claim in S-17 still rests on the `cargo deny` bans.

## Follow-up (17 December 2026)

* Added dependencies `ebur128` 0.1.11 (MIT), `dasp_frame` and `dasp_sample`
  0.11.0, `bitflags` 1.3.2 and `quick-xml` 0.42.0 (already used by calamine;
  MIT or MIT/Apache-2.0). Notices list them. `cargo audit --deny warnings` and
  `cargo deny check` pass for the engine and Studio locks. Studio's new dev
  dependencies (`tauri` test feature, `lopdf`) add no new licence.
* Cancelling `pdf images` midway removed its staging folder. Outputs are
  committed exclusively; no replacing path was found.
* Visual signature placement, checked with pdftoppm on cropped pages turned 0,
  90, 180 and 270 degrees: within one pixel. Merge and split kept all form
  fields and values, read with pypdf. qpdf was not available.
