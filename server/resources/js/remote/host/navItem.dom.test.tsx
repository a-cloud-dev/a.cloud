import { act } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, beforeEach, describe, expect, test, vi } from 'vitest'
import type { WireNode } from '@a-cloud/ui/protocol'
import { useBarPart } from '@/ui/appBar'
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

test('a problem is a sign that says what is wrong and offers what to do', async () => {
  const problem = { text: 'The address does not answer', action: 'Try again' }
  const view = await draw(section([[3, 'NavItem', { label: 'Ferries', signal: 'teal', pressed: true, problem }, ['press', 'problem'], []]]))

  await click(side.querySelector('button[aria-label="Problem with Ferries: The address does not answer"]'))
  const told = document.querySelector('[role="dialog"]')
  expect(told?.textContent).toContain('The address does not answer')
  await click(told?.querySelector('button') ?? null)

  expect(view.sent).toEqual([['problem', null]])
  expect(document.querySelector('[role="dialog"]')).toBeNull()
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

describe('in the narrow side bar', () => {
  const narrow = (children: WireNode[]) => draw(section(children))
  function Strip() {
    useBarPart('strip', true)
    return null
  }
  let leave = () => {}
  beforeEach(async () => {
    const root = createRoot(document.createElement('div'))
    await act(async () => root.render(<Strip />))
    leave = () => act(() => root.unmount())
  })
  afterEach(() => leave())

  test('a colour is a tick with its name as a tooltip, and its menu and problem stay in reach', async () => {
    const view = await narrow([[3, 'NavItem', { label: 'Ferries', signal: 'teal', pressed: true, problem: { text: 'gone' }, menu: [{ id: 'share', label: 'Share' }] }, ['press', 'choose', 'problem'], []]])
    expect(side.textContent).toBe('')
    expect(side.querySelector('button[aria-label="Problem with Ferries: gone"]')).not.toBeNull()

    await click(side.querySelector('[role="checkbox"][aria-label="Ferries"]'))
    await act(async () => void side.querySelector('button[aria-label="More for Ferries"]')?.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true })))
    await click(document.querySelector('[role="menuitem"]'))

    expect(view.sent).toEqual([['press', null], ['choose', 'share']])
  })

  test('a link keeps its word and its menu', async () => {
    await narrow([[3, 'NavItem', { label: 'Harbour', to: '/harbour', menu: [{ id: 'share', label: 'Share' }] }, ['choose'], []]])
    expect(side.querySelector('a')?.textContent).toBe('Harbour')
    expect(side.querySelector('button[aria-label="More for Harbour"]')).not.toBeNull()
  })

  test('there is no small month', async () => {
    await narrow([[3, 'MonthPicker', { label: 'Go to a day', value: '2026-06-17' }, ['change'], []]])
    await act(async () => undefined)
    expect(side.querySelector('section')?.childElementCount).toBe(0)
  })
})
