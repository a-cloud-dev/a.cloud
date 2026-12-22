import { describe, expect, test } from 'vitest'
import { fitWidths } from './tableWidths'

describe('fitWidths', () => {
  test('keeps matching widths', () => {
    expect(fitWidths([100, 200], 2, 468)).toEqual([100, 200])
  })

  test('adds a column of average width and keeps the total', () => {
    const widths = fitWidths([100, 200], 3, 468)
    expect(widths).toHaveLength(3)
    expect(widths.reduce((sum, value) => sum + value, 0)).toBeCloseTo(300, 0)
  })

  test('shrinks to fewer columns by splitting the total evenly', () => {
    expect(fitWidths([100, 100, 100], 2, 468)).toEqual([150, 150])
  })

  test('starts from the fallback width without any widths', () => {
    expect(fitWidths(null, 3, 300)).toEqual([100, 100, 100])
  })
})
