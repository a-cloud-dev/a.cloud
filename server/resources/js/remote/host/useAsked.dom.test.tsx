import { act } from 'react'
import { afterEach, beforeAll, describe, expect, test, vi } from 'vitest'
import type { WireNode } from '@a-cloud/ui/protocol'
import { cleanup, click, draw } from './testing.dom.tsx'

beforeAll(async () => void (await import('./calendar.tsx')))

afterEach(cleanup)

const entries = [{ id: 'a', title: 'Berth', start: '2026-06-17T08:00:00Z', end: '2026-06-17T09:00:00Z', signal: 'teal' }]
const press = (element: Element | null, key: string) => act(async () => void element?.dispatchEvent(new KeyboardEvent('keydown', { key, bubbles: true, cancelable: true })))

const entry = (container: HTMLElement) => container.querySelector('[data-occ="a"]')

describe('a card nobody asked for', () => {
  const card = (props: object): WireNode[] => [
    [2, 'Calendar', { label: 'Tides', view: 'week', date: '2026-06-17', timeZone: 'UTC', entries, ...props }, ['open', 'close'], [3]],
    [3, 'Empty', { title: 'Berth card' }, [], []],
  ]
  const settled = () => act(() => new Promise<void>((resolve) => setTimeout(resolve, 20)))
  const dialog = () => document.querySelector('[role="dialog"]')
  const drawn = async (wires: WireNode[]) => {
    const view = await draw(wires)
    await vi.waitFor(async () => {
      await settled()
      if (!document.querySelector('[data-occ]')) throw new Error('not drawn yet')
    })
    return view
  }
  const onPhone = () => vi.stubGlobal('matchMedia', (query: string) => Object.assign(new EventTarget(), { matches: query.includes('max-width: 767px'), media: query }))
  afterEach(() => vi.unstubAllGlobals())

  test('does not cover the page of a phone, and the page is told', async () => {
    onPhone()
    const view = await drawn(card({ selected: 'a' }))

    expect(dialog()).toBeNull()
    expect(view.sent).toEqual([['close', null]])
  })

  test('is shown on a phone when the address asked for it, and after a press', async () => {
    onPhone()
    await drawn(card({ selected: 'a', linked: true }))
    expect(dialog()?.textContent).toContain('Berth card')
    await cleanup()

    const view = await drawn(card({}))
    await click(entry(view.container))
    await press(entry(view.container), 'Enter')
    await settled()
    expect(dialog()?.textContent).toContain('Berth card')
  })

  test.each([[false], [true]])('stays closed after Escape however often the page draws it, until the next press (linked %s)', async (linked) => {
    const view = await drawn(card({ selected: 'a', linked }))
    expect(dialog()).not.toBeNull()
    await press(dialog(), 'Escape')
    expect(dialog()).toBeNull()

    const [calendarNode, content] = card({ linked })
    if (!calendarNode || !content) throw new Error('no wires')
    view.update([2, 'Calendar', calendarNode[2], calendarNode[3], []])
    await settled()
    view.update(...card({ selected: 'a', linked }))
    await settled()
    expect(dialog()).toBeNull()
    expect(view.sent).toEqual([['close', null], ['close', null]])

    await press(entry(view.container), 'Enter')
    await settled()
    expect(dialog()?.textContent).toContain('Berth card')
  })
})
