import { describe, expect, test } from 'vitest'
import { fittingColumns, leastWidth, smallWidth } from './fittingColumns'

const columns = [{ grow: true }, { hideOnNarrow: false }, { hideOnNarrow: true }, { hideOnNarrow: true }]

describe('columns of a table', () => {
  test('give way from the end while the table has no room for them', () => {
    expect([900, 688, 544, 300, 0].map((room) => fittingColumns(columns, room).length)).toEqual([4, 4, 3, 2, 4])
  })

  test('take less room where they hold figures to type', () => {
    expect(leastWidth([{ grow: true }, { figures: true }, {}])).toBe(496)
  })

  test('that grow small need less room, and share what is over', () => {
    const both = [{ grow: true }, { grow: 'small' as const }, {}]
    expect(leastWidth(both)).toBe(560)
    expect(smallWidth(both, 660)).toBe(210)
    expect(smallWidth(both, 500)).toBe(160)
  })
})
