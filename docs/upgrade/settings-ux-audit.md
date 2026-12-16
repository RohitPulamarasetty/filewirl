# Studio settings: one set of controls

Every Studio workspace now builds its settings from the same controls. No tool
or setting was removed and no tool was added.

## The controls

All are in `apps/studio/src`; those under `controls/` share `Field.svelte`
(label, help, reason it is unavailable, error) and `controls.css` (design tokens
only, so light and dark follow).

| Component | Use it for | Main props |
| --- | --- | --- |
| `controls/Toggle` | On/off (a checkbox with `role="switch"`) | `label`, `bind:checked`, `help`, `disabledReason`, `onchange` |
| `controls/Segmented` | 2 to about 6 short choices (native radios) | `label`, `bind:value`, `options[{value,label,title?,disabled?}]`, `hideLabel` |
| `controls/PresetCards` | Choices that need a line of explanation | `label`, `bind:value`, `options[{value,label,note?}]` |
| `ChoiceSelect` | Long lists; searchable above 8 options | `label`, `bind:value`, `options` |
| `SliderField` | A bounded number: slider, exact box, unit, reset | `min`, `max`, `step`, `unit`, `defaultValue`, `disabledReason`, `help` |
| `controls/Stepper` | An exact number with − and +, unit, reset | `min`, `max`, `step`, `emptyValue` (e.g. 0 = Auto), `compact` |
| `controls/SizeField` | A size with a unit; the value stays in the base unit | `units[{id,factor}]`, `min`, `max` |
| `controls/TextField` | Text or password | `error`, or `invalid` + `describedby` when the message is shown elsewhere |
| `controls/ColorField` | Colour picker, HEX box, reset | `bind:value` (`#rrggbb`), `defaultValue` |
| `AnchorPicker` | Nine positions | `bind:value`, `ids` (when the backend names differ) |
| `controls/AspectPicker` | Shapes drawn to proportion | `options[{value,label,ratio,disabled?,reason?}]` |
| `controls/RangeField` | Start and end on one track | `start`, `end`, `onstart`, `onend`, `format` |
| `controls/Advanced` | Collapsed secondary settings | `label`, `bind:open` |

Behaviour that new tools should keep:

- A `Stepper`, `SizeField` or `TextField` never rounds or clamps what was typed.
  It marks the value and the page refuses to run.
- A `SliderField` explains an impossible number and settles on the nearest limit
  when the box is left. Exposure, contrast, saturation, watermark opacity and
  image-watermark width now behave this way; before, the run button stayed
  disabled.
- `scripts/choose-option.mjs` drives both dropdowns and radio groups.

## Per tool

| Workspace | What changed |
| --- | --- |
| File tools (`FilesWorkspace`: documents, presentations, ebooks, spreadsheets, data, archives, audio, video, utilities, QR) | Switches for every on/off setting; segmented controls for short sets; preset cards for audio and video quality; aspect tiles; steppers for rows per file, pictures per second, crop margins and crop pixels, fades, start number; a slider for volume (disabled with a reason while normalising); part size in MB or GB with common sizes; password and time fields marked when wrong |
| PDF tools | Position grid instead of dropdowns; steppers; switches; compression cards; **new:** colour for page numbers and watermarks, and Allow editing on Protect PDF |
| Images to PDF | Segmented export, orientation, fit and destination; position grid; colour field; steppers; **new:** Reset |
| Combine images | Steppers with Auto for columns and rows; segmented format, fit and alignment; HEX colours for background and labels |
| Split image | Segmented mode and format; steppers; colour field |
| Image editing (`App.svelte`) | Switches; segmented WebP, PNG, colour profile, rotation, destination; size limit in KB or MB; crop shapes as tiles; position grid for canvas and both watermarks; steppers for pixel values; sliders for adjustments and watermark opacity and width; HEX colours |
| Animation, metadata, palette | Stepper for the frame number; switches and segmented source choices |
| Video and audio preview | Trim start and end share one track, keyboard behaviour unchanged |

## Backend mapping

Checked by reading `FileToolOptions` and `tool_settings`
(`crates/core/src/files/mod.rs`), `ImagePdfOptions`, `CombineOptions`,
`SplitOptions`, image `Options` and the PDF structs. No setting was found that
sent the wrong field. Three engine settings Studio did not offer are now offered,
with the engine's defaults:

- `PdfProtection.edit` (default off).
- `PdfPageNumbers.color` (default black) and `PdfTextWatermark.color` (default
  grey). Studio now always sends them.

Still not offered in Studio: the margin of PDF page numbers and watermarks
(`margin`, default 28 points).

## Verified

- `npm run check` and `npm run build` in `apps/studio`.
- The `scripts/check-*.mjs` browser checks in Chromium and WebKit, with IPC
  doubles; combine and split use the real command-line engine to draw.
- New checks in `check-file-settings.mjs`: part size units and limits, stepper
  keys, errors and reset, keyboard use of a switch and a segmented control, and
  no control spilling out of a 360 px panel.
- `capture-ui-audit.mjs --quick` (360 x 640 and 1280 x 800, light and dark): no
  layout findings. It does not open every tool. Selected screenshots were read by
  eye, which found the faults fixed in the last commits (preset card alignment,
  unstyled password boxes, a box wider than a narrow panel).

## Not verified

- The packaged app on macOS, Windows or Linux: native webviews, the system colour
  picker, interface scale.
- Screen readers and forced colours.
- Saving through the desktop app with the new PDF colour and editing settings;
  the engine's own tests cover those fields.
- Interface scales above 100 % (the quick audit skips them).
