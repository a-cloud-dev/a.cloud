import { act } from 'react'
import { http } from '@inertiajs/react'
import { afterEach, describe, expect, test, vi } from 'vitest'
import { draw, typeIn, click, cleanup } from './testing.dom.tsx'

afterEach(() => {
  cleanup()
  vi.restoreAllMocks()
  vi.useRealTimers()
})

const entry = (id: number, name: string, isDir: boolean) => ({ id, name, isDir, mime: 'application/pdf' })

describe('files of a plugin page', () => {
  test('the person picks one file and the plugin hears only its number', async () => {
    const asked: string[] = []
    const posted: unknown[] = []
    vi.spyOn(http, 'getClient').mockReturnValue({
      request: async (config) => {
        asked.push(config.url)
        if (config.method === 'post') {
          posted.push(config.data)
          return { status: 204, headers: {}, data: '' }
        }
        return { status: 200, headers: {}, data: JSON.stringify({ entries: [entry(4, 'plans', true), entry(7, 'manifest.pdf', false)], next: null }) }
      },
    })
    vi.useFakeTimers()
    const view = await draw([[2, 'FilePicker', { label: 'Attach a file', open: true }, ['choose', 'close'], []]])
    expect(globalThis.document.querySelector('[role="dialog"]')?.textContent).toContain('From Notes')

    await typeIn(globalThis.document.querySelector('[role="dialog"] input'), 'mani')
    await act(() => vi.advanceTimersByTimeAsync(300))
    const rows = [...globalThis.document.querySelectorAll('[role="dialog"] li button')]
    expect(rows.map((row) => row.textContent)).toEqual(['plans', 'manifest.pdf'])
    expect(view.sent).toEqual([])
    await click(rows[1])
    await act(() => vi.advanceTimersByTimeAsync(0))

    expect(asked[0]).toContain('/files/suggest?q=mani')
    expect(asked[1]).toBe('/apps/notes/choices')
    expect(posted).toEqual([{ node: 7, write: false }])
    expect(view.sent).toEqual([['choose', { id: 7 }]])
    expect(globalThis.document.querySelector('[role="dialog"]')).toBeNull()
  })

  test('a picture appears once the page names its file', async () => {
    const view = await draw([[2, 'Image', { file: 'chosen', alt: 'Chosen' }, [], []]])
    expect(view.container.querySelector('img')).toBeNull()

    await view.show({ chosen: '/apps/notes/drive/2/inline/3' })

    expect(view.container.querySelector('img')?.getAttribute('src')).toBe('/apps/notes/drive/2/inline/3')
  })

  test('a file node links into Files', async () => {
    const view = await draw([[2, 'FileLink', { label: 'Open', node: 7, name: 'a & b.pdf' }, [], []]])

    expect(view.container.querySelector('a')?.getAttribute('href')).toBe('/files/search?q=a+%26+b.pdf&open=7')
  })
})
