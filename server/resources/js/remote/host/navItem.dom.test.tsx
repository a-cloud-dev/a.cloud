import { act } from 'react'
import { afterEach, beforeEach, expect, test, vi } from 'vitest'
import type { WireNode } from '@a-cloud/ui/protocol'
import { NAV_SLOT, slotTarget } from '@/ui/slot'
import { cleanup, click, draw } from './testing.dom.tsx'

const side = document.createElement('div')

beforeEach(() => {
  document.body.append(side)
  act(() => slotTarget(NAV_SLOT)(side))
})

afterEach(() => {
  act(() => slotTarget(NAV_SLOT)(null))
  cleanup()
  side.remove()
})

const section = (children: WireNode[]): WireNode[] => [[2, 'NavSection', { title: 'Calendars' }, [], children.map(([id]) => id)], ...children]

test('an entry with a colour is a tick that changes at once and is told', async () => {
  const view = await draw(section([[3, 'NavItem', { label: 'Ferries', signal: 'teal', pressed: true }, ['press'], []]]))
  const tick = () => side.querySelector('[role="checkbox"][aria-label="Ferries"]')
  expect(tick()?.getAttribute('aria-checked')).toBe('true')

  await click(tick())

  expect(tick()?.getAttribute('aria-checked')).toBe('false')
  expect(view.sent).toEqual([['press', null]])
})

test('its menu is named after it and tells what was chosen', async () => {
  const view = await draw(section([[3, 'NavItem', { label: 'Ferries', signal: 'teal', pressed: true, menu: [{ id: 'share', label: 'Share' }] }, ['press', 'choose'], []]]))
  const more = side.querySelector<HTMLElement>('button[aria-label="More for Ferries"]')

  await act(async () => void more?.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true })))
  await click(document.querySelector('[role="menuitem"]'))

  expect(view.sent).toEqual([['choose', 'share']])
})

test('a small month stands in the side bar and tells the day pressed', async () => {
  const view = await draw(section([[3, 'MonthPicker', { label: 'Go to a day', value: '2026-06-17' }, ['change'], []]]))
  await vi.waitFor(async () => {
    await act(async () => undefined)
    if (!side.querySelector('[data-slot="month-picker"]')) throw new Error('not drawn yet')
  })

  await click(side.querySelector('button[aria-label*="June 24"]'))

  expect(view.sent).toEqual([['change', '2026-06-24']])
  expect(side.querySelector('[aria-pressed="true"]')?.getAttribute('aria-label')).toContain('June 24')
})
