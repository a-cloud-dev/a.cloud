import { act, useState } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, expect, test } from 'vitest'
import { ScheduleGrid, type ScheduleEntry } from './ScheduleGrid'

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const stops: (() => void)[] = []

afterEach(() => stops.splice(0).forEach((stop) => stop()))

const entry = (key: string, start: string, end: string): ScheduleEntry => ({ key, title: key, start, end, allDay: false, color: 'blue', state: 'firm', editable: true })

const plan = [entry('a', '2026-06-17T08:00:00Z', '2026-06-17T09:00:00Z'), entry('b', '2026-06-18T08:00:00Z', '2026-06-18T09:00:00Z')]

function Week() {
  const [entries, setEntries] = useState(plan)
  const [selected, setSelected] = useState<string | null>(null)
  return <ScheduleGrid view="week" date="2026-06-17" timeZone="Europe/Berlin" entries={entries} selectedKey={selected} onSelect={setSelected} onChange={(key, span) => setEntries((all) => all.map((each) => (each.key === key ? { ...each, ...span } : each)))} />
}

const block = (key: string) => document.querySelector<HTMLElement>(`[data-occ="${key}"]`)
const press = (key: string, extra: object = {}) => act(async () => void document.activeElement?.dispatchEvent(new KeyboardEvent('keydown', { key, bubbles: true, ...extra })))

async function week() {
  const holder = document.body.appendChild(document.createElement('div'))
  const root = createRoot(holder)
  await act(async () => root.render(<Week />))
  stops.push(() => {
    act(() => root.unmount())
    holder.remove()
  })
  await act(async () => block('a')?.focus())
}

test('an arrow goes to the next entry and stays at the last', async () => {
  await week()
  await press('ArrowRight')
  expect(document.activeElement).toBe(block('b'))
  await press('ArrowDown')
  expect(document.activeElement).toBe(block('b'))
  await press('ArrowUp')
  expect(document.activeElement).toBe(block('a'))
})

test('an entry moved to another day by keys keeps the focus there', async () => {
  await week()
  const before = block('a')
  await press('ArrowRight', { shiftKey: true })
  await press('ArrowRight', { shiftKey: true })

  expect(block('a')).not.toBe(before)
  expect(block('a')?.isConnected).toBe(true)
  expect(document.activeElement).toBe(block('a'))
})
