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
| U-S6 | Low | A small crafted spreadsheet can make the reader allocate gigabytes | open |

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

### U-S6 Spreadsheet cell ranges (open)

`calamine` builds a dense grid for the used range, capped at 100,000,000 cells.
Two cells placed far apart in a tiny XLSX or ODS file therefore cost several
gigabytes, and `read_table` then copies each full row. The work is in the worker
process. A real fix reads cells sparsely with a lower limit; that changes the
reader and was not done here. Found by reading `calamine` 0.39.0
(`Range::from_sparse`); memory use was not measured.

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
