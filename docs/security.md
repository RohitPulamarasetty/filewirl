# Security notes

How Filewirl treats files and updates, and the known advisories we accept. To report a problem, see the [security policy](../SECURITY.md).

## Input files are untrusted

- Jobs run in a separate worker process with a cleared environment. It is not an operating system sandbox.
- Images, PDFs, archives, XML and spreadsheets have limits on size, nesting and expansion. They are constants next to the code that uses them.
- Archive entries are rebuilt from plain path components. Absolute paths, `..`, links and devices are never followed. Extraction stops at one million entries or 64 GiB, or when less than 512 MiB of disk space would be left. ZIP extraction also stops on extreme compression ratios.
- XML is parsed without DTDs or external entities. SVG can't load anything from outside the file.
- The media engine is built without network support and is given `file:` paths and a protocol allow list, so a playlist can't open a URL.
- Outputs are created next to the destination, checked, and renamed into place without replacing anything.

## The interface has few rights

The web view in Studio gets ids instead of paths, and only the commands listed in `apps/studio/src-tauri/capabilities`. It has no file system, shell or HTTP access. Its content policy blocks all remote content.

## Network use

The engine and the command line contain no network code. `cargo deny` bans HTTP and TLS crates so it stays that way. Studio runs `curl` for update checks and downloads and for nothing else.

## Updates

Update packages are signed with a minisign key whose public half is compiled into the app. The signature also covers the version and platform, so an old package can't be passed off as a new one. The feed itself is not signed: someone who could edit a release could hold an update back, but could not make Studio install something the key didn't sign. [Updates](updates.md) has the details, including key rotation.

## Accepted advisories

CI runs `cargo audit` and `cargo deny` on both lockfiles, and `npm audit`, on dependency changes and every week. These, and only these, are ignored in `.cargo/audit.toml` and `apps/studio/src-tauri/.cargo/audit.toml`:

| Crate | Why it is accepted |
| --- | --- |
| `heapless` 0.8 (RUSTSEC-2026-0574 to 0582) | Only `flacenc` uses it, and only its `Vec`. The advisories are about other types |
| `paste`, `ttf-parser`, `rustybuzz` | Unmaintained, with no known vulnerability. `paste` runs at build time |
| `unsafe-libyaml` | Unmaintained. YAML is parsed in the worker. Replacing it would change how YAML is read |
| `chrono` (RUSTSEC-2026-0543) | Unmaintained notice with no newer release. Comes from `rxing` and Tauri |
| `zvariant`, `zvariant_derive`, `zbus_names` | Unmaintained. Part of two Tauri plugins on Linux |
| `zbus` 5.19 (RUSTSEC-2026-0724) | A known vulnerability, **accepted and not fixed**. See below |

### zbus 5 on Linux: RUSTSEC-2026-0724

- **What it is:** a program running as the same user can send a D-Bus message that makes Filewirl stop reading from the session bus. Rated medium, 5.5 (`CVSS:3.1/AV:L/AC:L/PR:L/UI:N/S:U/C:N/I:N/A:H`).
- **What it does to Filewirl:** until it is restarted, notifications stop, and opening another file from the file manager gets no answer. It gives no access to files, runs no code and changes no data. Conversions run in a worker process that doesn't use D-Bus. We worked this out from the advisory and the plugins' source, and have not staged an attack.
- **What it needs:** a program already running in your desktop session, and a bus that passes unknown header fields on, as `dbus-broker` and `dbus-daemon` before 1.13 do.
- **Where it is:** `zbus` 5.19.0 in the Linux packages, through `tauri-plugin-single-instance` 2.5.5 and `tauri-plugin-notification` 2.8.1. macOS and Windows don't contain it. Filewirl 1.0.0 is affected too.
- **Why it is accepted:** the fix is in `zbus` 6.9.0 and there is no patched 5.x. Both plugins still need 5.x ([plugins-workspace#3716](https://github.com/tauri-apps/plugins-workspace/issues/3716), [#3759](https://github.com/tauri-apps/plugins-workspace/pull/3759)).
- **What was done:** the copy of `zbus` 6 that Filewirl also contains is at 6.9.0, and the file pickers moved to a version that doesn't use `zbus`. If it happens, quit Filewirl and open it again.
- **When it goes:** as soon as both plugins use a patched version. [Issue 162](https://github.com/RohitPulamarasetty/filewirl/issues/162) tracks it. It is reviewed by 31 January 2027 and before every release.

Inline styles are allowed in the content policies of Studio and the website. Scripts are not.

## Fuzzing

`scripts/fuzz-inputs.py` feeds mutated files to the release engine and checks that it neither crashes, hangs nor leaves partial output. It runs in the tool verification workflow.
