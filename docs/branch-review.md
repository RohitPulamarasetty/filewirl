# Branch review

Reviewed 2026-12-06 against `main` at `e58b166`. Each remote branch was compared with `git log`, `git cherry` and `git diff main...branch`, and its features were looked for in `main`. Every tip is kept as an annotated tag `archive/<name>` before the branch is deleted.

## Remote branches

| Branch (tip) | Archive tag | Summary | Decision |
| --- | --- | --- | --- |
| `feature/checksum-workspace` (`b198d92`) | `archive/checksum-workspace` | Early checksum workspace plus CI pins for macOS and Studio runners | Duplicated: checksums ship in `main` (`workspace.rs`, `FilesWorkspace.svelte`); CI has since been rewritten. Deleted |
| `feature/image-cropping` (`2077dc2`) | `archive/image-cropping` | Crop tool and a sync of native fixes | Duplicated: crop, rotate and flip are implemented in `main` (`CropPreview.svelte`, capability matrix). Deleted |
| `feature/pdf-tools` (`a36e29d`) | `archive/pdf-tools` | First PDF page tools; PR #14 closed unmerged | Obsolete: `main` has a pure-Rust PDF engine covering merge, split, reorder, compress, protect and more. Branch predates it. Deleted |
| `feature/studio-platform-checks` (`b341646`) | `archive/studio-platform-checks` | Windows/Linux Studio CI, a `runner.rs` fix for engine names and a CONTRIBUTING note | Duplicated: the same matrix job, `runner.rs` change and note are in `main`. Deleted |
| `feature/studio-workspace` (`bed8780`) | `archive/studio-workspace` | First Studio workspace import (about 88k lines) | Obsolete: superseded by the redesigned Studio in `main`. Deleted |

`git cherry` reports these commits as not patch-identical because `main` carries later rewrites of the same work; the review above compared behaviour, not just patches. Nothing needed porting.

## Branches left alone

- `feature/table-editor` and `fix/spreadsheet-processing` are in review and untouched.

## Local `codex/*` and research branches

These are checked out in worktrees under `../filewirl-research/worktrees`. They were not renamed or deleted: renaming a branch checked out in another worktree is possible but would break those checkouts' upstream tracking and any notes that name them. Branches ahead of `main` hold work not yet merged.

| Worktree | Branch | Commits ahead of main | Uncommitted files |
| --- | --- | --- | --- |
| brand-refresh | `codex/brand-refresh` | 1 | 0 |
| checksum-workspace | `feat/checksum-workspace` | 3 | 0 |
| colour-managed-previews | `codex/colour-managed-previews` | 1 | 0 |
| gesture-lifecycle | `codex/gesture-lifecycle` | 1 | 0 |
| image-adjustments | `codex/image-adjustments` | 1 | 0 |
| image-animation | `codex/image-animation` | 0 | 0 |
| image-animation-frames | `codex/image-animation-frames` | 0 | 0 |
| image-canvas | `codex/image-canvas` | 1 | 0 |
| image-comparison | `codex/image-comparison` | 1 | 0 |
| image-cropping | `codex/image-cropping` | 2 | 0 |
| image-edit-preview | `codex/image-edit-preview` | 0 | 0 |
| image-export-controls | `codex/image-export-controls` | 1 | 0 |
| image-gif | `codex/image-gif` | 0 | 0 |
| image-ico | `codex/image-ico` | 0 | 0 |
| image-metadata | `codex/image-metadata` | 0 | 0 |
| image-overlays | `codex/image-overlays` | 1 | 0 |
| image-palette | `codex/image-palette` | 1 | 0 |
| image-png-compression | `codex/image-png-compression` | 0 | 0 |
| image-previews | `codex/image-previews` | 0 | 0 |
| image-resize | `codex/image-resize` | 2 | 0 |
| image-watermarks | `codex/image-watermarks` | 1 | 0 |
| image-webp-compression | `codex/image-webp-compression` | 0 | 17 |
| native-appearance | `codex/native-appearance` | 2 | 0 |
| pdf-tools | `feat/pdf-tools` | 4 | 0 |
| profiled-image-edits | `codex/profiled-image-edits` | 1 | 0 |
| static-image-formats | `codex/static-image-formats` | 1 | 0 |
| studio-file-drop | `codex/studio-file-drop` | 1 | 0 |
| studio-navigation | `codex/studio-tool-search` | 6 | 0 |
| studio-platform-checks | `codex/studio-platform-checks` | 2 | 0 |

Worth a look before cleanup: `studio-navigation` (branch `codex/studio-tool-search`, 6 ahead; the name differs from its worktree), `feat/pdf-tools` and `feat/checksum-workspace` (older drafts of the archived work), and `image-webp-compression`, which has uncommitted files.

## Deployments

`gh api repos/RohitPulamarasetty/filewirl/deployments` returns no records and the repository has no GitHub environments, so there was nothing to deactivate. The site is deployed by Vercel, outside GitHub deployment records, and was not touched.
