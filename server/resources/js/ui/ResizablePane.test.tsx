import { renderToStaticMarkup } from 'react-dom/server'
import { describe, expect, test } from 'vitest'
import { clampPaneWidth, parsePaneWidth } from './hooks/usePaneResize'
import { ResizablePane } from './ResizablePane'

describe('ResizablePane', () => {
  test('renders subtle resize separator on the inner divider edge with width and bounds', () => {
    const leftHtml = renderToStaticMarkup(
      <ResizablePane storageKey="sidenav" side="left" defaultWidth={224} minWidth={180} maxWidth={380} aria-label="Navigation">
        <div>Items</div>
      </ResizablePane>,
    )
    expect(leftHtml).toContain('width:224px')
    expect(leftHtml).toContain('role="separator" aria-label="Navigation"')
    expect(leftHtml).toContain('cursor-col-resize')
    expect(leftHtml).toContain('-right-1')
    expect(leftHtml).toContain('aria-valuemin="180"')
    expect(leftHtml).toContain('aria-valuemax="380"')

    const rightHtml = renderToStaticMarkup(
      <ResizablePane storageKey="companion" side="right" defaultWidth={336} minWidth={280} maxWidth={560} aria-label="Companion">
        <div>Rail</div>
      </ResizablePane>,
    )
    expect(rightHtml).toContain('width:336px')
    expect(rightHtml).toContain('-left-1')
  })

  test('omits inline width and separator when disabled on narrow viewports', () => {
    const html = renderToStaticMarkup(
      <ResizablePane storageKey="mail-list" side="left" defaultWidth={480} minWidth={280} maxWidth={680} disabled aria-label="Mail">
        <div>List</div>
      </ResizablePane>,
    )
    expect(html).not.toContain('role="separator"')
    expect(html).not.toContain('width:480px')
  })

  test('clamps and parses persisted widths safely within bounds and viewport budget', () => {
    expect(parsePaneWidth('', 224, 180, 380)).toBe(224)
    expect(parsePaneWidth('999', 224, 180, 380)).toBe(380)
    expect(parsePaneWidth('120', 224, 180, 380)).toBe(180)
    expect(clampPaneWidth(500, 180, 600, 700)).toBe(380)
  })
})
