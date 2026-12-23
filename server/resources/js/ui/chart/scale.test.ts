import { describe, expect, test } from 'vitest'
import { dayTicks, domainOf, labelStep, stacked, ticksFor, xPositions } from './scale'

describe('the scale of a chart', () => {
  test('ticks are round numbers that cover the values', () => {
    expect(ticksFor({ min: 0, max: 21 })).toEqual([0, 5, 10, 15, 20, 25])
    expect(ticksFor({ min: 0, max: 4 })).toEqual([0, 1, 2, 3, 4])
    expect(ticksFor({ min: -3, max: 7 })).toEqual([-4, -2, 0, 2, 4, 6, 8])
    expect(ticksFor({ min: 0, max: 0 })).toEqual([0, 1])
  })

  test('stacked values stand on each other and gaps count as nothing', () => {
    const layers = stacked([
      [1, null, 3],
      [2, 2, -1],
    ])

    expect(layers[0]).toEqual([[0, 1], [0, 0], [0, 3]])
    expect(layers[1]).toEqual([[1, 3], [0, 2], [0, -1]])
  })

  test('the domain holds zero, the target and the average', () => {
    expect(domainOf([[5, 9]], false, [[12, null]], [-2])).toEqual({ min: -2, max: 12 })
    expect(domainOf([[5, 9], [5, 9]], true, [], [])).toEqual({ min: 0, max: 18 })
  })

  test('days stand as far apart as they are, words evenly, bars in the middle of their part', () => {
    expect(xPositions({ count: 3, days: [0, 1, 4], banded: false, width: 108, inset: 4 })).toEqual([4, 29, 104])
    expect(xPositions({ count: 3, banded: false, width: 108, inset: 4 })).toEqual([4, 54, 104])
    expect(xPositions({ count: 2, banded: true, width: 100, inset: 4 })).toEqual([25, 75])
    expect(xPositions({ count: 1, banded: false, width: 100, inset: 4 })).toEqual([50])
  })

  test('labels are left out until they fit', () => {
    expect(labelStep(14, 700, 40)).toBe(1)
    expect(labelStep(366, 300, 60)).toBe(74)
  })

  test('days are named at even steps', () => {
    expect(dayTicks(0, 39, 1000, 58)).toEqual([0, 3, 6, 9, 12, 15, 18, 21, 24, 27, 30, 33, 36, 39])
    expect(dayTicks(0, 39, 300, 58)).toEqual([0, 14, 28])
    expect(dayTicks(10, 10, 300, 58)).toEqual([10])
  })
})
