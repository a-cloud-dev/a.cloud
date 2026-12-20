# PDF redaction

**Mark for Redaction** only marks a region. The file is not redacted until **Apply Redactions** succeeds and the rewritten file is saved. The regression test uses an ordinary synthetic PDF with two separate vector-text lines. It marks one line, saves the new PDF, and checks that the original text cannot be found in the reopened document while its neighboring line remains searchable.

This does not certify removal of the same information elsewhere, such as in images or OCR layers outside the marked region, forms, annotations, attachments, or document metadata. It also does not purge copies or prior Drive versions. Check the exported copy before sharing it; do not share the original or its version history. Crop and Edit text are not redaction.
