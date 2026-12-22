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
    vi.spyOn(http, 'getClient').mockReturnValue({
      request: async (config) => {
        asked.push(config.url)
        return { status: 200, headers: {}, data: JSON.stringify({ entries: [entry(4, 'plans', true), entry(7, 'manifest.pdf', false)], next: null }) }
      },
    })
    vi.useFakeTimers()
    const view = await draw([[2, 'FilePicker', { label: 'Attach a file', open: true }, ['choose', 'close'], []]])
    expect(globalThis.document.querySelector('[role="dialog"]')?.textContent).toContain('From Notes')

    await typeIn(globalThis.document.querySelector('[role="dialog"] input'), 'mani')
    await act(() => vi.advanceTimersByTimeAsync(300))
    const rows = [...globalThis.document.querySelectorAll('[role="dialog"] li button')]
    expect(rows.map((row) => row.textContent)).toEqual(['manifest.pdf'])
    await click(rows[0])

    expect(asked[0]).toContain('/files/suggest?q=mani')
    expect(view.sent).toEqual([['choose', { id: 7 }]])
    expect(globalThis.document.querySelector('[role="dialog"]')).toBeNull()
  })

  test('a file node links into Files', async () => {
    const view = await draw([[2, 'FileLink', { label: 'Open', node: 7, name: 'a & b.pdf' }, [], []]])

    expect(view.container.querySelector('a')?.getAttribute('href')).toBe('/files/search?q=a+%26+b.pdf&open=7')
  })
})
