import { act } from 'react'
import { afterEach, beforeAll, expect, test, vi } from 'vitest'
import type { Json, WireNode } from '@a-cloud/ui/protocol'
import { cleanup, click, draw } from './testing.dom.tsx'

beforeAll(async () => void (await Promise.all([import('./calendar.tsx'), import('./print.tsx'), import('@/ui/schedule/YearGrid')])))

afterEach(() => {
  cleanup()
  vi.unstubAllGlobals()
})

const entry = (id: string, more: Record<string, Json> = {}) => ({ id, title: `Berth ${id}`, start: '2026-06-17T08:00:00Z', end: '2026-06-17T09:00:00Z', signal: 'teal', ...more })
const calendar = (props: Record<string, Json>, events: string[] = [], children: number[] = []): WireNode => [2, 'Calendar', { label: 'Tides', view: 'day', date: '2026-06-17', timeZone: 'UTC', entries: [entry('a')], ...props }, events, children]

const shown = async (nodes: WireNode[], selector: string) => {
  const view = await draw(nodes)
  await vi.waitFor(async () => {
    await act(async () => undefined)
    if (!document.querySelector(selector)) throw new Error('not drawn yet')
  })
  return view
}

const tell = (target: Element | null, event: Event) => act(async () => void target?.dispatchEvent(event))
const press = (target: Element | null, key: string) => tell(target, new KeyboardEvent('keydown', { key, bubbles: true, cancelable: true }))
const day = (container: HTMLElement, name: string) => container.querySelector(`[data-slot="year"] button[aria-label^="${name}"]`)

test('a year shows how full its days are, opens days and months and turns by keys', async () => {
  const { container, sent } = await shown([calendar({ view: 'year', counts: { '2026-06-17': 2, '2026-06-18': 1 } }, ['day', 'month', 'date'])], '[data-slot="year"]')

  expect(container.querySelectorAll('[data-month]')).toHaveLength(12)
  expect(day(container, 'Wednesday, June 17')?.getAttribute('aria-label')).toMatch(/2 entries$/)
  expect(day(container, 'Thursday, June 18')?.getAttribute('aria-label')).toMatch(/1 entry$/)
  await click(day(container, 'Thursday, June 18'))
  await click(container.querySelector('[data-month="2026-03-01"] button'))
  await press(day(container, 'Wednesday, June 17'), 'ArrowDown')

  expect(sent).toEqual([['day', '2026-06-18'], ['month', '2026-03-01'], ['date', '2026-06-24']])
  expect(document.activeElement).toBe(day(container, 'Wednesday, June 24'))
})

const people: Json = [
  { id: 'me', name: 'You', busy: [] },
  { id: 'mia', name: 'Mia', note: 'Lisbon', busy: [{ start: '2026-06-17T08:00:00Z', end: '2026-06-17T09:00:00Z' }, { start: '2026-06-17T12:00:00Z', end: '2026-06-17T13:00:00Z' }] },
]

test('people side by side have a column each with their entries and the times they are busy', async () => {
  const { container } = await shown([calendar({ sideBySide: true, lanes: people, entries: [entry('a', { lanes: ['me', 'mia'] }), entry('b', { lanes: ['me'] }), entry('fair', { start: '2026-06-17', end: '2026-06-18', allDay: true, lanes: ['mia'] })] })], '[data-occ]')

  expect([...container.querySelectorAll('[role="columnheader"]')].map((head) => head.textContent)).toEqual(['You', 'MiaLisbon'])
  expect(container.querySelectorAll('[data-occ="a"]')).toHaveLength(2)
  expect(container.querySelectorAll('[data-occ="b"]')).toHaveLength(1)
  expect([...container.querySelectorAll('[data-zone="allday"] [data-occ="fair"]')].map((bar) => bar.closest('[role="gridcell"]')?.getAttribute('aria-label'))).toEqual(['Mia, All day'])
  expect(container.querySelectorAll('[data-slot="busy"]')).toHaveLength(1)
})

const menu: Json = [{ id: 'copy', label: 'Duplicate' }, { id: 'remove', label: 'Delete', danger: true }]
const rightClick = () => new MouseEvent('contextmenu', { bubbles: true, cancelable: true, clientX: 40, clientY: 50 })

test('a right click selects an entry and offers what the page says about it', async () => {
  const { container, sent } = await shown([calendar({ menu, selected: 'a' }, ['choose', 'select'])], '[data-occ]')

  await tell(container.querySelector('[data-occ="a"]'), rightClick())
  const found = [...document.querySelectorAll('[role="menuitem"]')]
  expect(found.map((item) => item.textContent)).toEqual(['Duplicate', 'Delete'])
  await click(found[0] ?? null)

  expect(sent.filter(([name]) => name === 'choose')).toEqual([['choose', { id: 'a', item: 'copy' }]])
  expect(document.querySelector('[role="menu"]')).toBeNull()
})

test('a right click beside the entries leaves the menu of the browser alone', async () => {
  const { container } = await shown([calendar({ menu, selected: 'a' }, ['choose', 'select'])], '[data-occ]')
  const event = rightClick()

  await tell(container.querySelector('[role="grid"]'), event)

  expect([event.defaultPrevented, document.querySelector('[role="menu"]')]).toEqual([false, null])
})

test('the entry that gets the keyboard is told, so that a key of the page means that one', async () => {
  const { container, sent } = await shown([calendar({}, ['select'])], '[data-occ]')

  await act(async () => container.querySelector<HTMLElement>('[data-occ="a"]')?.focus())

  expect(sent).toEqual([['select', 'a']])
})

test('a double click edits an entry', async () => {
  const { container, sent } = await shown([calendar({}, ['edit'])], '[data-occ]')

  await tell(container.querySelector('[data-occ="a"]'), new MouseEvent('dblclick', { bubbles: true }))

  expect(sent).toEqual([['edit', 'a']])
})

const sheet = async (props: Record<string, Json>) => {
  const print = vi.fn()
  vi.stubGlobal('print', print)
  const [, type, given, events] = calendar(props)
  const view = await shown([[2, 'Print', { title: 'June 2026' }, ['close'], [3]], [3, type, given, events, []]], '[data-slot="print"]')
  return { ...view, print, paper: document.querySelector('[data-slot="print"]') }
}

test.each([
  ['day', {}, 'Wednesday, June 17'],
  ['week', {}, 'Wed 17'],
  ['month', {}, 'Wed'],
  ['list', { days: 7 }, 'Wednesday, June 17'],
])('a %s goes to paper with its entries and tells when it is done', async (view, more, heading) => {
  const { paper, print, sent } = await sheet({ view, ...more, entries: [entry('a', { detail: 'Pier 4' }), entry('b', { declined: true })] })

  expect(print).toHaveBeenCalledOnce()
  expect(paper?.textContent).toContain('June 2026')
  expect(paper?.textContent).toContain(heading)
  expect(paper?.textContent).toContain('Berth a, Pier 4')
  expect(paper?.textContent).not.toContain('Berth b')
  expect(document.querySelector('[data-occ]')).toBeNull()
  await act(async () => void window.dispatchEvent(new Event('afterprint')))
  expect(sent).toEqual([['close', null]])
})

test('a night on paper has its start on the first day and its end on the second', async () => {
  const { paper } = await sheet({ view: 'week', entries: [entry('a', { start: '2026-06-17T22:00:00Z', end: '2026-06-18T06:00:00Z' })] })

  expect([...(paper?.querySelectorAll('li') ?? [])].map((found) => found.textContent)).toEqual(['10:00 PM Berth a', '– 6:00 AM Berth a'])
})

test('a year goes to paper with twelve months', async () => {
  const { paper } = await sheet({ view: 'year', entries: [], counts: { '2026-06-17': 2 } })

  expect(paper?.querySelectorAll('section')).toHaveLength(12)
  expect([...(paper?.querySelectorAll('.underline') ?? [])].map((found) => found.textContent)).toEqual(['17'])
})

test('a list names each month it goes on into', async () => {
  const at = (id: string, date: string) => entry(id, { start: `${date}T08:00:00Z`, end: `${date}T09:00:00Z` })
  const { container } = await shown([calendar({ view: 'list', days: 60, entries: [entry('a'), at('b', '2026-07-02'), at('c', '2026-07-03'), at('d', '2026-08-01')] })], '[data-occ="d"]')

  expect([...container.querySelectorAll('li.sticky')].map((month) => month.textContent)).toEqual(['July 2026', 'August 2026'])
})

test('a list tells that its end comes into view, once for each length, also while it is empty', async () => {
  const watched: Array<() => void> = []
  vi.stubGlobal('IntersectionObserver', class {
    constructor(seen: (entries: Array<{ isIntersecting: boolean }>) => void) {
      watched.push(() => seen([{ isIntersecting: true }]))
    }
    observe() {}
    disconnect() {}
  })
  const list = (days: number, entries: Json) => calendar({ view: 'list', days, entries }, ['end'])
  const { sent, update } = await shown([list(14, [entry('a')])], '[data-occ="a"]')
  await act(async () => watched.at(-1)?.())
  await act(async () => update(list(28, [])))
  await act(async () => watched.at(-1)?.())

  expect(watched).toHaveLength(2)
  expect(sent).toEqual([['end', null], ['end', null]])
})
