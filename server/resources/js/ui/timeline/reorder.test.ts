import { describe, expect, test } from 'vitest'
import { dropAt, reordered, stepped } from './reorder'
import { visibleRows } from './rows'

const rows = [
  { id: 'a', title: 'a' },
  { id: 'b', parent: 'a', title: 'b' },
  { id: 'c', parent: 'a', title: 'c' },
  { id: 'd', title: 'd' },
  { id: 'e', title: 'e' },
]
const lines = visibleRows(rows, () => false)
const at = (row: number, part: number) => row * 36 + part * 36

describe('moving a row of a timeline', () => {
  test('with the keys it goes up, down, into the row above and out again', () => {
    expect(stepped(rows, 'c', 'ArrowUp')).toEqual({ id: 'c', parent: 'a', before: 'b' })
    expect(stepped(rows, 'b', 'ArrowDown')).toEqual({ id: 'b', parent: 'a', before: null })
    expect(stepped(rows, 'e', 'ArrowRight')).toEqual({ id: 'e', parent: 'd', before: null })
    expect(stepped(rows, 'b', 'ArrowLeft')).toEqual({ id: 'b', parent: null, before: 'd' })
    expect(stepped(rows, 'a', 'ArrowUp')).toBeNull()
    expect(stepped(rows, 'a', 'ArrowRight')).toBeNull()
  })

  test('by dragging it goes before, after or into a row', () => {
    expect(dropAt(lines, 'e', at(1, 0.1))?.move).toEqual({ id: 'e', parent: 'a', before: 'b' })
    expect(dropAt(lines, 'e', at(3, 0.5))?.move).toEqual({ id: 'e', parent: 'd', before: null })
    expect(dropAt(lines, 'e', at(0, 0.9))?.move).toEqual({ id: 'e', parent: 'a', before: 'b' })
    expect(dropAt(lines, 'b', at(2, 0.9))?.move).toEqual({ id: 'b', parent: 'a', before: null })
  })

  test('a row with rows of its own stays on its level, and never goes into itself', () => {
    expect(dropAt(lines, 'a', at(1, 0.5))).toBeNull()
    expect(dropAt(lines, 'a', at(4, 0.9))?.move).toEqual({ id: 'a', parent: null, before: null })
  })

  test('the rows stand in the new order', () => {
    expect(reordered(rows, { id: 'e', parent: 'a', before: 'c' }).map((row) => `${'parent' in row && row.parent ? row.parent : ''}/${row.id}`)).toEqual(['/a', 'a/b', 'a/e', 'a/c', '/d'])
    expect(reordered(rows, { id: 'a', parent: 'b', before: null })).toBe(rows)
  })
})
