# Make searchable copy

Open a small scanned PDF in Drive and choose **Make searchable copy**. The editor recognizes German and English on the device and downloads a separate `-searchable.pdf`. German and English models both run, with the interface language given priority. It does not update the Drive file or edit history; there is no upload or CDN request for recognition.

The action is available only in writable local editor sessions on PDFs containing image-only scan pages accepted by PDFCraft. Up to 12 scan pages in a PDF of up to 24 pages are recognized sequentially; existing text pages and blank pages are preserved. Limits are 8 MiB input/output, 12 million pixels per scan and 48 million overall. Rotated scans and signed, protected, annotated or damaged documents are excluded. It does not repair scans or reflow documents. OCR text can contain errors.

## Packaging

The production web build runs `server/scripts/prepare-pdf-ocr.mjs` after frozen pnpm installation. It verifies SHA-256 for each served asset, then copies the worker, LSTM core, core WASM and two model files to `server/public/ocr/pdf/6.0.1`. The app bundles the build readiness marker and additionally checks needed files on the same origin; the action is absent if either engine capability or assets are unavailable. The upstream Tesseract postinstall fundraising step is explicitly disabled.

- [Tesseract.js 6.0.1](https://github.com/naptha/tesseract.js/tree/v6.0.1), Apache-2.0. Its license ships beside the worker.
- [Tesseract.js-core 6.0.0](https://github.com/naptha/tesseract.js-core), Apache-2.0. Its license ships beside the runtime.
- German and English models via the pinned `@tesseract.js-data` 1.0.0 packages, `4.0.0_best_int`; [upstream tessdata_best](https://github.com/tesseract-ocr/tessdata_best), Apache-2.0. The distributed model files are accompanied by their package readmes and the Apache license text.

The authenticated test is `editor-pdf-ocr-drive.spec.ts`; it generates a synthetic three-page PDF containing two bitmap scans and an existing searchable page in Chromium, downloads a searchable copy, checks for source writes and third-party requests, then reopens the copy and finds the recognized text.
