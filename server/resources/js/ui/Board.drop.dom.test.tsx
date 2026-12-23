import { act } from 'react'
import { createRoot } from 'react-dom/client'
import { beforeAll, expect, test } from 'vitest'
import { Board } from './Board'
import type { BoardMove } from './boardMove'

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const columns = [{ id: 'a', title: 'Open' }, { id: 'b', title: 'Done' }]

beforeAll(() => {
  for (const name of ['offsetWidth', 'offsetHeight', 'clientWidth', 'clientHeight']) Object.defineProperty(HTMLElement.prototype, name, { configurable: true, get: () => 600 })
})

test('an empty column takes a card anywhere in it, not only at its top', async () => {
  const host = document.body.appendChild(document.createElement('div'))
  const root = createRoot(host)
  const moves: BoardMove[] = []
  await act(async () => root.render(<Board label="Work" help="Help" announce={() => ''} columns={columns} cards={[{ id: 'one', column: 'a', title: 'One' }]} onMove={(move) => moves.push(move)} />))
  const drag = (type: string, on: Element | null | undefined) =>
    act(async () => {
      const event = new MouseEvent(type, { bubbles: true, cancelable: true })
      Object.defineProperty(event, 'dataTransfer', { value: { effectAllowed: 'none', setData: () => undefined } })
      on?.dispatchEvent(event)
    })
  const empty = host.querySelector('ul[aria-label="Done"]')?.closest('[data-slot="board-column"]')

  await act(() => new Promise<void>((resolve) => setTimeout(resolve, 20)))
  await drag('dragstart', host.querySelector('[data-card="one"]'))
  await drag('dragover', empty)
  await drag('drop', empty)

  expect(moves).toEqual([{ card: 'one', column: 'b', lane: undefined, index: 0 }])
  act(() => root.unmount())
  host.remove()
})
