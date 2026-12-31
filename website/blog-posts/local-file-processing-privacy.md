---
title: Why local file processing matters for privacy
heading: Why local file processing matters for privacy
description: What happens when you upload a file to an online converter, which files deserve more care, and how to keep sensitive documents on your own computer.
summary: Uploading a file means trusting someone else's copy of it. When that is fine, when it isn't, and what to do with documents that matter.
category: Privacy
tags: privacy, online converters, sensitive documents
published: 2026-12-31
updated: 2026-12-31
files: SCAN, PDF
order: 2
related: remove-metadata-photos-documents-videos, convert-files-offline, compress-pdf-offline
---
> A file processed on your own computer is never in anyone else's hands. A file sent to a website is, even if only for an hour. For public files that hardly matters. For identity papers, contracts and medical records it does.

## What happens when you upload a file

The browser sends a full copy to a server. Software there opens it, makes a new file and offers you a link. The service then keeps both copies for a while, commonly between an hour and a day, and deletes them.

Good services encrypt the transfer, publish how long they keep files and do what they say. You are still relying on several things you can't see:

- that deletion also covers backups and logs
- that nobody at the company, or at its hosting provider, can open the file
- that the service has not been broken into
- that the site is the real one and not a copy

The last point is not theoretical. In 2025 the FBI's Denver office [warned about fake file converter sites](https://www.fbi.gov/contact-us/field-offices/denver/news/fbi-denver-warns-of-online-file-converter-scam) that did the conversion and also delivered malware or collected personal information from the uploaded files.

## Which files deserve care

| Usually fine to upload | Better kept local |
|---|---|
| A meme or a public picture | Passport and ID scans |
| A flyer you are about to publish | Contracts and signed forms |
| Sample data | Payslips, tax and bank papers |
| A public report | Medical letters |
| Music you made to share | Customer lists and work documents |

Work files need one more thought. Your employer or client may have rules about where documents can go, and an online converter counts as a third party.

## What local processing changes

When a program does the work on your computer, there is no transfer, no waiting copy and no retention policy to read. It keeps working on a plane. Large files go faster too, because the slow part of an online conversion is often the upload.

It does not make you safe by itself. The program still has to come from a source you trust, and your computer needs its normal updates. Local processing removes one risk. It doesn't remove all of them.

## A routine for sensitive documents

1. Work on a copy, so the original stays complete.
2. Remove what the reader doesn't need. Black boxes drawn over text in a normal PDF editor can often be lifted off, so use a tool that deletes what is underneath, such as [Redact PDF](/redact-pdf).
3. Clear the hidden details: author, title, location. See [how to remove metadata](/blog/remove-metadata-photos-documents-videos).
4. Add a password if the file will travel by email, and send the password another way. [Protect PDF](/protect-pdf) uses AES-256.
5. Open the final file and read it once, as the recipient would.

## How Filewirl handles it

Filewirl does every job on your computer. It has no accounts and no telemetry, and it connects to the internet only to check for updates, which you can turn off, and to download them when you ask. Saved photos lose their location and camera details unless you choose to keep them. The [source code](https://github.com/RohitPulamarasetty/filewirl) is public, so none of this has to be taken on trust.
