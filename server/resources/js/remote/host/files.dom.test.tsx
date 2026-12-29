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
  const folderServer = () => {
    const posted: [string, unknown][] = []
    vi.spyOn(http, 'getClient').mockReturnValue({
      request: async (config) => {
        if (config.method !== 'post') return { status: 200, headers: {}, data: JSON.stringify({ entries: [], next: null }) }
        posted.push([config.url, config.data])
        return { status: 200, headers: {}, data: JSON.stringify(entry(12, 'Notes', true)) }
      },
    })
    return posted
  }
  const newFolder = () => globalThis.document.querySelector('[role="dialog"] form[aria-label="New folder in My files"]')
  const named = () => newFolder()?.querySelector<HTMLInputElement>('input') ?? null

  test.each([
    [undefined, false, { id: 12 }],
    ['needed', true, { id: 12, write: true }],
  ])('one confirm makes a new folder and gives it to the app (write %s)', async (write, writes, told) => {
    const posted = folderServer()
    vi.useFakeTimers()
    const view = await draw([[2, 'FilePicker', { label: 'Choose', open: true, kind: 'folder', write }, ['choose', 'close'], []]])
    expect([newFolder()?.textContent?.includes('New folder in My files'), named()?.value]).toEqual([true, 'Notes'])

    const confirm = newFolder()?.querySelector('button')
    await click(confirm)
    await click(confirm)
    await act(() => vi.advanceTimersByTimeAsync(0))

    expect(posted).toEqual([['/account/app-files/notes/folders', { name: 'Notes', write: writes }]])
    expect(view.sent).toEqual([['choose', told]])
    expect(globalThis.document.querySelector('[role="dialog"]')).toBeNull()
  })

  test('what was typed in the search stands as the name of the new folder', async () => {
    folderServer()
    vi.useFakeTimers()
    await draw([[2, 'FilePicker', { label: 'Choose', open: true, kind: 'folder' }, ['choose'], []]])

    await typeIn(globalThis.document.querySelector('[role="dialog"] input'), 'Scans')
    expect(named()?.value).toBe('Scans')
    await typeIn(named(), 'Receipts')

    expect(named()?.value).toBe('Receipts')
  })

  test('only a folder can be made in the picker', async () => {
    folderServer()
    vi.useFakeTimers()
    await draw([[2, 'FilePicker', { label: 'Choose', open: true }, ['choose'], []]])

    expect(newFolder()).toBeNull()
  })

  test.each([
    ['folder', 'You have no folder yet'],
    ['file', 'You have no file to choose yet'],
  ])('a picker nobody typed in shows the last used ones, or says that there is no %s', async (kind, nothing) => {
    const answers = [[entry(4, 'plans', kind === 'folder')], []]
    const asked: string[] = []
    vi.spyOn(http, 'getClient').mockReturnValue({
      request: async (config) => {
        asked.push(config.url)
        return { status: 200, headers: {}, data: JSON.stringify({ entries: answers.shift() ?? [], next: null }) }
      },
    })
    vi.useFakeTimers()
    const dialog = () => globalThis.document.querySelector('[role="dialog"]')
    const open = async () => {
      await draw([[2, 'FilePicker', { label: 'Choose', open: true, kind }, ['choose'], []]])
      await act(() => vi.advanceTimersByTimeAsync(0))
    }

    await open()
    expect(asked[0]).toContain(`/files/suggest?kind=${kind}`)
    expect([...(dialog()?.querySelectorAll('li button') ?? [])].map((row) => row.textContent)).toEqual(['plans'])
    cleanup()
    await open()

    expect(dialog()?.textContent).toContain(nothing)
  })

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

    expect(asked.at(-2)).toContain('/files/suggest?q=mani&kind=file')
    expect(asked.at(-1)).toBe('/account/app-files/notes')
    expect(posted).toEqual([{ node: 7, write: false }])
    expect(view.sent).toEqual([['choose', { id: 7 }]])
    expect(globalThis.document.querySelector('[role="dialog"]')).toBeNull()
  })

  test('the page narrows what can be picked, and asking for changes leaves the person to decide', async () => {
    const asked: string[] = []
    const posted: unknown[] = []
    vi.spyOn(http, 'getClient').mockReturnValue({
      request: async (config) => {
        asked.push(config.url)
        if (config.method === 'post') {
          posted.push(config.data)
          return { status: 204, headers: {}, data: '' }
        }
        return { status: 200, headers: {}, data: JSON.stringify({ entries: [entry(4, 'plans', true)], next: null }) }
      },
    })
    vi.useFakeTimers()
    const props = { label: 'Choose a folder', open: true, kind: 'folder', write: true, accept: ['image/*', 'text/plain'] }
    await draw([[2, 'FilePicker', props, ['choose'], []]])
    const box = globalThis.document.querySelector<HTMLInputElement>('[role="dialog"] input[type="checkbox"]')
    expect(box?.checked).toBe(false)

    await typeIn(globalThis.document.querySelector('[role="dialog"] input:not([type="checkbox"])'), 'pla')
    await act(() => vi.advanceTimersByTimeAsync(300))
    await click(box)
    await click(globalThis.document.querySelector('[role="dialog"] li button'))
    await act(() => vi.advanceTimersByTimeAsync(0))

    expect(asked.at(-2)).toContain('q=pla&kind=folder&accept=image%2F*%2Ctext%2Fplain')
    expect(posted).toEqual([{ node: 4, write: true }])
  })

  test.each([
    ['Open and allow changes', true],
    ['Only read', false],
  ])('a page that needs to change the file asks for it or for reading: %s', async (answer, write) => {
    const posted: unknown[] = []
    vi.spyOn(http, 'getClient').mockReturnValue({
      request: async (config) => {
        if (config.method === 'post') posted.push(config.data)
        return { status: 200, headers: {}, data: JSON.stringify({ entries: [{ id: 4, name: 'lease.pdf', mime: 'application/pdf', isDir: false }] }) }
      },
    })
    vi.useFakeTimers()
    const view = await draw([[2, 'FilePicker', { label: 'Sign a file', open: true, write: 'needed' }, ['choose', 'close'], []]])
    expect(globalThis.document.querySelector('[role="dialog"] input[type="checkbox"]')).toBeNull()

    await typeIn(globalThis.document.querySelector('[role="dialog"] input'), 'lea')
    await act(() => vi.advanceTimersByTimeAsync(300))
    await click(globalThis.document.querySelector('[role="dialog"] li button'))
    expect(posted).toEqual([])
    const asking = globalThis.document.querySelector('[role="dialog"]')
    expect(asking?.textContent).toContain('lease.pdf')
    await click([...(asking?.querySelectorAll('button') ?? [])].find((button) => button.textContent === answer))
    await act(() => vi.advanceTimersByTimeAsync(0))

    expect(posted).toEqual([{ node: 4, write }])
    expect(view.sent).toEqual([['choose', { id: 4, write }]])
    expect(globalThis.document.querySelector('[role="dialog"]')).toBeNull()
  })

  test('a picture appears once the page names its file', async () => {
    const view = await draw([[2, 'Image', { file: 'chosen', alt: 'Chosen' }, [], []]])
    expect(view.container.querySelector('img')).toBeNull()

    await view.show({ chosen: '/apps/notes/drive/2/inline/3' })

    expect(view.container.querySelector('img')?.getAttribute('src')).toBe('/apps/notes/drive/2/inline/3')
  })

  test.each([['filled', true], ['text', false]])('a link to a file may be drawn %s', async (variant, isFilled) => {
    const view = await draw([[2, 'FileLink', { label: 'Save the file', file: 'export', variant }, [], []]], { export: '/apps/notes/files/export' })

    expect(view.container.querySelector('a[download]')?.className.includes('bg-primary')).toBe(isFilled)
  })

  test('a file node links into Files', async () => {
    const view = await draw([[2, 'FileLink', { label: 'Open', node: 7, name: 'a & b.pdf' }, [], []]])

    expect(view.container.querySelector('a')?.getAttribute('href')).toBe('/files/search?q=a+%26+b.pdf&open=7')
  })
})
