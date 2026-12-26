import { act } from 'react'
import { createRoot } from 'react-dom/client'
import { beforeAll, expect, onTestFinished, test } from 'vitest'
import { carry, touch } from '@/test-page'
import { Board } from './Board'
import type { BoardMove } from './boardMove'

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const columns = [{ id: 'a', title: 'Open' }, { id: 'b', title: 'Done' }]

beforeAll(() => {
  for (const name of ['offsetWidth', 'offsetHeight', 'clientWidth', 'clientHeight']) Object.defineProperty(HTMLElement.prototype, name, { configurable: true, get: () => 600 })
})

const find = (selector: string): Element => {
  const found = document.querySelector(selector)
  if (!found) throw new Error(`nothing is ${selector}`)
  return found
}

async function work() {
  const host = document.body.appendChild(document.createElement('div'))
  const root = createRoot(host)
  onTestFinished(() => {
    act(() => root.unmount())
    host.remove()
  })
  const moves: BoardMove[] = []
  await act(async () => root.render(<Board label="Work" columns={columns} cards={[{ id: 'one', column: 'a', title: 'One' }]} onMove={(move) => moves.push(move)} />))
  await act(() => new Promise<void>((resolve) => setTimeout(resolve, 20)))
  return moves
}

const DONE = 'ul[aria-label="Done"]'

test('an empty column takes a card anywhere in it, not only at its top', async () => {
  const moves = await work()
  const drag = (type: string, on: Element | null) =>
    act(async () => {
      const event = new MouseEvent(type, { bubbles: true, cancelable: true })
      Object.defineProperty(event, 'dataTransfer', { value: { effectAllowed: 'none', setData: () => undefined } })
      on?.dispatchEvent(event)
    })
  const empty = find(DONE).closest('[data-slot="board-column"]')

  await drag('dragstart', find('[data-card="one"]'))
  await drag('dragover', empty)
  await drag('drop', empty)

  expect(moves).toEqual([{ card: 'one', column: 'b', lane: undefined, index: 0 }])
})

test('a card held by a finger goes to the column where the finger lets go', async () => {
  const moves = await work()
  await carry(find('[data-card="one"] button'), find(DONE))

  expect(moves).toEqual([{ card: 'one', column: 'b', lane: undefined, index: 0 }])
})

test('a held card looks held until the finger is taken away', async () => {
  const moves = await work()
  const card = find('[data-card="one"]')
  await touch(card, 'touchstart', 5, 5)
  await act(() => new Promise<void>((done) => setTimeout(done, 450)))
  expect(card.hasAttribute('data-carried')).toBe(true)
  await touch(card, 'touchcancel')

  expect(card.hasAttribute('data-carried')).toBe(false)
  expect(moves).toEqual([])
})
