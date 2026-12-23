import { act } from 'react'
import { afterEach, describe, expect, test, vi } from 'vitest'
import type { WireNode } from '@a-cloud/ui/protocol'
import { cleanup, click, draw } from './testing.dom.tsx'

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
