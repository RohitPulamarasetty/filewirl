# Filewirl text recogniser for Linux

The Linux packages include `filewirl-ocr`, a small build of Tesseract that Filewirl runs as a separate program to read text in scans. macOS and Windows use the recogniser that comes with the system.

| Component | Version | Licence | Used for |
| --- | --- | --- | --- |
| [Tesseract](https://github.com/tesseract-ocr/tesseract) | 5.5.6 | Apache-2.0 | Recognising text |
| [Leptonica](http://www.leptonica.org) | 1.87.0 | BSD-2-Clause | Preparing the picture |
| [tessdata_fast](https://github.com/tesseract-ocr/tessdata_fast), English | commit `8741641` | Apache-2.0 | The English model |

`scripts/build-ocr-engine.sh` in the Filewirl repository is the complete recipe. It downloads these exact versions and checks their SHA-256 values. The program has no network, archive or training parts.

It reads English. If Tesseract is also installed from your distribution, Filewirl uses that one first and offers its languages too.

The licence texts are in this folder. To update a component, change its version and checksum in the script.
