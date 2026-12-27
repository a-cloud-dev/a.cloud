import { act } from 'react'
import { afterEach, beforeAll, expect, test } from 'vitest'
import type { Json, WireNode } from '@a-cloud/ui/protocol'
import { cleanup, draw } from './testing.dom.tsx'

beforeAll(async () => void (await import('@/ui/rowKeys')))

afterEach(cleanup)

const row = (id: number, title: string, more: Record<string, Json> = {}, events = ['press', 'action']): WireNode => [id, 'ListItem', { title, ...more }, events, []]
const list = (rows: number[], more: Record<string, Json> = {}, events: string[] = []): WireNode => [2, 'List', { label: 'Berths', ...more }, events, rows]
const three = [list([3, 4, 5]), row(3, 'North'), row(4, 'East', { actions: [{ id: 'drop', icon: 'trash', label: 'Remove East' }] }), row(5, 'South')]

const named = (name: string) => [...document.querySelectorAll<HTMLElement>('[data-row-stop], li')].find((each) => each.matches('[data-row-stop], [tabindex]') && each.textContent?.includes(name))
const stops = () => [...document.querySelectorAll<HTMLElement>('[data-row-stop], li[tabindex]')].filter((each) => each.tabIndex === 0).map((each) => each.textContent)
const at = () => document.activeElement?.textContent
const focus = (target: HTMLElement | null | undefined) => act(async () => target?.focus())
const press = async (key: string, more: KeyboardEventInit = {}) => {
  const event = new KeyboardEvent('keydown', { key, bubbles: true, cancelable: true, ...more })
  await act(async () => void document.activeElement?.dispatchEvent(event))
  return event.defaultPrevented
}

test('a list is one stop of Tab, and the arrows, Home and End lead through its rows', async () => {
  await draw(three)
  expect(stops()).toEqual(['North'])

  await focus(named('North'))
  const path = []
  for (const key of ['ArrowDown', 'ArrowDown', 'ArrowDown', 'ArrowUp', 'Home', 'End']) {
    await press(key)
    path.push(at())
  }
  expect(path).toEqual(['East', 'South', 'South', 'East', 'North', 'South'])
  expect(stops()).toEqual(['South'])
})

test('the buttons inside the rows keep their place in the order of Tab and their own keys', async () => {
  await draw(three)
  const remove = document.querySelector<HTMLElement>('[aria-label="Remove East"]')
  expect(remove?.tabIndex).toBe(0)

  await focus(remove)
  expect(await press('ArrowDown')).toBe(false)
  expect(document.activeElement).toBe(remove)
  expect(stops()).toEqual(['East'])
})

test('Tab comes in at the selected row, and a row that goes leaves the list a stop', async () => {
  const { update } = await draw([list([3, 4, 5]), row(3, 'North'), row(4, 'East', { selected: true }), row(5, 'South')])
  expect(stops()).toEqual(['East'])

  update(list([3, 5]))
  await act(async () => undefined)
  expect(stops()).toEqual(['North'])
})

test('Shift with an arrow still moves a row, the arrow alone goes to its neighbour', async () => {
  const { sent } = await draw([list([3, 4], { id: 'a' }, ['move']), row(3, 'North', { id: 'n' }, []), row(4, 'East', { id: 'e' }, [])])
  await focus(named('North'))
  await press('ArrowDown', { shiftKey: true })
  expect(sent).toEqual([['move', { items: ['n'], list: 'a', before: null }]])

  await focus(named('North'))
  await press('ArrowUp')
  expect(document.activeElement).toBe(named('East'))
})
