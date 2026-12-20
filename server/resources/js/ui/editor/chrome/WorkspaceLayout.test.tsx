import { renderToStaticMarkup } from 'react-dom/server'
import { expect, it } from 'vitest'
import { EditorStatusBar, EditorToolBar, EditorWorkArea, EditorWorkspace } from './WorkspaceLayout'

it('lays out labeled tools, optional panels, the viewport and status without coupling editors', () => {
  const html = renderToStaticMarkup(
    <EditorWorkspace
      data-testid="document-workspace"
      toolbar={<EditorToolBar label="Editing tools"><button type="button">Select</button></EditorToolBar>}
      status={<EditorStatusBar>Page 1</EditorStatusBar>}
    >
      <EditorWorkArea leading={<aside aria-label="Layers" />} trailing={<aside aria-label="Properties" />}>
        <section aria-label="Canvas" />
      </EditorWorkArea>
    </EditorWorkspace>,
  )
  expect(html).toContain('role="toolbar" aria-label="Editing tools"')
  expect(html).toContain('type="button">Select</button>')
  expect(html).toMatch(/role="status"[^>]*>Page 1<\/div>/)
  expect(html).toContain('<aside aria-label="Layers"></aside><section aria-label="Canvas"></section><aside aria-label="Properties"></aside>')
})
