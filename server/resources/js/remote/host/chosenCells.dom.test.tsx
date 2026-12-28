import { act } from 'react'
import { afterEach, beforeAll, expect, test, vi } from 'vitest'
import type { WireNode } from '@a-cloud/ui/protocol'
import { prepareLateParts } from './lateParts.ts'
import { cleanup, click, draw, typeIn } from './testing.dom.tsx'

afterEach(cleanup)

beforeAll(async () => {
  for (const name of ['offsetWidth', 'offsetHeight', 'clientWidth', 'clientHeight']) Object.defineProperty(HTMLElement.prototype, name, { configurable: true, get: () => 800 })
  await prepareLateParts()
})

const chip = (label: string, signal: string) => ({ kind: 'chip', label, signal })
const STATES = [
  { value: 'open', label: 'Open', mark: chip('Open', 'blue') },
  { value: 'done', label: 'Done', mark: chip('Done', 'green') },
]
const MANY = Array.from({ length: 12 }, (_, at) => ({ value: `p${at}`, label: `Person ${at}` }))

type Asked = { cells: [unknown, unknown]; choices?: unknown; events?: string[] }

const table = ({ cells: [first, second], choices, events = ['edit', 'press'] }: Asked): WireNode => [
  2,
  'Table',
  {
    label: 'Tasks',
    columns: [{ key: 'task', title: 'Task', grow: true }, { key: 'state', title: 'Status', ...(choices === undefined ? {} : { choices }) }],
    rows: [{ id: 'a', cells: ['Berth', first] }, { id: 'b', cells: ['Crane', second] }],
  },
  events,
  [],
]

const opener = (name: string) => {
  const found = document.querySelector<HTMLButtonElement>(`button[aria-label="${name}"]`)
  if (!found) throw new Error(`no cell ${name}`)
  return found
}
const press = (target: Element, key: string) => act(async () => void target.dispatchEvent(new KeyboardEvent('keydown', { key, bubbles: true, cancelable: true })))
const open = async (name: string) => {
  opener(name).focus()
  await press(opener(name), 'Enter')
}
const entries = (role: string) => [...document.querySelectorAll<HTMLElement>(`[role="${role}"]`)]
const entry = (role: string, text: string) => entries(role).find((each) => each.textContent === text)

test('a press opens the choices of the column, and the choice is told and shown at once', async () => {
  const { sent } = await draw([table({ cells: [{ value: 'open' }, { value: 'done' }], choices: STATES })])

  await open('Status: Open, change')
  expect(entries('menuitemcheckbox').map((each) => [each.textContent, each.getAttribute('aria-checked')])).toEqual([['Open', 'true'], ['Done', 'false']])
  await click(entry('menuitemcheckbox', 'Done'))

  expect(sent).toEqual([['edit', { row: 'a', column: 'state', text: 'done' }]])
  expect(document.querySelectorAll('button[aria-label="Status: Done, change"]')).toHaveLength(2)
})

test('the choice that is there already is not told again', async () => {
  const { sent } = await draw([table({ cells: [{ value: 'open' }, 'x'], choices: STATES })])

  await open('Status: Open, change')
  await click(entry('menuitemcheckbox', 'Open'))

  expect(sent).toEqual([])
})

test('a cell looks as its own marks say and may take fewer choices', async () => {
  await draw([table({ cells: [{ value: 'open', marks: [{ kind: 'text', text: 'Still open' }], choices: STATES.slice(0, 1) }, 'x'], choices: STATES })])

  await open('Status: Still open, change')

  expect(entries('menuitemcheckbox').map((each) => each.textContent)).toEqual(['Open'])
})

test('many choices have a search', async () => {
  const { sent } = await draw([table({ cells: [{ value: 'p3' }, 'x'], choices: MANY })])

  await click(opener('Status: Person 3, change'))
  const search = document.querySelector<HTMLInputElement>('[data-slot="command-input"]')
  if (!search) throw new Error('no search')
  await typeIn(search, 'person 11')
  expect(entries('option').map((each) => each.textContent)).toEqual(['Person 11'])
  await press(search, 'Enter')

  expect(sent).toEqual([['edit', { row: 'a', column: 'state', text: 'p11' }]])
})

const shown = (wanted: (button: HTMLButtonElement) => boolean | undefined): Promise<HTMLButtonElement> =>
  act(() =>
    vi.waitFor(() => {
      const found = [...document.querySelectorAll('button')].find(wanted)
      if (!found) throw new Error('not shown yet')
      return found
    }),
  )

const focusIsBackOn = (button: () => Element | null | undefined) => act(() => vi.waitFor(() => expect(document.activeElement).toBe(button())))

test('a day is picked, and can be taken away', async () => {
  const { sent } = await draw([table({ cells: [{ day: '2027-01-09' }, { day: null }] })])

  await click(opener('Status: empty, change'))
  expect([...document.querySelectorAll('button')].some((each) => each.textContent === 'No day')).toBe(false)
  await press(document.activeElement ?? document.body, 'Escape')
  await focusIsBackOn(() => opener('Status: empty, change'))

  const ofFirstRow = () => document.querySelector<HTMLButtonElement>('button[aria-label^="Status: "]')
  const named = ofFirstRow()
  expect(named?.textContent).toContain('9')
  await click(named)
  await click(await shown((each) => each.getAttribute('aria-label')?.includes('January 12')))
  await focusIsBackOn(ofFirstRow)
  await click(ofFirstRow())
  await click(await shown((each) => each.textContent === 'No day'))

  expect(sent).toEqual([
    ['edit', { row: 'a', column: 'state', text: '2027-01-12' }],
    ['edit', { row: 'a', column: 'state', text: '' }],
  ])
})

test('arrows go to the same column of the next row', async () => {
  await draw([table({ cells: [{ value: 'open' }, { value: 'done' }], choices: STATES })])

  opener('Status: Open, change').focus()
  await press(opener('Status: Open, change'), 'ArrowDown')
  expect(document.activeElement).toBe(opener('Status: Done, change'))
  await press(opener('Status: Done, change'), 'ArrowUp')

  expect(document.activeElement).toBe(opener('Status: Open, change'))
  expect(entries('menuitemcheckbox')).toEqual([])
})

test('a page that does not listen shows the marks and no button', async () => {
  const { container } = await draw([table({ cells: [{ value: 'open' }, { day: '2027-01-09' }], choices: STATES, events: [] })])

  expect(container.querySelectorAll('tbody button')).toHaveLength(0)
  expect(container.textContent).toContain('Open')
})

test('a chosen cell at the start of a row never opens it', async () => {
  const node: WireNode = [2, 'Table', { label: 'Tasks', columns: [{ key: 'state', title: 'Status', choices: STATES }], rows: [{ id: 'a', cells: [{ value: 'open' }] }] }, ['edit', 'press'], []]
  const { sent } = await draw([node])

  await click(opener('Status: Open, change'))

  expect(sent).toEqual([])
})
