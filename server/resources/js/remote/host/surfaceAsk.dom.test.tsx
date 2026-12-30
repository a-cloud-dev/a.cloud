import { act, useRef } from 'react'
import { beforeAll, beforeEach, expect, test, vi } from 'vitest'
import { draw, press, startPage } from '@/test-page'
import type { DialogAsked, MenuAsked } from '../surface/protocol.ts'
import type { Beginning } from './useBegin.ts'
import { useSurfaceAsking, type Ask } from './surfaceAsk.tsx'

const twice: DialogAsked = { t: 'dialog', id: 1, clicked: true, title: 'Page', confirm: 'Apply', tabs: [{ title: 'Paper', fields: { top: { kind: 'text', label: 'Top' } } }, { title: 'Margins', fields: { top: { kind: 'text', label: 'Top' } } }] }
let clicks = true
let time = 1000
const copy = vi.fn(async () => undefined)
const link = (to: string | undefined) => (to?.startsWith('/letters/') ? `/apps/easel${to}` : null)
const beginning: Beginning = { offers: () => [], run: () => undefined, entries: () => [] }
const reach = { clickArrived: async () => clicks }

beforeAll(() => import('./surfaceDialog.tsx'))

beforeEach(() => {
  clicks = true
  time = 1000
  vi.spyOn(performance, 'now').mockImplementation(() => time)
  return () => vi.restoreAllMocks()
})

async function surface() {
  startPage()
  const asking: { ask?: Ask } = {}
  function Surface() {
    const frame = useRef<HTMLIFrameElement>(null)
    const { ask, allow, shown } = useSurfaceAsking(frame, 'Easel', { copy, link, beginning })
    return (
      <>
        <iframe ref={frame} title="Drawing" />
        <button type="button" onClick={() => (asking.ask = ask)}>
          Ready
        </button>
        <button type="button" onClick={allow}>
          Passed on
        </button>
        {shown}
      </>
    )
  }
  await draw(<Surface />)
  await press('Ready')
  return async (asked: DialogAsked | MenuAsked) => asking.ask?.(asked, reach)
}

test('the same key twice is refused with its name and opens nothing', async () => {
  const ask = await surface()

  await expect(ask(twice)).rejects.toThrow('more than one field of this dialog is called top')
  expect(document.querySelector('[role="dialog"]')).toBeNull()
})

test('the dialog is loaded with the first question and answers the surface', async () => {
  const ask = await surface()

  const answered = ask({ t: 'dialog', id: 1, clicked: true, title: 'New', confirm: 'Save', fields: { title: { kind: 'text', label: 'Title', value: 'Tea' } } })
  await vi.waitFor(async () => {
    await act(async () => undefined)
    expect(document.body.textContent).toContain('From Easel')
  })
  await press('Save')

  await expect(answered).resolves.toEqual({ values: { title: 'Tea' }, changed: [] })
})

test('an entry of a menu shows the key that does the same', async () => {
  const ask = await surface()

  void ask({ t: 'menu', id: 1, clicked: true, anchor: { x: 1, y: 1, width: 0, height: 0 }, keyboard: false, label: 'Message', entries: [{ id: 'reply', label: 'Reply', keys: 'r' }, { id: 'copy', label: 'Copy', keys: 'mod+c' }, { id: 'pin', label: 'Pin' }] })
  await vi.waitFor(async () => {
    await act(async () => undefined)
    expect([...document.querySelectorAll('[role="menuitem"]')].map((item) => [item.textContent, item.querySelector('kbd')?.textContent])).toEqual([['ReplyR', 'R'], ['CopyCtrl+C', 'Ctrl+C'], ['Pin', undefined]])
  })
})

test('a menu of beginnings that fit nowhere opens like every other and is closed by the person', async () => {
  const ask = await surface()
  const answered = vi.fn()

  void ask({ t: 'menu', id: 1, clicked: true, anchor: { x: 1, y: 1, width: 0, height: 0 }, keyboard: true, label: 'More', entries: [{ id: 'begin', begin: { with: { title: 'x' } } }] }).then(answered)
  await vi.waitFor(async () => {
    await act(async () => undefined)
    expect(document.querySelector('[role="menuitem"]')?.textContent).toBe('No app here takes this')
  })
  expect(document.querySelector('[role="menuitem"]')?.hasAttribute('data-disabled')).toBe(true)
  expect(answered).not.toHaveBeenCalled()

  await act(async () => void document.querySelector('[role="menu"]')?.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true })))
  await vi.waitFor(async () => {
    await act(async () => undefined)
    expect(answered).toHaveBeenCalledWith(null)
  })
})

test('an entry with something to copy copies it in the press and still answers', async () => {
  const ask = await surface()

  const answered = ask({ t: 'menu', id: 1, clicked: true, anchor: { x: 1, y: 1, width: 0, height: 0 }, keyboard: false, label: 'Message', entries: [{ id: 'link', label: 'Copy link', copy: '/letters/7' }] })
  const entry = await vi.waitFor(async () => {
    await act(async () => undefined)
    const found = document.querySelector<HTMLElement>('[role="menuitem"]')
    if (!found) throw new Error('no entry')
    return found
  })
  await act(async () => entry.click())

  expect(copy).toHaveBeenCalledExactlyOnceWith('/letters/7')
  await expect(answered).resolves.toBe('link')
})

test('an entry that leads somewhere is a link, and one that leaves the app opens no menu', async () => {
  const ask = await surface()
  const menu = (to: string): MenuAsked => ({ t: 'menu', id: 1, clicked: true, anchor: { x: 1, y: 1, width: 0, height: 0 }, keyboard: false, label: 'Message', entries: [{ id: 'open', label: 'Open', to }] })

  await expect(ask(menu('/../../admin'))).rejects.toThrow('the address of open leaves the plugin')
  expect(document.querySelector('[role="menu"]')).toBeNull()
  void ask(menu('/letters/7'))
  await vi.waitFor(async () => {
    await act(async () => undefined)
    expect(document.querySelector('a[role="menuitem"]')?.getAttribute('href')).toBe('/apps/easel/letters/7')
  })
})

const name: DialogAsked = { t: 'dialog', id: 1, clicked: false, title: 'Name', confirm: 'Save', fields: { name: { kind: 'text', label: 'Name' } } }
const UNASKED = 'only right after a click or key press in the surface'
const isOpen = () => document.querySelector('[role="dialog"]') !== null
const opened = () =>
  vi.waitFor(async () => {
    await act(async () => undefined)
    expect(isOpen()).toBe(true)
  })

async function confirmed() {
  const ask = await surface()
  const answered = ask({ ...name, clicked: true })
  await opened()
  clicks = false
  await press('Save')
  await answered
  return ask
}

test.each([
  [5000, true],
  [5001, false],
])('a confirmation is good for one more question after %i ms: %s', async (later, isGranted) => {
  const ask = await confirmed()
  time += later

  const again = ask(name)

  if (!isGranted) return expect(again).rejects.toThrow(UNASKED)
  void again
  await opened()
  await expect(ask(name)).resolves.toBeNull()
})

test('a question that is wrong uses the confirmation up', async () => {
  const ask = await confirmed()

  await expect(ask({ ...twice, clicked: false })).rejects.toThrow('more than one field')

  await expect(ask(name)).rejects.toThrow(UNASKED)
})

test('a confirmation ends when the window is hidden', async () => {
  const ask = await confirmed()
  vi.spyOn(document, 'hidden', 'get').mockReturnValue(true)
  document.dispatchEvent(new Event('visibilitychange'))

  await expect(ask(name)).rejects.toThrow(UNASKED)
})

test('leaving a dialog grants nothing', async () => {
  const ask = await surface()
  const answered = ask({ ...name, clicked: true })
  await opened()
  clicks = false
  await press('Cancel')

  await expect(answered).resolves.toBeNull()
  await expect(ask(name)).rejects.toThrow(UNASKED)
})

test('a press in the page that was passed on is good for one question', async () => {
  const ask = await surface()
  clicks = false
  await expect(ask(name)).rejects.toThrow(UNASKED)

  await press('Passed on')
  void ask(name)

  await opened()
})

test('a click the page alone has seen is not enough', async () => {
  const ask = await surface()

  await expect(ask(name)).rejects.toThrow(UNASKED)
})
