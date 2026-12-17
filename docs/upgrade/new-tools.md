# PDF editing engine: request types

Studio has screens for all of them (Sign and add, Fill form, Redact, Image
watermark, Resize, Headers and footers, and the bookmark options). All processing is
offline. Inputs are never modified, outputs are reloaded and checked before an
exclusive commit, and existing files are never replaced.

Placed pictures and typed names, initials and dates are visual marks. They are
not digital (cryptographic) signatures, and the UI must not call them that.

## Worker protocol

One JSON request on the standard input of `filewirl worker`. Replies are the
usual `stage`, `completed` and `failed` events.

### `pdf_edit_inspect`

```json
{"protocol":1,"operation":"pdf_edit_inspect","input":"/a.pdf","password":"optional"}
```

Result (`PdfEditInfo`):

| Field | Meaning |
| --- | --- |
| `pages[]` | `{width, height, rotate}`; displayed size in points after crop and rotation |
| `digitally_signed` | Any edit invalidates the signature; warn before editing |
| `protected` | The input needed a password or had restrictions |
| `xfa` | `none`, `hybrid` (filling drops the XFA copy) or `only` (all editing refused) |
| `fields[]` | `{name, kind, value, options, read_only, required, multiline, editable, multi_select, max_length, widgets[]}` |
| `fields[].widgets[]` | `{page, rect, option}` |

`kind` is `text`, `checkbox`, `radio`, `combo`, `list`, `button` or
`signature`. The last two can't be filled.

### `pdf_edit`

```json
{"protocol":1,"operation":"pdf_edit","input":"/a.pdf","password":null,
 "output_dir":null,"name":null,"protect":null,"action":{"kind":"..."}}
```

`protect` is the same `PdfProtection` object the page tools use. Without it the
output is unprotected. Result: `{output, pages, bytes, warnings[]}`; show the
warnings.

A rectangle (`PdfRect`) is `{x, y, width, height}` as fractions (0 to 1) of
the page **as displayed**, origin top left. Page numbers start at 1. Colours are
`[r,g,b]`.

#### `place`

`{"kind":"place","items":[...]}`, 1 to 500 items.

| Item `kind` | Fields (defaults) |
| --- | --- |
| `image` | `page, rect, source`, `opacity` (1), `stretch` (false: keep proportions, centred), `remove_white` (false), `ink` (none) |
| `text` | `page, rect, text`, `size` (fit), `color` (black), `opacity` (1), `align` (`left`, `center`, `right`), `italic`, `bold` |
| `highlight`, `underline`, `strikeout` | `page, rects[]`, `color`, `contents` |
| `rectangle` | `page, rect`, `color`, `width` (1.5 pt), `contents` |
| `note` | `page, x, y, contents`, `color` |

`source` is `{"path":"/sig.png"}` or `{"data":"<base64>"}`, PNG or JPEG, up to
8192 px a side and 30 MB. A drawn signature is a `data` PNG with a transparent
background. For a photographed one set `remove_white`, and `ink` to recolour it.
The whole worker request is limited to 4 MB, so large pictures need `path`.
Typed dates are ordinary `text` items; the caller formats the date.

Images and text become page content. The others are standard PDF annotations
with appearance streams.

#### `image_watermark`

`{"kind":"image_watermark","source":{...},"scale":0.5,"opacity":0.25,"position":"center","remove_white":false,"pages":[]}`

`scale` is the width as a share of the page width. `position` takes the nine
`PdfStampPosition` values. `pages` holds `[first,last]` ranges; empty is all.

#### `fill_form`

`{"kind":"fill_form","values":{"name":"Zoë","agree":true,"colour":"blue","tags":["a","b"]},"flatten":false}`

Keys are full field names. Checkboxes take a boolean; radio and choice fields
take one of `options`; a list takes an array only when `multi_select`. With
`flatten` and empty `values` the form is only flattened.

#### `redact`

`{"kind":"redact","areas":[{"page":1,"rect":{...}}],"dpi":200,"color":[0,0,0],"every_page":false}`

#### `resize`

`{"kind":"resize","size":"a4","orientation":"auto","fit":"fit","pages":[]}`

`size` is `a3`, `a4`, `a5`, `letter`, `legal`, `tabloid` or
`{"custom":{"width":500,"height":700}}` in points. `orientation` is `auto`,
`portrait` or `landscape`; `fit` is `fit` or `fill`.

## Additions to the existing page tools (`PdfToolRequest`)

- `options.stamp.header_footer`: `{header:{left,center,right}, footer:{left,center,right}, size, margin, color, skip_first, pages, date}`.
  Tokens: `{n}`, `{total}` (physical pages), `{file}` (first input's name
  without extension), `{date}` (`date`, or today as YYYY-MM-DD).
- `options.bookmarks` (default true) and `options.bookmark_per_file`.
- `PdfToolCompleted.notes[]`: what merge, split or extract renamed or could not
  carry over.
- Metadata removal already existed: `options.metadata = {"kind":"remove"}`
  removes document information and the document XMP.

## CLI

```
filewirl pdf fields INPUT
filewirl pdf fill INPUT --set name=Ada --set agree=true [--values JSON] [--flatten]
filewirl pdf place INPUT --items JSON
filewirl pdf image-watermark INPUT --image mark.png [--scale 50] [--opacity 25] [--remove-white] [--pages 1,3-5]
filewirl pdf redact INPUT --area PAGE:X,Y,W,H [--dpi 200] [--every-page]    # percentages
filewirl pdf resize INPUT --size a4 [--orientation auto] [--fill] [--pages 1-3]
filewirl pdf merge A B [--bookmark-per-file] [--no-bookmarks]
```

Header and footer text has no CLI command.

## What merge, split and extract keep

Kept for the pages in the output: bookmarks (including named destinations,
converted to direct ones), internal links, form fields (clashing names from
different files get `_2`, `_3`), tag structure, layers and the document
language. Dropped and listed in `notes`: attachments, document scripts, page
labels, XFA data, form calculations, digital signature values, bookmarks that
run actions and links to pages left out. Keeping every page of one file (reorder
or rotate) rewrites that file in place of rebuilding it, as before.

## Redaction: what it does and its limits

- Marked pages are rendered, the areas painted (rounded outwards by at least a
  pixel) and the page replaced by that picture. Text on the whole page stops
  being selectable or searchable; there is no OCR.
- The output is a new document holding only pages. Document information, XMP,
  bookmarks, tags, attachments, scripts, forms, links and notes are all gone,
  on every page. Visible annotations and filled fields on unmarked pages become
  page content. There are no earlier revisions in the file.
- Unmarked pages keep their text. Each is compared with the original at 72 dpi
  and turned into a picture if it differs. Documents with layers are turned into
  pictures entirely.
- Only marked areas are removed. The same words or pictures elsewhere stay,
  including a shared picture that an unmarked page draws (even clipped out of
  sight). `every_page` avoids this.
- Rendering uses the built-in renderer. Anything it can't draw is missing from
  picture pages, and annotations without an appearance are not drawn. People
  should check the result.
- Up to 500 picture pages, 40 megapixels each.

## Other limits

- Editing opens PDFs of up to 1 GB and 5,000 pages.
- Text uses installed fonts plus the bundled one. A field's own font is not
  reused. Mixed-direction text is not reordered. Password fields are not filled.
- Resize with `fill` hides overflow but does not remove it. Resize is not
  redaction.
- Removing metadata does not remove XMP attached to individual pages or
  pictures.

## Studio

The page editor sends rectangles as fractions of the displayed page. Pictures
drawn, typed or uploaded in Studio are passed to the host as data and written to
private temporary files; the host refuses any path sent by the page. A signature
or initials are kept only when the person chooses to, as PNG in `signatures.json`
in the app's data folder (at most eight, readable by the user only, deletable).
Studio's page preview is a placement guide; the saved file is what counts.


What the screens send is recorded by `scripts/check-new-tools.mjs` and run
through the real commands and engine by `workspace/ui_contract.rs` when
`FILEWIRL_TEST_ENGINE_DIR` names a folder holding `filewirl-engine` and
`filewirl-media` (not on Windows). `scripts/test-desktop-ui.py` works through the
screens in the packaged Windows and Linux app in CI; that part has not yet run.
