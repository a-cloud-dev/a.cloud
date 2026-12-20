# Edit existing PDF text

| Task | Where | Checks and limits |
| --- | --- | --- |
| Correct a line on the current page | **Edit text** → highlighted line → type in the line itself and press **Enter** or **Apply text change** | The worker checks the source line, PDF revision, and that the replacement preserves font and layout. The button appears only in writable local PDF sessions with both source-text commands. |
| Choose with the keyboard | Tab to **Edit text**, then to a highlighted line. Enter or Space focuses the input directly on the line. Escape cancels the draft and returns focus. **List of lines** is an alternative to tabbing through the page. | Older workers and pages without verified renderer coordinates show a non-modal line list in the editor toolbar automatically. Nothing is selected using untransformed source coordinates. |
| Edit on a cropped or rotated page | Same controls wherever the engine provides verified visible bounds. | Unsupported or off-page bounds do not become hit targets. Zoom scales the display rectangle; edits and page changes replace stale targets rather than repositioning old source tickets. |
| Change text that needs more room, styled or scanned text | Not part of this tool. | Current source editing accepts only compatible simple lines and printable ASCII that fits within the original measured bounds, even if the number of characters changes. It neither reflows documents nor performs OCR or redaction. Incremental PDF revisions can retain prior text. |

The browser asks the worker for `contentText.lines({page, includeViewRects: true})` only in edit mode, with an older-worker retry without the optional flag. Rendering consumes optional top-left display `viewRect` coordinates, but mutations are independently pinned to the original source text, baseline, page, and worker revision.
