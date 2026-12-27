import { describe, expect, test, vi } from 'vitest'
import { createSession, fileAddress, type Shown } from './session.ts'

const plugin = { id: 'notes', name: 'Notes', icon: 'note' as const, nav: [], bundle: '/apps/notes/bundle/x.js', digest: 'x' }
const shown = (files: Record<string, string>): Shown => ({ view: 'one', data: {}, errors: {}, locale: 'en', files })

describe('files of a page', () => {
  test('the elements redraw when a key names another file, not when only its address is signed again', () => {
    const session = createSession(plugin, () => ({ post: () => undefined, destroy: () => undefined }))
    const redraw = vi.fn()
    session.mount(shown({ file: '/apps/notes/drive/u/inline/3?signature=a' }))
    session.subscribe(redraw)

    session.update(shown({ file: '/apps/notes/drive/u/inline/3?signature=b' }))
    expect(redraw).not.toHaveBeenCalled()

    session.update(shown({ file: '/apps/notes/drive/u/inline/4?signature=c' }))
    expect(redraw).toHaveBeenCalledTimes(1)
    expect(fileAddress(session.pageFiles(), 'file')).toBe('/apps/notes/drive/u/inline/4?signature=c')
    session.destroy()
  })
})
