---
title: How to convert HEIC to JPG on Mac, Windows and Linux
heading: How to convert HEIC to JPG on Mac, Windows and Linux
description: Turn iPhone HEIC photos into JPG on macOS, Windows or Linux without uploading them, one photo or hundreds, and stop your iPhone from making new ones.
summary: Why iPhone photos arrive as HEIC, and how to turn one or a few hundred of them into JPG on each system.
category: Guides
tags: HEIC, JPG, iPhone photos, batch conversion
published: 2026-12-31
updated: 2026-12-31
files: HEIC, JPG
order: 3
related: batch-convert-resize-images, remove-metadata-photos-documents-videos, small-file-millions-of-pixels
---
> On a Mac, select the photos in Finder and choose Quick Actions › Convert Image. On Windows, install Microsoft's HEIF and HEVC extensions, then save from Paint or use a converter. On Linux, install libheif first. For many photos at once, a batch converter is quicker on any of them.

iPhones save photos as HEIC because the files are roughly half the size of a JPG at similar quality. The catch is that HEIC uses HEVC compression, which is covered by patents. Many programs and websites leave it out, and so the photo your friend sends won't open.

## macOS

macOS reads HEIC by itself. For a few photos:

1. Select them in Finder.
2. Control-click and choose Quick Actions, then Convert Image.
3. Pick JPEG and a size. Copies appear in the same folder.

Preview can do it too, with File › Export, and shows a quality slider.

## Windows

Windows needs two add-ons from the Microsoft Store: HEIF Image Extensions and HEVC Video Extensions. Microsoft charges a small fee for the second one. With both installed, Photos and Paint open HEIC files, and Paint can save a JPG with File › Save as.

If you only have a handful of photos, it can be simpler to have the phone send JPG in the first place, as described below.

## Linux

Install libheif and an HEVC plugin for it. On Ubuntu and Debian that is:

```
sudo apt install libheif1 libheif-plugin-libde265
```

Some distributions stopped installing the plugin by default, which is why HEIC may have worked before an upgrade and not after.

## Many photos at once

Filewirl uses the codec your system already has and converts a whole folder in one go.

1. Open Convert images and drop the folder on the window.
2. Choose JPG. The Balanced quality suits sharing, and Best stays closest to the original.
3. Convert. The JPG files are saved beside the HEIC files, which are not changed.

Location and camera details are left out of the copies unless you ask to keep them. The [HEIC to JPG guide](/heic-to-jpg) lists the settings. If the codec is missing on your computer, Filewirl says which one to install.

## Stop your iPhone from saving HEIC

In the iPhone's settings, open Camera, then Formats, and choose Most Compatible. New photos are saved as JPG and take more space. To keep HEIC on the phone and still get JPG on a computer, open the Photos settings and set the transfer option to Automatic. It converts photos as they are copied over a cable.

## Should you keep the originals?

Yes, if you have room. JPG is a lossy format, so each conversion drops a little detail, and HEIC can hold more colour than JPG. Convert copies to share and keep the HEIC files as your archive.
