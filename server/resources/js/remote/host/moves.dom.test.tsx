import { act } from 'react'
import { afterEach, beforeAll, describe, expect, test, vi } from 'vitest'
import type { WireNode } from '@a-cloud/ui/protocol'
import * as snackbar from '@/ui/dom/snackbar'
import { cleanup, draw } from './testing.dom.tsx'

beforeAll(() => {
  for (const [name, size] of [['offsetWidth', 800], ['offsetHeight', 600], ['clientWidth', 800], ['clientHeight', 600]] as const) Object.defineProperty(HTMLElement.prototype, name, { configurable: true, get: () => size })
})

afterEach(() => {
  cleanup()
  vi.restoreAllMocks()
})

const list = (id: number, key: string, rows: number[]): WireNode => [id, 'List', { id: key, group: 'g', label: key }, ['move'], rows]
const item = (id: number, key: string): WireNode => [id, 'ListItem', { id: key, title: `Issue ${key}` }, [], []]
const lists: WireNode[] = [[2, 'Stack', {}, [], [3, 4]], list(3, 'sprint', [5, 6]), list(4, 'later', []), item(5, 'a'), item(6, 'b')]

const inList = (container: HTMLElement, key: string) => [...container.querySelectorAll<HTMLElement>(`[data-list="${key}"] [data-item]`)].map((row) => row.dataset.item)

const press = (container: HTMLElement, key: string, item: string) =>
  act(async () => void container.querySelector(`[data-item="${item}"]`)?.dispatchEvent(new KeyboardEvent('keydown', { key, shiftKey: true, bubbles: true })))

const branch = (key: string) => ({ key, title: key })
const tree: WireNode = [2, 'Tree', { label: 'Pages', nodes: [branch('a'), branch('b')] }, ['move'], []]

const card = (id: string) => ({ id, column: 'open', title: `Card ${id}` })
const board: WireNode = [2, 'Board', { label: 'Work', columns: [{ id: 'open', title: 'Open' }, { id: 'done', title: 'Done' }], cards: [card('a')] }, ['move'], []]

describe('a row that is moved', () => {
  test('is at its new place at once, also in another list', async () => {
    const { container } = await draw(lists)

    await press(container, 'ArrowDown', 'b')

    expect([inList(container, 'sprint'), inList(container, 'later')]).toEqual([['a'], ['b']])
  })

  test('stays there when the answer has the new order', async () => {
    const refused = vi.spyOn(snackbar, 'notifyError')
    const { container, answer, update } = await draw(lists)

    await press(container, 'ArrowUp', 'b')
    await update(list(3, 'sprint', [6, 5]))
    await answer()

    expect(inList(container, 'sprint')).toEqual(['b', 'a'])
    expect(refused).not.toHaveBeenCalled()
  })

  test('takes the order of the plugin, whatever it is', async () => {
    const { container, answer, update } = await draw(lists)

    await press(container, 'ArrowUp', 'b')
    await update(list(3, 'sprint', [6]))
    await answer()

    expect(inList(container, 'sprint')).toEqual(['b'])
  })

  test('waits while the plugin is still asking the server', async () => {
    const { container, ask, answer } = await draw(lists)

    await press(container, 'ArrowUp', 'b')
    ask()
    await act(async () => new Promise((resolve) => setTimeout(resolve, 60)))

    expect(inList(container, 'sprint')).toEqual(['b', 'a'])
    await answer()
    expect(inList(container, 'sprint')).toEqual(['a', 'b'])
  })

  test('goes back and says why when the answer keeps the old order', async () => {
    const refused = vi.spyOn(snackbar, 'notifyError')
    const { container, answer } = await draw(lists)

    await press(container, 'ArrowUp', 'b')
    await answer()

    expect(inList(container, 'sprint')).toEqual(['a', 'b'])
    expect(refused).toHaveBeenCalledWith('Notes: That could not be moved.')
  })

  test('says nothing when the plugin answers with a question', async () => {
    const refused = vi.spyOn(snackbar, 'notifyError')
    const question = (open: boolean): WireNode => [7, 'Dialog', { title: 'Which ones?', open }, ['close'], []]
    const { container, answer, update } = await draw([[2, 'Stack', {}, [], [3, 4, 7]], ...lists.slice(1), question(false)])

    await press(container, 'ArrowUp', 'b')
    await update(question(true))
    await answer()

    expect(inList(container, 'sprint')).toEqual(['a', 'b'])
    expect(refused).not.toHaveBeenCalled()
  })

  test('says what the server refused it with', async () => {
    const refused = vi.spyOn(snackbar, 'notifyError')
    const { container, answer } = await draw(lists)

    await press(container, 'ArrowUp', 'b')
    await answer({ rank: 'The sprint has started' })

    expect(refused).toHaveBeenCalledWith('Notes: The sprint has started')
  })

  test('is at once elsewhere in a tree too', async () => {
    const { container, answer } = await draw([tree])
    const order = () => [...container.querySelectorAll('[role="treeitem"]')].map((row) => row.getAttribute('aria-label'))

    await act(async () => void container.querySelector('[role="treeitem"][aria-label="b"]')?.dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowUp', shiftKey: true, bubbles: true })))

    expect(order()).toEqual(['b', 'a'])
    await answer()
    expect(order()).toEqual(['a', 'b'])
  })

  test('is at once elsewhere on a board too', async () => {
    const { container, answer } = await draw([board])
    const columns = () => [...container.querySelectorAll('[data-slot="board-scroll"]')].map((column) => column.querySelectorAll('li').length)
    const key = async (name: string) =>
      act(async () => {
        document.activeElement?.dispatchEvent(new KeyboardEvent('keydown', { key: name, bubbles: true }))
        await new Promise((resolve) => setTimeout(resolve, 20))
      })

    await act(async () => container.querySelector<HTMLButtonElement>('li button')?.focus())
    for (const name of [' ', 'ArrowRight', ' ']) await key(name)

    expect(columns()).toEqual([0, 1])
    await answer()
    expect(columns()).toEqual([1, 0])
  })
})
