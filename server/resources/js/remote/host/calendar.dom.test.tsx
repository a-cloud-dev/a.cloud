import { act } from 'react'
import { afterEach, beforeAll, beforeEach, describe, expect, test, vi } from 'vitest'
import type { WireNode } from '@a-cloud/ui/protocol'
import { cleanup, click, draw } from './testing.dom.tsx'

beforeAll(async () => void (await import('./calendar.tsx')))

afterEach(cleanup)

const entries = [{ id: 'a', title: 'Berth', start: '2026-06-17T08:00:00Z', end: '2026-06-17T09:00:00Z', signal: 'teal' }]
const events = ['change', 'open', 'create', 'delete', 'date', 'day']
const calendar = (view: string, listened: readonly string[] = events): WireNode => [2, 'Calendar', { label: 'Tides', view, date: '2026-06-17', timeZone: 'UTC', entries }, [...listened], []]

const shown = async (node: WireNode) => {
  const view = await draw([node])
  await vi.waitFor(async () => {
    await act(async () => undefined)
    if (!view.container.querySelector('[data-occ]')) throw new Error('not drawn yet')
  })
  return view
}

const press = (element: Element | null, key: string, more: KeyboardEventInit = {}) => act(async () => void element?.dispatchEvent(new KeyboardEvent('keydown', { key, bubbles: true, cancelable: true, ...more })))

const entry = (container: HTMLElement) => container.querySelector('[data-occ="a"]')

describe.each(['week', 'month'])('the calendar of a page as a %s', (view) => {
  test('shows its entries, opens one and tells the move, keeping it there until the page answers', async () => {
    const drawn = await shown(calendar(view))

    await press(entry(drawn.container), 'Enter')
    await press(entry(drawn.container), 'ArrowRight', { shiftKey: true })

    expect(drawn.sent).toEqual([
      ['open', 'a'],
      ['change', { id: 'a', start: '2026-06-18T08:00:00.000Z', end: '2026-06-18T09:00:00.000Z', allDay: false, kind: 'move', copy: false }],
    ])
    await press(entry(drawn.container), 'ArrowRight', { shiftKey: true })
    expect(drawn.sent.at(-1)).toEqual(['change', { id: 'a', start: '2026-06-19T08:00:00.000Z', end: '2026-06-19T09:00:00.000Z', allDay: false, kind: 'move', copy: false }])
  })

  test('changes nothing where the page does not listen', async () => {
    const drawn = await shown(calendar(view, ['open']))

    await press(entry(drawn.container), 'ArrowRight', { shiftKey: true })
    await press(entry(drawn.container), 'Delete')

    expect(drawn.sent).toEqual([])
  })
})

test('pressing a day of the month asks to show that day', async () => {
  const drawn = await shown(calendar('month'))

  await click(drawn.container.querySelector('button[aria-label*="June 24"]'))

  expect(drawn.sent).toEqual([['day', '2026-06-24']])
})

test('pressing into a day of the month creates an entry there', async () => {
  const drawn = await shown(calendar('month'))
  const zone = drawn.container.querySelector<HTMLElement>('[data-zone="month"]')
  if (!zone) throw new Error('no weeks')
  Element.prototype.setPointerCapture = () => undefined
  vi.spyOn(Element.prototype, 'getBoundingClientRect').mockReturnValue(new DOMRect(0, 0, 700, 500))
  const fire = (type: string) => act(async () => void zone.dispatchEvent(new PointerEvent(type, { bubbles: true, button: 0, pointerType: 'mouse', clientX: 250, clientY: 1 })))

  await fire('pointerdown')
  await fire('pointerup')

  expect(drawn.sent).toEqual([['create', { start: '2026-06-03', end: '2026-06-04', allDay: true }]])
})

test('an entry held by a finger keeps the page from scrolling, a finger moving on at once does not', async () => {
  const drawn = await shown(calendar('month'))
  Element.prototype.setPointerCapture = () => undefined
  const scrolls = () => entry(drawn.container)?.dispatchEvent(new Event('touchmove', { bubbles: true, cancelable: true }))
  await act(async () => void entry(drawn.container)?.dispatchEvent(new PointerEvent('pointerdown', { bubbles: true, pointerType: 'touch' })))

  expect(scrolls()).toBe(true)
  await act(() => vi.waitFor(() => expect(scrolls()).toBe(false)))
})

describe('the card beside an entry', () => {
  const card = (events: readonly string[]): WireNode[] => [
    [2, 'Calendar', { label: 'Tides', view: 'week', date: '2026-06-17', timeZone: 'UTC', entries }, [...events], [3]],
    [3, 'Empty', { title: 'Berth card' }, [], []],
  ]
  const dialog = () => document.querySelector('[role="dialog"]')

  test('is shown where the entry was opened and tells that it was put away', async () => {
    const view = await draw(card(['open', 'close']))
    await vi.waitFor(async () => {
      await act(async () => undefined)
      if (!view.container.querySelector('[data-occ]')) throw new Error('not drawn yet')
    })
    expect(dialog()).toBeNull()

    await press(entry(view.container), 'Enter')
    await act(() => new Promise<void>((resolve) => setTimeout(resolve, 10)))
    expect(dialog()?.textContent).toContain('Berth card')

    await press(dialog(), 'Escape')
    expect(dialog()).toBeNull()
    expect(view.sent).toEqual([['open', 'a'], ['close', null]])
  })
})

describe('a week on a phone', () => {
  const phone = (query: string) => Object.assign(new EventTarget(), { matches: query.includes('max-width: 767px'), media: query, onchange: null, addListener: () => undefined, removeListener: () => undefined })
  const headers = (container: HTMLElement) => [...container.querySelectorAll('[role="columnheader"]')].map((header) => header.getAttribute('aria-label'))

  beforeEach(() => vi.stubGlobal('matchMedia', phone))
  afterEach(() => vi.unstubAllGlobals())

  test('shows three days of it and steps through the rest', async () => {
    const view = await shown(calendar('week'))
    expect(headers(view.container)).toHaveLength(3)
    expect(headers(view.container)[0]).toContain('June 15')

    await click(view.container.querySelector('button[aria-label="Later days"]'))
    expect(headers(view.container)[0]).toContain('June 18')
    expect(view.sent).toEqual([['date', '2026-06-18']])
  })

  test('steps without the page where it does not listen to the date', async () => {
    const view = await shown(calendar('week', ['open']))

    await click(view.container.querySelector('button[aria-label="Later days"]'))

    expect(headers(view.container)[0]).toContain('June 18')
    expect(view.sent).toEqual([])
  })
})

describe('a page that draws the card itself', () => {
  const page = (props: object, card: boolean): WireNode[] => [
    [2, 'Calendar', { label: 'Tides', view: 'week', date: '2026-06-17', timeZone: 'UTC', entries, ...props }, ['create', 'close'], card ? [3] : []],
    ...(card ? [[3, 'Empty', { title: 'New berth' }, [], []] satisfies WireNode] : []),
  ]
  const settled = () => act(() => new Promise<void>((resolve) => setTimeout(resolve, 10)))
  const dialog = () => document.querySelector('[role="dialog"]')

  test('has it beside the draft without a press, and it goes with the draft', async () => {
    const view = await draw(page({ draft: { title: 'New berth', start: '2026-06-18T10:00:00Z', end: '2026-06-18T11:00:00Z' } }, true))
    await vi.waitFor(async () => {
      await settled()
      if (!view.container.querySelector('[data-draft]') || !dialog()) throw new Error('not drawn yet')
    })
    expect(dialog()?.textContent).toContain('New berth')

    await press(dialog(), 'Escape')
    expect(dialog()).toBeNull()
    expect(view.sent).toEqual([['close', null]])
  })

  test('has it beside the entry it selected', async () => {
    const view = await draw(page({ selected: 'a' }, true))
    await vi.waitFor(async () => {
      await settled()
      if (!dialog()) throw new Error('not drawn yet')
    })
    await press(dialog(), 'Escape')
    await settled()
    expect(document.activeElement).toBe(entry(view.container))
  })
})

test.each(['week', 'list'])('a tick on an entry of a %s is told and opens nothing', async (shown) => {
  const view = await draw([[2, 'Calendar', { label: 'Tides', view: shown, date: '2026-06-17', timeZone: 'UTC', entries: [{ ...entries[0], check: 'open' }] }, ['check', 'open'], []]])
  await vi.waitFor(async () => {
    await act(async () => undefined)
    if (!view.container.querySelector('[data-check]')) throw new Error('not drawn yet')
  })

  await click(view.container.querySelector('[data-check]'))

  expect(view.sent).toEqual([['check', 'a']])
})

test('the space bar ticks an entry and its name says that it is a task', async () => {
  const view = await draw([[2, 'Calendar', { label: 'Tides', view: 'week', date: '2026-06-17', timeZone: 'UTC', entries: [{ ...entries[0], check: 'open' }] }, ['check', 'open'], []]])
  await vi.waitFor(async () => {
    await act(async () => undefined)
    if (!view.container.querySelector('[data-check]')) throw new Error('not drawn yet')
  })
  expect(entry(view.container)?.getAttribute('aria-label')).toContain('Task: Berth')

  await press(entry(view.container), ' ')

  expect(view.sent).toEqual([['check', 'a']])
})

const wheel = (element: Element | null | undefined, { ctrlKey = false, ...init }: WheelEventInit) => {
  const event = Object.assign(new WheelEvent('wheel', { bubbles: true, cancelable: true, ...init }), { ctrlKey })
  return act(async () => void element?.dispatchEvent(event))
}

test('the wheel over a month turns to the next one, over a week it only scrolls', async () => {
  const month = await shown(calendar('month'))
  await wheel(entry(month.container), { deltaY: 100 })
  expect(month.sent).toEqual([['date', '2026-07-17']])
  await cleanup()

  const week = await shown(calendar('week'))
  await wheel(entry(week.container), { deltaY: 100 })
  expect(week.sent).toEqual([])
})

test('the wheel with ctrl makes the hours taller where the page listens', async () => {
  const view = await shown(calendar('week', [...events, 'zoom']))
  const height = () => parseFloat(view.container.querySelector<HTMLElement>('[data-occ="a"]')?.style.height ?? '')
  const before = height()

  await wheel(entry(view.container), { deltaY: -100, ctrlKey: true })

  expect(view.sent).toEqual([['zoom', 60]])
  expect(height()).toBe(before + 12)
})

test('a draft stands beside the entry at the same time, not over it', async () => {
  const [, type, props, listened] = calendar('week')
  const view = await shown([2, type, { ...props, draft: { title: 'New', start: '2026-06-17T08:00:00Z', end: '2026-06-17T09:00:00Z' } }, listened, []])
  const draft = view.container.querySelector<HTMLElement>('[data-draft]')

  expect(entry(view.container)?.getAttribute('style')).toContain('width: calc(50% - 3px)')
  expect(draft?.style.width).toContain(`${100 / 14}`.slice(0, 5))
  expect(view.container.querySelectorAll('[data-occ]')).toHaveLength(1)
})

describe.each([['a list', false, 'list'], ['the month of a phone', true, 'month']])('a task in %s', (_, isPhone, shownAs) => {
  beforeEach(() => vi.stubGlobal('matchMedia', (query: string) => Object.assign(new EventTarget(), { matches: isPhone && query.includes('max-width: 767px'), media: query })))
  afterEach(() => vi.unstubAllGlobals())

  test('is ticked with the space bar and says what it is', async () => {
    const view = await draw([[2, 'Calendar', { label: 'Tides', view: shownAs, date: '2026-06-17', timeZone: 'UTC', entries: [{ ...entries[0], check: 'open' }] }, ['check', 'open'], []]])
    const row = () => view.container.querySelector('button[data-occ="a"]')
    await vi.waitFor(async () => {
      await act(async () => undefined)
      if (!row()) throw new Error('not drawn yet')
    })
    expect(row()?.querySelector('.sr-only')?.textContent).toBe('Task: Berth')

    const down = new KeyboardEvent('keydown', { key: ' ', bubbles: true, cancelable: true })
    await act(async () => void row()?.dispatchEvent(down))

    expect(down.defaultPrevented).toBe(true)
    expect(view.sent).toEqual([['check', 'a']])
  })
})

const scrolled = (element: Element, scrollTop: number) => Object.defineProperties(element, { scrollHeight: { value: 500, configurable: true }, clientHeight: { value: 200, configurable: true }, scrollTop: { value: scrollTop, configurable: true } })

test('the wheel turns no month while what is around it can still scroll that way, nor beside the month', async () => {
  const view = await shown(calendar('month'))
  view.container.style.overflowY = 'auto'
  scrolled(view.container, 100)
  await wheel(entry(view.container), { deltaY: 100 })
  await wheel(view.container.querySelector('[data-slot="calendar"]'), { deltaY: 100 })
  expect(view.sent).toEqual([])
})
