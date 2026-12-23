import { act, useState } from 'react'
import { createRoot, type Root } from 'react-dom/client'
import { afterEach, beforeAll, beforeEach, describe, expect, test } from 'vitest'
import { Board } from './Board'
import { moved, type BoardMove } from './boardMove'

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const columns = [{ id: 'a', title: 'Open' }, { id: 'b', title: 'Done' }]
const cards = Array.from({ length: 1000 }, (_, index) => ({ id: `c${index}`, column: index % 2 === 0 ? 'a' : 'b', title: `Card ${index}` }))

let root: Root
let moves: BoardMove[]

const sized = (name: string, size: (element: HTMLElement) => number) =>
  Object.defineProperty(HTMLElement.prototype, name, {
    configurable: true,
    get(this: HTMLElement) {
      return size(this)
    },
  })

beforeAll(() => {
  sized('clientWidth', () => 256)
  sized('clientHeight', () => 600)
  sized('offsetWidth', () => 256)
  sized('offsetHeight', (element) => (element.dataset.slot === 'board-scroll' ? 600 : 50))
})

function Kept() {
  const [shown, setShown] = useState<readonly (typeof cards)[number][]>(cards)
  const move = (next: BoardMove) => {
    moves.push(next)
    setShown((before) => moved(before, next))
  }
  return <Board label="Work" help="Help" announce={(card, column, position) => `${card} to ${column} at ${position}`} columns={columns} cards={shown} onMove={move} />
}

const settle = () => act(() => new Promise<void>((resolve) => setTimeout(resolve, 20)))

beforeEach(async () => {
  moves = []
  const container = document.createElement('div')
  document.body.append(container)
  root = createRoot(container)
  await act(async () => root.render(<Kept />))
  await settle()
})

afterEach(async () => {
  await act(async () => root.unmount())
  document.body.replaceChildren()
})

const press = async (key: string, times = 1) => {
  for (let step = 0; step < times; step++) {
    await act(async () => {
      document.activeElement?.dispatchEvent(new KeyboardEvent('keydown', { key, bubbles: true, cancelable: true }))
    })
  }
  await settle()
}

const focused = () => document.activeElement?.textContent
const status = () => document.querySelector('[role=status]')?.textContent
const rendered = () => document.querySelectorAll('li').length

async function focusFirst(): Promise<void> {
  await act(async () => document.querySelector<HTMLButtonElement>('li button')?.focus())
}

describe('Board with many cards', () => {
  test('renders only what is in view and tells the size of each column', () => {
    expect(rendered()).toBeLessThan(60)
    const first = document.querySelector('li')
    expect(first?.getAttribute('aria-setsize')).toBe('500')
    expect(first?.getAttribute('aria-posinset')).toBe('1')
  })

  test('arrow keys reach cards that were not rendered', async () => {
    await focusFirst()
    await press('ArrowDown', 40)
    expect(focused()).toBe('Card 80')
    expect(document.activeElement?.getAttribute('tabindex')).toBe('0')
    expect(rendered()).toBeLessThan(80)
  })

  test('a held card is announced at its new place, moved there and keeps the focus', async () => {
    await focusFirst()
    await press(' ')
    await press('ArrowDown', 30)
    expect(status()).toBe('Card 0 to Open at 31')
    expect(focused()).toBe('Card 0')
    await press('ArrowRight')
    expect(status()).toBe('Card 0 to Done at 31')
    await press(' ')
    expect(moves).toEqual([{ card: 'c0', column: 'b', index: 30 }])
    expect(focused()).toBe('Card 0')
    expect(document.activeElement?.closest('li')?.getAttribute('aria-posinset')).toBe('31')
    expect(status()).toBe('')
  })

  test('escape puts the card back', async () => {
    await focusFirst()
    await press(' ')
    await press('ArrowRight')
    await press('Escape')
    await press('ArrowDown')
    expect(moves).toEqual([])
    expect(focused()).toBe('Card 2')
  })

  test('a drop onto a column scrolled far away lands where the pointer is', async () => {
    const [, done] = [...document.querySelectorAll<HTMLElement>('[data-slot=board-scroll]')]
    await act(async () => {
      if (!done) return
      done.scrollTop = 58 * 200
      done.dispatchEvent(new Event('scroll'))
    })
    await settle()
    const transfer = { effectAllowed: 'none', setData: () => undefined }
    const fire = (element: Element | null | undefined, type: string, y: number) => {
      const event = new MouseEvent(type, { bubbles: true, cancelable: true, clientY: y })
      Object.defineProperty(event, 'dataTransfer', { value: transfer })
      element?.dispatchEvent(event)
    }
    if (!done) throw new Error('no second column')
    done.getBoundingClientRect = () => new DOMRect(0, 0, 256, 600)
    const rows = [...done.querySelectorAll<HTMLElement>('li')].map((row) => {
      const top = Number(/translateY\((\d+)px\)/.exec(row.style.transform)?.[1]) - done.scrollTop
      row.getBoundingClientRect = () => new DOMRect(0, top, 256, 50)
      return { index: Number(row.dataset.index), top }
    })
    const under = rows.find((row) => row.top > 0 && row.top < 400)
    if (!under) throw new Error('no card in view')
    expect(under.index).toBeGreaterThan(150)
    await act(async () => fire(document.querySelector('li[data-card=c0]'), 'dragstart', 0))
    await act(async () => fire(done, 'drop', under.top + 10))
    expect(moves).toEqual([{ card: 'c0', column: 'b', index: under.index }])
  })
})
