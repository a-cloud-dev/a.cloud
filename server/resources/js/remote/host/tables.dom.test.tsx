import { act } from 'react'
import { afterEach, beforeAll, describe, expect, test, vi } from 'vitest'
import type { WireNode } from '@a-cloud/ui/protocol'
import { cleanup, click, draw, typeIn } from './testing.dom.tsx'

afterEach(() => cleanup())

beforeAll(() => {
  Object.defineProperty(HTMLElement.prototype, 'offsetWidth', { configurable: true, get: () => 800 })
  Object.defineProperty(HTMLElement.prototype, 'offsetHeight', { configurable: true, get: () => 600 })
  Object.defineProperty(HTMLElement.prototype, 'clientWidth', { configurable: true, get: () => 800 })
  Object.defineProperty(HTMLElement.prototype, 'clientHeight', { configurable: true, get: () => 600 })
})

const one = (type: string, props: object, events: string[] = [], children: (number | string)[] = []): WireNode => [2, type, { ...props }, events, children]

const columns = [
  { key: 'name', title: 'Name', grow: true, sortable: true },
  { key: 'state', title: 'State' },
]
const issues = (count: number) => Array.from({ length: count }, (_, at) => ({ id: `i${at}`, cells: [`Issue ${at}`, { kind: 'chip', label: 'Open' }] }))
const table = (extra: object, events: string[] = []) => one('Table', { label: 'Issues', columns, rows: issues(3), ...extra }, events)
const named = (name: string) => document.querySelector(`[aria-label="${name}"]`)
const button = (text: string) => [...document.querySelectorAll('button')].find((each) => each.textContent === text)

describe('a table of a page', () => {
  test('the open row is marked and a cell has a quiet second line', async () => {
    const rows = [{ id: 'a', cells: [{ text: 'Login', below: 'Open since Monday' }] }, { id: 'b', cells: ['Logout'] }]
    const { container } = await draw([table({ rows, current: 'a' })])

    const current = container.querySelectorAll('tr[aria-current="true"]')

    expect(current).toHaveLength(1)
    expect(current[0]?.textContent).toContain('LoginOpen since Monday')
  })

  test('shift chooses every row up to the one before', async () => {
    const { sent } = await draw([table({ selectable: true }, ['select'])])

    await click(named('Select Issue 0'))
    await act(async () => void named('Select Issue 2')?.dispatchEvent(new MouseEvent('click', { bubbles: true, shiftKey: true })))

    expect(sent.at(-1)).toEqual(['select', ['i0', 'i1', 'i2']])
  })

  test('a thousand rows draw only those in view', async () => {
    const { container } = await draw([one('Table', { label: 'Issues', columns, rows: issues(1000) })])

    expect(container.querySelector('table')?.getAttribute('aria-rowcount')).toBe('1001')
    expect(container.querySelectorAll('tbody tr[data-row]').length).toBeLessThan(60)
    expect(container.textContent).toContain('Issue 0')
  })

  test('the header stays while the rows move', async () => {
    const { container } = await draw([table({})])

    expect(container.querySelector('thead')?.className).toContain('sticky')
  })

  test('a heading asks for its order and shows the one in force', async () => {
    const { container, sent } = await draw([table({ sort: { column: 'name', descending: false } }, ['sort'])])

    await click(button('Name'))

    expect(sent).toEqual([['sort', { column: 'name', descending: true }]])
    expect(container.querySelector('th[aria-sort]')?.getAttribute('aria-sort')).toBe('ascending')
    expect(button('State')).toBeUndefined()
  })

  test('rows are chosen one by one or all at once', async () => {
    const { sent } = await draw([table({ selectable: true, selected: ['i1'] }, ['select'])])

    await click(named('Select Issue 0'))
    await click(named('Select all rows'))

    expect(sent).toEqual([
      ['select', ['i1', 'i0']],
      ['select', ['i0', 'i1', 'i2']],
    ])
  })

  test('a row opens and has its own actions', async () => {
    const rows = [{ id: 'i0', cells: ['Issue 0'], actions: [{ id: 'remove', icon: 'trash', label: 'Remove' }] }]
    const { sent } = await draw([table({ rows }, ['press', 'action'])])

    await click(button('Issue 0'))
    await click(named('Remove'))

    expect(sent).toEqual([
      ['press', 'i0'],
      ['action', { row: 'i0', action: 'remove' }],
    ])
  })

  test('the actions of the open row are marked to stay in sight', async () => {
    const actions = [{ id: 'star', icon: 'star', label: 'Star' }]
    const rows = [{ id: 'a', cells: ['Login'], actions }, { id: 'b', cells: ['Logout'], actions }]
    const { container } = await draw([table({ rows, current: 'b' }, ['action'])])

    const groups = [...container.querySelectorAll('[data-slot="row-actions"]')]

    expect(groups.map((group) => group.hasAttribute('data-current'))).toEqual([false, true])
  })

  test('on a narrow screen the actions of a row are one button with a menu, a set one stays beside it', async () => {
    const stub = vi.stubGlobal('matchMedia', (query: string) => ({ matches: query.includes('max-width: 599px'), media: query, addEventListener: () => undefined, removeEventListener: () => undefined }))
    const actions = [{ id: 'star', icon: 'star', label: 'Star', pressed: true }, { id: 'archive', icon: 'archive', label: 'Archive' }, { id: 'remove', icon: 'trash', label: 'Remove' }]
    await draw([table({ rows: [{ id: 'i0', cells: ['Issue 0'], actions }] }, ['action'])])
    const group = document.querySelector('[data-slot="row-actions"]')

    expect([...(group?.querySelectorAll('button') ?? [])].map((each) => each.getAttribute('aria-label'))).toEqual(['Star', 'Actions of Issue 0'])
    expect(group?.closest('td')?.hasAttribute('data-pinned')).toBe(true)
    stub.unstubAllGlobals()
  })

  test('paging says which rows are shown', async () => {
    const { container, sent } = await draw([table({ page: { from: 1, to: 3, total: 40 } }, ['page'])])

    await click(named('Next page'))

    expect(container.textContent).toContain('1–3 of 40')
    expect(named('Previous page')?.hasAttribute('disabled')).toBe(true)
    expect(sent).toEqual([['page', 'next']])
  })

  test('no rows show the words for that', async () => {
    const { container } = await draw([table({ rows: [], empty: 'Nothing planned' })])

    expect(container.textContent).toContain('Nothing planned')
  })
})

describe('notes and names of a page', () => {
  test('a callout warns with its title', async () => {
    const { container } = await draw([one('Callout', { tone: 'warning', title: 'Sprint ends today' }, [], [3]), [3, 'Text', {}, [], ['Two issues are open']]])

    expect(container.querySelector('[role="alert"]')?.textContent).toContain('Sprint ends today')
    expect(container.textContent).toContain('Two issues are open')
  })

  test('a name is typed in place and saved with Enter', async () => {
    const { container, sent } = await draw([one('NameField', { label: 'Page name' }, ['save', 'cancel'])])
    const input = container.querySelector('input')

    await typeIn(input, ' Roadmap ')
    await act(async () => void input?.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true })))
    await act(async () => void input?.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true })))

    expect(sent).toEqual([
      ['save', 'Roadmap'],
      ['cancel', null],
    ])
  })

  test('a name the plugin turns down says why', async () => {
    const { container } = await draw([one('NameField', { label: 'Page name', initial: 'Home', problem: 'That name is taken' }, ['save'])])

    expect(container.querySelector('[role="alert"]')?.textContent).toBe('That name is taken')
  })
})

describe('files of a page', () => {
  test('a list row with a file downloads it', async () => {
    const { container } = await draw([one('List', {}, [], [3]), [3, 'ListItem', { title: 'report.pdf', file: 'f1' }, [], []]], { f1: '/apps/notes/files/f1' })
    const link = container.querySelector('a')

    expect(link?.getAttribute('href')).toBe('/apps/notes/files/f1')
    expect(link?.hasAttribute('download')).toBe(true)
  })

  test('a file link stands at the left, not across the page', async () => {
    const { container } = await draw([one('FileLink', { label: 'report.pdf', file: 'f1' })], { f1: '/apps/notes/files/f1' })

    expect(container.querySelector('a')?.className).toContain('self-start')
  })
})

test('turning a page returns the table to its first row', async () => {
  const rows = (from: number) => table({ page: { from, to: from + 2, total: 40 } }, ['page'])
  const { container, update } = await draw([rows(1)])
  const scroll = container.querySelector('[data-slot="data-table"] > div')
  if (!(scroll instanceof HTMLElement)) throw new Error('no table')
  scroll.scrollIntoView = vi.fn()
  scroll.scrollTop = 120
  await update(rows(1))
  expect(scroll.scrollTop).toBe(120)
  await update(rows(4))
  expect(scroll.scrollTop).toBe(0)
  expect(scroll.scrollIntoView).toHaveBeenCalledOnce()
})
