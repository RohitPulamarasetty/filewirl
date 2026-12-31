---
title: Why a small image file can hold millions of pixels
heading: Why a small image file can hold millions of pixels
description: File size and image size are different things. How compression hides millions of pixels in a small file, and why a 1 MB picture can fill a computer's memory.
summary: A 1 MB picture can need more than a gigabyte of memory to open. What file size does and doesn't tell you about an image.
category: Explained
tags: pixels, megapixels, image compression, memory
published: 2026-12-31
updated: 2026-12-31
files: 1 MB, 400 MP
order: 8
related: batch-convert-resize-images, compress-pdf-offline, heic-to-jpg-mac-windows-linux
---
> File size tells you how well a picture was compressed. Pixel dimensions tell you how much there is to show. A plain picture with hundreds of millions of pixels can be a small file, and a small, noisy picture can be a large one.

## Two different sizes

A picture is a grid of pixels. Its dimensions, such as 4,032 × 3,024, say how many there are. That one has about 12 million, or 12 megapixels.

Stored plainly, each pixel takes three bytes, or four with transparency. So a 12-megapixel photo is about 36 MB before compression. The file on your phone is perhaps 3 MB, because the format found a shorter way to describe the same grid.

## How compression makes it small

**Lossless formats** such as PNG look for repetition. A white area does not need a million separate notes saying “white”. One note saying “white, a million times” is enough.

**Lossy formats** such as JPG and HEIC also drop detail your eye is unlikely to miss, mostly fine colour changes.

In both, the content decides the size. We saved two JPGs with the same dimensions and the same quality setting. One was a single flat colour, the other was random noise:

| 4,032 × 3,024 JPG, quality 85 | File size |
|---|---|
| One flat colour | 191 KB |
| Random noise | 8.4 MB |

Every ordinary photo falls somewhere between them. Clear sky is cheap. Leaves, hair and film grain are expensive.

## The 1 MB picture that needs a gigabyte

To show or edit a picture, a program has to unpack it. Then the compressed size no longer matters, and only the pixels count.

We made a plain white PNG, 20,000 pixels on each side. The file is 1.2 MB. It has 400 million pixels, so unpacked at three bytes each it takes 1.2 GB of memory, and 1.6 GB with transparency.

Scanned maps, posters and technical drawings are often like this: large areas of paper, small files, enormous dimensions. It is also why careful programs check the dimensions before they open a picture, and why some refuse one that “is only a few megabytes”.

## What this means in practice

- **An upload is refused although the file is small.** The site may have a limit on pixels. Reduce the dimensions, not the quality.
- **The file is large although the picture is small.** It is probably a PNG of a photo. [Convert it](/convert-images) to JPG or WebP.
- **A photo needs to get under a size limit.** [Resize it](/resize-images) first. Halving the width and the height leaves a quarter of the pixels.
- **A program is slow or runs out of memory.** Look at the dimensions. Half the width and height needs a quarter of the memory.

## How to see the dimensions

On a Mac, select the file and press Space, or choose Get Info. On Windows, hover over the file or open Properties › Details. On Linux, the file manager's properties show them for common formats. Multiply the two numbers and divide by a million, and you have the megapixels.
