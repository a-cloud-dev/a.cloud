import { act, createElement, useState } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, expect, test, vi } from 'vitest'
import { later } from '@/ui/timers'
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
})

function Panel({ close }: { close: (() => void) | undefined }) {
  const pane = useSidePane(WIDTHS, close !== undefined)
  return (
    <>
      {pane.anchor}
      {pane.known ? (
        <SidePane pane={pane} storageKey="test" label="Details" onClose={close}>
          <button type="button">Inside</button>
        </SidePane>
      ) : null}
    </>
  )
}

function Row({ column, closable, closed }: { column: boolean; closable: boolean; closed: () => void }) {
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
      {open ? <Panel close={closable ? close : undefined} /> : null}
    </div>
  )
}

const settle = () => act(() => new Promise<void>((resolve) => later(resolve, 20)))

async function opened(row: number, { column = false, closable = true } = {}) {
  vi.spyOn(HTMLElement.prototype, 'clientWidth', 'get').mockReturnValue(row)
  vi.spyOn(HTMLElement.prototype, 'offsetWidth', 'get').mockImplementation(function (this: HTMLElement) {
    return this.hasAttribute('data-beside') ? 300 : 0
  })
  const closed = vi.fn()
  const root = createRoot(document.body.appendChild(document.createElement('div')))
  await act(async () => root.render(createElement(Row, { column, closable, closed })))
  stop = () => act(() => root.unmount())
  const opener = document.querySelector('main button')
  if (!(opener instanceof HTMLButtonElement)) throw new Error('no opener')
  opener.focus()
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

test('a panel nobody can close stays beside the content', async () => {
  await opened(700, { closable: false })

  expect([covering(), beside() !== null]).toEqual([null, true])
})
