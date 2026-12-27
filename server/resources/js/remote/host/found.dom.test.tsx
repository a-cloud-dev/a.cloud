import { act } from 'react'
import { afterEach, beforeEach, expect, test, vi } from 'vitest'
import type { Json } from '@a-cloud/ui/protocol'
import { BAR_SLOT, slotTarget } from '@/ui/slot'
import { cleanup, click, draw, typeIn } from './testing.dom.tsx'

vi.mock('@inertiajs/react', async (original) => ({ ...(await original<typeof import('@inertiajs/react')>()), Head: () => null }))

beforeEach(() => act(() => slotTarget(BAR_SLOT)(document.body.appendChild(document.createElement('div')))))

afterEach(() => {
  cleanup()
  act(() => slotTarget(BAR_SLOT)(null))
  document.body.replaceChildren()
})

const hits: Json = [{ id: 'hit:1', label: 'Lunch', note: 'Friday, with Ben', icon: 'calendar', signal: 'green' }]
const commands: Json = [{ id: 'week', label: 'Week' }, { id: 'tasks', label: 'Tasks' }]
const search = (more: Record<string, Json> = {}) => draw([], {}, { title: 'Tides', search: { placeholder: 'Search', commands, hits, ...more } }, [], ['search', 'searchchange', 'command'])
const field = () => document.querySelector('[role="combobox"]')
const offered = () => [...document.querySelectorAll('[role="option"]')].map((option) => option.textContent)
const press = (key: string) => act(async () => void field()?.dispatchEvent(new KeyboardEvent('keydown', { key, bubbles: true, cancelable: true })))

test('the search shows what the page found, also when the words are not in its name', async () => {
  const { sent } = await search()
  await typeIn(field(), 'ben fri')

  expect(offered()[0]).toBe('LunchFriday, with Ben')
  expect(offered()).toHaveLength(2)
  await press('ArrowDown')
  await click(document.querySelector('[role="option"]'))
  expect(sent).toContainEqual(['command', 'hit:1'])
})

test('commands still have to fit the words and stand below what was found', async () => {
  await search()
  await typeIn(field(), 'task')
  expect(offered().slice(0, 2)).toEqual(['LunchFriday, with Ben', 'Tasks'])
})

test('without words nothing counts as found', async () => {
  await search()
  await press('ArrowDown')
  expect(offered()).toEqual(['Week', 'Tasks'])
})
