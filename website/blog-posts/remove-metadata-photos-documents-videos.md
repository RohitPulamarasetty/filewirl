---
title: How to remove metadata from photos, PDFs and videos
heading: How to remove metadata from photos, documents and videos
description: Photos can record where they were taken, and documents who wrote them. How to see and remove metadata from images, PDFs, Word files, audio and video.
summary: Files carry details you can't see on the page: places, names, dates. How to find them and share a copy without them.
category: Privacy
tags: metadata, EXIF, GPS, PDF properties
published: 2026-12-31
updated: 2026-12-31
files: EXIF, CLEAN
order: 7
related: local-file-processing-privacy, heic-to-jpg-mac-windows-linux, compress-pdf-offline
---
> Save a clean copy before you share, and check that copy. Photos can hold a GPS position, PDFs and office files an author's name, and videos the place and the phone. Removing metadata does not hide anything visible in the file itself.

## What is in there

| File | Typical hidden details |
|---|---|
| Phone photo | Date and time, camera, exposure, often the exact location |
| PDF | Author, title, the program that made it |
| Word, Excel or PowerPoint | Author, company, last editor, comments and tracked changes |
| Phone video | Date, phone model, often the location |
| Music and recordings | Artist, album, cover picture, sometimes the software used |

Social networks often strip photo details when they show a picture. Email, cloud links and many messaging apps that send “the original file” do not.

## Photos

To look first, open the picture's information panel. On a Mac, that is Tools › Show Inspector in Preview. On Windows, right-click, then Properties › Details, where “Remove Properties and Personal Information” can also make a clean copy.

In Filewirl, open [Image metadata](/tools/image-metadata), read what is listed and save a copy. Everything is removed unless you tick a group to keep, such as your copyright line. You also get this without asking: any picture that Filewirl converts or resizes loses its location by default.

## PDFs

A PDF's title and author often come from a template or an old draft. [PDF properties](/tools/pdf-properties) shows the fields and can clear them all.

Two things it does not touch are comments and text on the page. If a name is printed in the document, clearing the properties won't hide it. For that you need [redaction](/redact-pdf).

## Word, Excel and PowerPoint files

Use the office program itself, because it knows about comments and tracked changes. In Word, choose File › Info › Check for Issues › Inspect Document. In LibreOffice, open File › Properties and choose Reset Properties. If the reader only has to read, send a PDF instead, and check its properties too.

## Audio and video

[Remove media metadata](/tools/remove-media-metadata) saves a copy without tags or location. The sound and picture are not re-encoded, so quality stays the same. You can keep the title, artist and cover if you want them.

## Don't upload the file to clean it

A website that removes a photo's location receives the location first. This is one job where working locally is the whole point.

## Check the copy

Open the new file's details once more. Then look at the picture itself: a street sign, a badge or a reflection can say as much as a GPS tag. If so, [blur or cover that part](/blur-and-redact-photos).
