import { act, useState, type ReactNode } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, beforeAll, expect, test, vi } from 'vitest'
import { ScheduleGrid, type ScheduleEntry } from './ScheduleGrid'
import { ensureTemporal } from './schedule/temporal'

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const stops: (() => void)[] = []

beforeAll(ensureTemporal)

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

async function draw(shown: ReactNode) {
  const holder = document.body.appendChild(document.createElement('div'))
  const root = createRoot(holder)
  await act(async () => root.render(shown))
  stops.push(() => {
    act(() => root.unmount())
    holder.remove()
  })
}

async function week() {
  await draw(<Week />)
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

test('what a narrow day has no room for is named in a list behind its number', async () => {
  const width = vi.spyOn(Element.prototype, 'getBoundingClientRect').mockReturnValue(new DOMRect(0, 0, 900, 900))
  vi.stubGlobal('ResizeObserver', class {
    constructor(private readonly tell: (entries: object[]) => void) {}
    observe = () => this.tell([{ contentRect: { width: 160 * 7, height: 1000 } }])
    unobserve = () => undefined
    disconnect = () => undefined
  })
  const opened: string[] = []
  const entries = ['a', 'b', 'c', 'd', 'e'].map((key) => entry(key, '2026-06-17T08:00:00Z', '2026-06-17T08:15:00Z'))
  await draw(<ScheduleGrid view="week" date="2026-06-17" timeZone="Europe/Berlin" entries={entries} onOpen={(key) => opened.push(key)} />)

  const more = document.querySelector<HTMLElement>('[data-zone="timed"] button')
  expect(more?.textContent).toBe('+2')
  expect(document.querySelectorAll('[data-occ]')).toHaveLength(3)
  await act(async () => more?.click())
  const listed = [...document.querySelectorAll<HTMLElement>('[role="dialog"] li button')]
  expect(listed.map((row) => row.title)).toEqual(['d', 'e'])
  await act(async () => listed[1]?.click())
  expect(opened).toEqual(['e'])
  width.mockRestore()
  vi.unstubAllGlobals()
})
