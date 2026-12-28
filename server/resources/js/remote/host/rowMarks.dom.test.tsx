import { act } from 'react'
import { afterEach, expect, test } from 'vitest'
import type { WireNode } from '@a-cloud/ui/protocol'
import { cleanup, click, draw, typeIn } from './testing.dom.tsx'

afterEach(cleanup)

const STATES = [
  { value: 'open', label: 'Open' },
  { value: 'done', label: 'Done' },
]
const trailing = [{ key: 'points', text: '3', edit: true }, { key: 'state', value: 'open' }, { key: 'due', day: null }]
const list = (events: string[], props = {}): WireNode[] => [
  [2, 'List', { id: 'backlog', label: 'Backlog', choices: [{ key: 'points', title: 'Points' }, { key: 'state', title: 'Status', choices: STATES }, { key: 'due', title: 'Due' }], ...props }, events, [3]],
  [3, 'ListItem', { id: 'a', title: 'Berth', trailing }, ['press'], []],
]

const labels = () => [...document.querySelectorAll('[data-row-mark] button')].map((button) => button.getAttribute('aria-label'))

test('a mark is chosen from what the list offers, and the row is told with its key', async () => {
  const { sent } = await draw(list(['edit']))
  expect(labels()).toEqual(['Status: Open, change', 'Due: empty, change'])

  const opener = document.querySelector<HTMLButtonElement>('[data-row-mark="state"] button')
  await act(async () => void opener?.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true, cancelable: true })))
  const done = [...document.querySelectorAll('[role="menuitemcheckbox"]')].find((entry) => entry.textContent === 'Done')
  if (!done) throw new Error('nothing to choose')
  await click(done)

  expect(sent).toEqual([['edit', { item: 'a', key: 'state', text: 'done' }]])
  expect(labels()[0]).toBe('Status: Done, change')
})

test('a typed mark is told when it is left', async () => {
  const { sent } = await draw(list(['edit']))
  const field = document.querySelector<HTMLInputElement>('input[aria-label="Points, Berth"]')
  if (!field) throw new Error('no field')
  await act(async () => field.focus())
  await typeIn(field, '8')
  await act(async () => field.blur())
  expect(sent).toEqual([['edit', { item: 'a', key: 'points', text: '8' }]])
})

test.each([
  ['a list that does not listen', list([])],
  ['a list of tiles', list(['edit'], { tiles: true })],
])('%s only shows them', async (_, wires) => {
  await draw(wires)
  expect(document.querySelectorAll('[data-row-mark], input')).toHaveLength(0)
  expect(document.body.textContent).toContain('Open')
})
