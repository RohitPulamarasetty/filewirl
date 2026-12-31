---
title: How to compress a PDF offline, for free
heading: How to compress a PDF offline, for free
description: Make a PDF small enough to email or upload without sending it to a website. What makes PDFs large, free ways to shrink them, and how to hit a size limit.
summary: What makes a PDF large, how to shrink it on your own computer, and what to do when a form insists on 2 MB.
category: Guides
tags: PDF, compression, file size
published: 2026-12-31
updated: 2026-12-31
files: 9 MB, 2 MB
order: 4
related: local-file-processing-privacy, small-file-millions-of-pixels, convert-files-offline
---
> Pictures make PDFs large. To shrink one, re-save its pictures at a lower resolution and leave the text alone. macOS Preview, Ghostscript and Filewirl can all do that without an upload.

## Find out what is making it large

A hundred pages of plain text can be smaller than one phone photo. So look at what is inside:

- **Scans.** Every page is a picture. These shrink the most.
- **Brochures and slides.** Large photos, often far sharper than the page needs.
- **Text from a word processor.** Already small. Compressing rarely helps, and embedded fonts are most of the size.

If your file is mostly text and still large, someone probably pasted in full-size photos. Shrinking those pictures in the original document gives a better result than compressing the PDF afterwards.

## Free ways to do it

**Preview on a Mac.** Open the PDF, choose File › Export and pick the Reduce File Size filter. It is quick, and it has no settings. Scans sometimes come out too soft to read.

**Ghostscript on any system.** This command rebuilds the file with pictures at about 150 dots per inch:

```
gs -sDEVICE=pdfwrite -dPDFSETTINGS=/ebook -o small.pdf large.pdf
```

Use `/screen` for smaller and softer, or `/printer` for larger and sharper.

**Filewirl.** [Compress PDF](/compress-pdf) offers lossless repacking and three picture levels, and shows both sizes before you keep the result. In one of our tests, a 29.9 MB PDF of photos became 8.2 MB at the high level, 3.3 MB at balanced and 1.0 MB at small. A file of mostly text would barely change.

## When there is a strict limit

Portals like “2 MB maximum”. Guessing at settings until the file fits is tedious, so use a tool that aims for the number.

1. Open Compress PDF to a size.
2. Enter the limit and the lowest picture quality you would accept.
3. Run it. Filewirl lowers quality only as far as the limit needs. If the file can't be made that small, it tells you the smallest size it could reach.

If it still doesn't fit, try these before accepting unreadable pages:

- Remove pages nobody asked for.
- [Split the PDF](/split-pdf) if the form accepts several files.
- Scan again in black and white at 200 or 300 dots per inch. Colour scans of text pages waste most of their size.

## Check before you send

Zoom in to 200% on the smallest print, a signature and any stamp. If you can read them, so can the person at the other end. Keep the original, because lost picture detail can't be put back.
