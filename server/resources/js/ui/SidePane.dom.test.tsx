import { act, createElement, useState } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, expect, test, vi } from 'vitest'
import { later } from '@/ui/timers'
import { handOverOpener, rememberOpener } from './dom/returnFocus'
import { SidePane, useSidePane } from './SidePane'

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const WIDTHS = { default: 400, min: 320, max: 720 }
let stop = () => {}

afterEach(() => {
  stop()
  stop = () => {}
  document.body.replaceChildren()
  localStorage.clear()
  vi.restoreAllMocks()
  vi.unstubAllGlobals()
})

function Panel({ close, takes, asked }: { close: (() => void) | undefined; takes: boolean; asked: boolean }) {
  const pane = useSidePane(WIDTHS, close !== undefined)
  return (
    <>
      {pane.anchor}
      {pane.known ? (
        <SidePane pane={pane} storageKey="test" label="Details" onClose={close} takesFocus={asked}>
          <button type="button" autoFocus={takes}>Inside</button>
        </SidePane>
      ) : null}
    </>
  )
}

function Row({ column, closable, takes, asked, closed }: { column: boolean; closable: boolean; takes: boolean; asked: boolean; closed: () => void }) {
  const [open, setOpen] = useState(false)
  const close = () => {
    closed()
    setOpen(false)
  }
  return (
    <div>
      {column ? <section data-beside /> : null}
      <main>
        <button type="button" onClick={() => setOpen(true)}>Open</button>
      </main>
      {open ? <Panel close={closable ? close : undefined} takes={takes} asked={asked} /> : null}
    </div>
  )
}

const settle = () => act(() => new Promise<void>((resolve) => later(resolve, 20)))

async function opened(row: number, { column = false, closable = true, focused = true, takes = false, asked = false } = {}) {
  vi.spyOn(HTMLElement.prototype, 'clientWidth', 'get').mockReturnValue(row)
  vi.spyOn(HTMLElement.prototype, 'offsetWidth', 'get').mockImplementation(function (this: HTMLElement) {
    return this.hasAttribute('data-beside') ? 300 : 0
  })
  const closed = vi.fn()
  const root = createRoot(document.body.appendChild(document.createElement('div')))
  await act(async () => root.render(createElement(Row, { column, closable, takes, asked, closed })))
  stop = () => act(() => root.unmount())
  const opener = document.querySelector('main button')
  if (!(opener instanceof HTMLButtonElement)) throw new Error('no opener')
  if (focused) opener.focus()
  await act(async () => opener.click())
  await settle()
  return { closed, opener }
}

const covering = () => document.querySelector('[role="dialog"]')
const beside = () => document.querySelector<HTMLElement>('aside[aria-label="Details"]')

test.each([
  [956, false, false],
  [956, true, true],
  [1140, true, false],
  [799, false, true],
  [800, false, false],
])('a row of %s with a column (%s) covers the content with the panel: %s', async (row, column, covers) => {
  await opened(row, { column })

  expect([covering() !== null, beside() !== null]).toEqual([covers, !covers])
})

test('a panel beside the content leaves it 480 wide', async () => {
  localStorage.setItem('acloud.pane.test', '700')
  await opened(956)

  expect(beside()?.style.width).toBe('476px')
})

test('a covering panel closes with Escape and gives the focus back', async () => {
  const { closed, opener } = await opened(700)
  expect(covering()?.contains(document.activeElement)).toBe(true)

  await act(async () => void document.activeElement?.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true })))
  await settle()

  expect(closed).toHaveBeenCalledOnce()
  expect(covering()).toBeNull()
  expect(document.activeElement).toBe(opener)
})

test('a panel beside the content gives the focus back to where it came from', async () => {
  const { opener } = await opened(956)
  const inside = beside()?.querySelector<HTMLElement>('button')
  await act(async () => inside?.focus())
  await act(async () => void inside?.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true })))
  expect(beside()).toBeNull()
  expect(document.activeElement).toBe(opener)
})

test('a panel opened from a card that is gone gives the focus back to what opened the card', async () => {
  const card = document.createElement('div')
  const button = document.createElement('button')
  card.append(button)
  document.body.append(card)
  const { opener } = await opened(956)
  rememberOpener(card, opener)
  const inside = beside()?.querySelector<HTMLElement>('button')
  button.focus()
  await act(async () => inside?.focus())
  card.remove()
  await act(async () => void inside?.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true })))

  expect(document.activeElement).toBe(opener)
})

test.each([false, true])('a panel that took the place of a card is told by the closing card where the focus belongs (it takes the focus by itself: %s)', async (takes) => {
  const card = document.createElement('div')
  const { opener } = await opened(956, { focused: false, takes })
  rememberOpener(card, opener)
  const inside = beside()?.querySelector<HTMLElement>('button')
  await act(async () => inside?.focus())
  handOverOpener(card)
  await act(async () => void inside?.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true })))

  expect(document.activeElement).toBe(opener)
})

test('a panel nobody can close stays beside the content', async () => {
  await opened(700, { closable: false })

  expect([covering(), beside() !== null]).toEqual([null, true])
})

const pressing = (isActive: boolean) => vi.stubGlobal('navigator', { userActivation: { isActive } })
const tell = (event: Event) => document.dispatchEvent(event)

test('a panel that a person opens takes the focus and gives it back', async () => {
  pressing(true)
  tell(new Event('pointerdown'))
  const { opener } = await opened(956, { asked: true })
  expect(document.activeElement).toBe(beside())

  await act(async () => void beside()?.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true })))
  expect(document.activeElement).toBe(opener)
})

test('a field of the panel that wants the focus keeps it', async () => {
  pressing(true)
  await opened(956, { asked: true, takes: true })
  expect(document.activeElement?.textContent).toBe('Inside')
})

test.each([
  ['opens by itself', false, 'pointerdown', undefined, true],
  ['opens while somebody goes through rows by arrows', true, 'keydown', 'ArrowDown', true],
  ['follows a selection', true, 'pointerdown', undefined, false],
])('a panel that %s leaves the focus where it is', async (_name, isPressing, type, key, asked) => {
  pressing(isPressing)
  const { opener } = await opened(956, { asked: false })
  expect(document.activeElement).toBe(opener)
  stop()
  document.body.replaceChildren()
  tell(key === undefined ? new Event(type) : new KeyboardEvent(type, { key }))
  const again = await opened(956, { asked })
  expect(document.activeElement).toBe(again.opener)
})
