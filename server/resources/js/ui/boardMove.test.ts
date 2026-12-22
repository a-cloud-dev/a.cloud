import { describe, expect, test } from 'vitest'
import { dropIndex, moved, steer, withoutDragged } from './boardMove'

const columns = [{ id: 'a', title: 'A' }, { id: 'b', title: 'B' }]
const cards = [
  { id: '1', column: 'a', title: '1' },
  { id: '2', column: 'a', title: '2' },
  { id: '3', column: 'b', title: '3' },
]
const order = (list: readonly { id: string; column: string }[], column: string) => list.filter((card) => card.column === column).map((card) => card.id)

describe('moving a card', () => {
  test('puts it at the slot of the other column without changing the input', () => {
    const next = moved(cards, { card: '1', column: 'b', index: 1 })
    expect(order(next, 'b')).toEqual(['3', '1'])
    expect(order(cards, 'a')).toEqual(['1', '2'])
  })

  test('reorders inside a column', () => {
    expect(order(moved(cards, { card: '1', column: 'a', index: 1 }), 'a')).toEqual(['2', '1'])
  })

  test('arrow keys stay inside the board', () => {
    const start = { card: '1', column: 'a', index: 0 }
    expect(steer(columns, cards, start, 'ArrowLeft')).toEqual(start)
    expect(steer(columns, cards, start, 'ArrowUp')).toEqual(start)
    expect(steer(columns, cards, { ...start, index: 1 }, 'ArrowDown').index).toBe(1)
    expect(steer(columns, cards, start, 'ArrowRight').column).toBe('b')
  })
})

describe('dropping between rendered cards', () => {
  const rows = [
    { index: 0, top: -900, bottom: -850 },
    { index: 40, top: 0, bottom: 50 },
    { index: 41, top: 58, bottom: 108 },
  ]
  const view = { top: 0, bottom: 300 }

  test('counts only rows in view and takes the slot under the pointer', () => {
    expect(dropIndex(rows, 10, view)).toBe(40)
    expect(dropIndex(rows, 40, view)).toBe(41)
    expect(dropIndex(rows, 200, view)).toBe(42)
    expect(dropIndex([], 200, view)).toBe(0)
  })

  test('leaves the dragged card out of the count', () => {
    expect(withoutDragged(41, 3)).toBe(40)
    expect(withoutDragged(41, 80)).toBe(41)
    expect(withoutDragged(41, -1)).toBe(41)
  })
})

describe('lanes', () => {
  const columns = [{ id: 'a', title: 'A' }]
  const lanes = [{ id: 'x', title: 'X' }, { id: 'y', title: 'Y' }]
  const cards = [{ id: '1', column: 'a', lane: 'x', title: '1' }, { id: '2', column: 'a', lane: 'y', title: '2' }]

  test('a move changes the lane of the card', () => {
    expect(moved(cards, { card: '1', column: 'a', lane: 'y', index: 1 }).map((card) => `${card.id}${card.lane}`)).toEqual(['2y', '1y'])
  })

  test('the arrows leave a lane at its end and at its start', () => {
    expect(steer(columns, cards, { card: '1', column: 'a', lane: 'x', index: 0 }, 'ArrowDown', lanes)).toEqual({ card: '1', column: 'a', lane: 'y', index: 0 })
    expect(steer(columns, cards, { card: '2', column: 'a', lane: 'y', index: 0 }, 'ArrowUp', lanes)).toEqual({ card: '2', column: 'a', lane: 'x', index: 1 })
  })
})
