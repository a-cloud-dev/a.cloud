import { act } from 'react'
import { afterEach, beforeAll, describe, expect, test, vi } from 'vitest'
import type { WireNode } from '@a-cloud/ui/protocol'
import { cleanup, click, draw } from './testing.dom.tsx'

const DAY = 28

beforeAll(async () => {
  Object.defineProperty(HTMLElement.prototype, 'clientWidth', { configurable: true, get: () => 1000 })
  Object.defineProperty(HTMLElement.prototype, 'clientHeight', { configurable: true, get: () => 600 })
  Object.defineProperty(Element.prototype, 'setPointerCapture', { configurable: true, value: () => {} })
  vi.useFakeTimers({ toFake: ['Date'] })
  vi.setSystemTime(new Date('2026-03-10T12:00:00'))
  await import('./timeline.tsx')
})

afterEach(() => cleanup())

const rows = [
  { id: 'E1', title: 'Harbour', start: '2026-03-02', end: '2026-03-20', progress: 0.5, signal: 'violet' },
  { id: 'H4', parent: 'E1', title: 'Arrivals', start: '2026-03-04', end: '2026-03-06' },
  { id: 'H5', parent: 'E1', title: 'Berths' },
]

const timeline = async (extra: object = {}, events = ['move', 'open', 'link']) => {
  const wire: WireNode = [2, 'Timeline', { label: 'Roadmap', column: 'Issue', scale: 'week', rows, ...extra }, events, []]
  const drawn = await draw([wire])
  await act(() => new Promise((resolve) => setTimeout(resolve, 0)))
  return drawn
}

const bar = (id: string) => document.querySelector(`[data-bar="${id}"]`)
const press = (target: Element | null, key: string, extra: object = {}) => act(async () => void target?.dispatchEvent(new KeyboardEvent('keydown', { key, bubbles: true, ...extra })))
const pointer = (target: Element | null, type: string, clientX: number, clientY = 0, pointerType = 'mouse') =>
  act(async () => void target?.dispatchEvent(new PointerEvent(type, { bubbles: true, button: 0, buttons: 1, pointerId: 1, clientX, clientY, pointerType })))
const drag = async (target: Element | null, by: number, down = 0, pointerType = 'mouse') => {
  await pointer(target, 'pointerdown', 100, 0, pointerType)
  await pointer(target, 'pointermove', 100 + by, down, pointerType)
  await pointer(target, 'pointerup', 100 + by, down, pointerType)
}
const button = (name: string) => document.querySelector(`button[aria-label="${name}"]`)
const title = (name: string) => [...document.querySelectorAll('[role="rowheader"] button[data-focus]')].find((each) => each.textContent === name) ?? null

describe('a timeline of a page', () => {
  test('a thousand rows draw only those in view', async () => {
    const many = Array.from({ length: 1000 }, (_, at) => ({ id: `${at}`, title: `Issue ${at}`, start: '2026-03-02', end: '2026-03-09' }))
    const { container } = await timeline({ rows: many })

    expect(container.querySelectorAll('[data-row]').length).toBeLessThan(40)
    expect(container.querySelector('[role="treegrid"]')?.getAttribute('aria-rowcount')).toBe('1000')
  })

  test('rows fold and unfold', async () => {
    await timeline()

    await click(button('Fold Harbour'))
    expect(bar('H4')).toBeNull()
    await click(button('Unfold Harbour'))
    expect(bar('H4')).not.toBeNull()
  })

  test('a bar says its days and how far it is, and today and releases are marked', async () => {
    const { container } = await timeline({ markers: [{ date: '2026-03-31', label: '1.0' }] })

    expect(bar('E1')?.getAttribute('aria-label')).toBe('Harbour, Mar 2 – Mar 20, 50%')
    expect(container.querySelector('[data-today]')).not.toBeNull()
    expect(container.querySelector('[data-marker]')?.textContent).toBe('1.0')
  })

  test('a bar is dragged by whole days, and its ends change the length', async () => {
    const { sent } = await timeline()

    await drag(bar('H4'), 3 * DAY + 5)
    await drag(bar('H4')?.querySelector('[data-edge="end"]') ?? null, 2 * DAY)
    await drag(bar('H4')?.querySelector('[data-edge="start"]') ?? null, -DAY)

    expect(sent.filter(([name]) => name === 'move').map(([, detail]) => detail)).toEqual([
      { id: 'H4', start: '2026-03-07', end: '2026-03-09' },
      { id: 'H4', start: '2026-03-07', end: '2026-03-11' },
      { id: 'H4', start: '2026-03-06', end: '2026-03-11' },
    ])
  })

  test('while a bar is moved its first and last day stand beside it', async () => {
    const { container } = await timeline()

    await press(bar('H4'), 'ArrowRight')

    expect([...container.querySelectorAll('[data-day]')].map((day) => day.textContent)).toEqual(['Mar 5', 'Mar 7'])
    await press(bar('H4'), 'Escape')
    expect(container.querySelector('[data-day]')).toBeNull()
  })

  test('a press without a drag opens the row', async () => {
    const { sent } = await timeline()

    await drag(bar('H4'), 2)

    expect(sent).toEqual([['open', 'H4']])
  })

  test('the keys move a bar and its ends, Enter keeps it and Escape takes it back', async () => {
    const { sent } = await timeline()

    await press(bar('H4'), 'ArrowRight')
    await press(bar('H4'), 'ArrowRight', { shiftKey: true })
    expect(sent).toEqual([])
    await press(bar('H4'), 'Enter')
    await press(bar('E1'), 'PageDown')
    await press(bar('E1'), 'Escape')
    await press(bar('E1'), 'ArrowLeft', { altKey: true })
    await press(bar('E1'), 'Enter')

    expect(sent).toEqual([
      ['move', { id: 'H4', start: '2026-03-05', end: '2026-03-08' }],
      ['move', { id: 'E1', start: '2026-03-01', end: '2026-03-20' }],
    ])
  })

  test('a finger moves a bar only after it was picked, so that swiping over it scrolls', async () => {
    const { sent } = await timeline()

    await drag(bar('H4'), 3 * DAY, 0, 'touch')
    await drag(button('Draw a bar for Berths'), 4 * DAY, 0, 'touch')
    expect(sent).toEqual([])
    await act(async () => void bar('H4')?.dispatchEvent(new MouseEvent('click', { bubbles: true, detail: 1 })))
    await drag(bar('H4'), 3 * DAY, 0, 'touch')

    expect(sent).toEqual([['move', { id: 'H4', start: '2026-03-07', end: '2026-03-09' }]])
  })

  test('a bar far outside the view has a button that leads to it', async () => {
    await timeline({ rows: [...rows, { id: 'H9', title: 'Later', start: '2026-09-01', end: '2026-09-04' }] })

    expect(button('Scroll to Later')).not.toBeNull()
    expect(button('Scroll to Harbour')).toBeNull()
  })

  test('a row without days gets a bar by drawing one', async () => {
    const { sent } = await timeline()

    await drag(button('Draw a bar for Berths'), 4 * DAY)

    expect(sent).toEqual([['move', { id: 'H5', start: '2026-02-19', end: '2026-02-23' }]])
  })

  test('a row without days gets a bar with the keys, a week from today', async () => {
    const { sent } = await timeline()

    await press(button('Draw a bar for Berths'), 'Enter')
    await press(bar('H5'), 'Enter')

    expect(sent).toEqual([['move', { id: 'H5', start: '2026-03-10', end: '2026-03-16' }]])
  })

  test('rows are linked by dragging from one end and with the keys', async () => {
    const { sent } = await timeline()

    await drag(bar('E1')?.querySelector('[data-edge="link"]') ?? null, 0, 40)
    await press(bar('H4'), 'l')
    await press(bar('H4'), 'ArrowUp')
    await press(bar('H4'), 'Enter')

    expect(sent).toEqual([
      ['link', { from: 'E1', to: 'H4' }],
      ['link', { from: 'H4', to: 'E1' }],
    ])
  })

  test('a dependency that cannot hold is drawn as a warning', async () => {
    const { container } = await timeline({ links: [{ source: 'E1', target: 'H4' }] })

    expect(container.querySelector('[data-link="E1-H4"]')?.getAttribute('data-late')).toBe('true')
  })

  test('nothing can be moved where the page does not listen', async () => {
    await timeline({}, ['open'])

    expect(bar('H4')?.querySelector('[data-edge]')).toBeNull()
    expect(button('Draw a bar for Berths')).toBeNull()
  })

  test('says so when there are no rows', async () => {
    const { container } = await timeline({ rows: [], empty: 'No epics yet' })

    expect(container.textContent).toContain('No epics yet')
  })

  test('a dependency is removed with the keys and the button on its line', async () => {
    const { sent } = await timeline({ links: [{ source: 'E1', target: 'H4' }] }, ['unlink'])

    await press(bar('H4'), 'Delete')
    await press(button('Remove: Harbour before Arrivals'), 'Escape')
    expect(button('Remove: Harbour before Arrivals')).toBeNull()
    await press(bar('H4'), 'Delete')
    await click(button('Remove: Harbour before Arrivals'))

    expect(sent).toEqual([['unlink', { from: 'E1', to: 'H4' }]])
  })

  test('a press on a line picks it, and Delete removes it', async () => {
    const { sent, container } = await timeline({ links: [{ source: 'H4', target: 'H9' }], rows: [...rows, { id: 'H9', title: 'Later', start: '2026-03-12', end: '2026-03-13' }] }, ['unlink'])
    const [, x, y] = /M([\d.]+),([\d.]+)/.exec(container.querySelector('[data-link="H4-H9"] path')?.getAttribute('d') ?? '') ?? []

    await pointer(container.querySelector('[data-slot="timeline-body"]'), 'pointerdown', 288 + Number(x) + 4, Number(y))
    await press(button('Remove: Arrivals before Later'), 'Delete')

    expect(sent).toEqual([['unlink', { from: 'H4', to: 'H9' }]])
  })

  test('the keys move a row among its neighbours, into another and out', async () => {
    const { sent } = await timeline({}, ['reorder'])

    await press(title('Berths'), 'ArrowUp', { altKey: true })
    expect([...document.querySelectorAll('[data-row]')].map((row) => row.getAttribute('data-row'))).toEqual(['E1', 'H5', 'H4'])
    await press(title('Berths'), 'ArrowLeft', { altKey: true })

    expect(sent).toEqual([
      ['reorder', { id: 'H5', parent: 'E1', before: 'H4' }],
      ['reorder', { id: 'H5', parent: null, before: null }],
    ])
  })

  test('a row is dragged by its name to another place', async () => {
    const { sent, container } = await timeline({}, ['reorder', 'open'])
    const body = container.querySelector('[data-slot="timeline-body"]')

    await pointer(title('Berths'), 'pointerdown', 40, 90)
    await pointer(body, 'pointermove', 40, 40)
    await pointer(body, 'pointerup', 40, 40)

    expect(sent).toEqual([['reorder', { id: 'H5', parent: 'E1', before: 'H4' }]])
  })

  test('the scale is chosen where the page listens', async () => {
    const { sent, container } = await timeline({}, ['scale'])

    await click(container.querySelector('[aria-label="Months"]'))

    expect(sent).toEqual([['scale', 'month']])
  })

  test('releases stand in a line of their own under the dates', async () => {
    const { container } = await timeline({ markers: [{ date: '2026-03-31', label: '1.0' }] })

    expect(container.querySelector('[data-slot="timeline-markers"] [data-marker]')?.textContent).toBe('1.0')
  })
})
