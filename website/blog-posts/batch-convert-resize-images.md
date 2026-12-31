---
title: How to convert and resize hundreds of images at once
heading: How to convert and resize hundreds of images at once
description: Resize and convert a whole folder of photos in one go on your own computer: choosing dimensions, format and quality, plus commands for macOS and Linux.
summary: A practical order for batch work: decide the size, pick the format, test three pictures, then run the folder.
category: Guides
tags: batch processing, image resizing, WebP, JPG
published: 2026-12-31
updated: 2026-12-31
files: PNG, WebP
order: 5
related: small-file-millions-of-pixels, heic-to-jpg-mac-windows-linux, wirl-vs-studio
---
> Decide the pixel size first, then the format, then the quality. Test the settings on three different pictures, and only then run the whole folder. Always write to new files.

## Pick the size before the format

People often start by lowering quality, but dimensions matter more. A phone photo is about 4,000 pixels wide. If it will be shown 800 pixels wide on a page, more than nine in ten of those pixels are thrown away by the browser.

| Use | A sensible width |
|---|---|
| Email or chat | 1,600 px |
| Full-width website picture | 1,920 px |
| Picture inside an article | 1,200 px |
| Shop thumbnail | 400 to 600 px |
| A 15 × 10 cm print | 1,800 px |

The print figure comes from 300 dots per inch: 15 cm is just under six inches, and six times 300 is 1,800.

## Then the format

- **JPG** for photos that have to open anywhere.
- **WebP** for websites. It is usually smaller than JPG at a similar look, and current browsers all support it.
- **PNG** for screenshots, logos and anything with sharp edges or transparency.
- **AVIF** is often smaller still, but takes longer to save and older software may not open it.

## Run the batch in Filewirl

1. Open Resize images and drop the whole folder on the window.
2. Choose Maximum width and enter the number. Proportions are kept, and pictures that are already smaller are not enlarged.
3. Choose the format and quality.
4. Look at the preview for a few pictures: one with fine detail, one with skin or sky, one with text.
5. Run it. The copies are saved as new files.

If one picture is damaged, it is named and skipped and the rest continue. You can also build file names from the original name, the size and a counter. The [resize guide](/resize-images) and the [converter guide](/convert-images) cover the other options.

## Or use a command

macOS includes `sips`. This makes copies 1,600 pixels on the longer side, in a folder named small:

```
mkdir small
sips -Z 1600 *.jpg --out small
```

With ImageMagick, on any system, this resizes and converts to WebP:

```
mkdir small
magick mogrify -path small -resize "1600x1600>" -quality 82 -format webp *.jpg
```

The `>` means “only if larger”. Keep `-path`, because without it mogrify can write over your originals.

## Mistakes that cost time

- Converting JPG to PNG to “improve” it. The file grows and the lost detail stays lost.
- Compressing the same JPG again and again. Go back to the original each time.
- Forgetting orientation. Some tools drop the rotation flag, and portraits come out sideways. Check one portrait before the full run.
- Leaving location data in pictures for a public site. Filewirl removes it from copies by default; [here is how to check](/blog/remove-metadata-photos-documents-videos).
