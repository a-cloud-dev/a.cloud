import { describe, expect, test } from 'vitest'
import { near, pathOf, route } from './linkPaths'

const crosses = (points: readonly (readonly [number, number])[], bar: readonly [number, number], row: number) =>
  points.slice(1).some(([x, y], at) => {
    const [px, py] = points[at] ?? [x, y]
    const [top, bottom] = [row * 36 + 8, row * 36 + 28]
    return x === px ? x > bar[0] && x < bar[1] && Math.min(y, py) < bottom && Math.max(y, py) > top : y > top && y < bottom && Math.min(x, px) < bar[1] && Math.max(x, px) > bar[0]
  })

describe('the line of a dependency', () => {
  test('goes down where no bar stands', () => {
    expect(pathOf(route([100, 18], [200, 54], []))).toBe('M100,18H109V54H200')
  })

  test('steps down once between two bars that stand close', () => {
    expect(pathOf(route([100, 18], [112, 54], []))).toBe('M100,18H106V54H112')
  })

  test('goes past a bar between the two rows', () => {
    const points = route([100, 18], [300, 90], [{ row: 1, from: 90, to: 200 }])

    expect(crosses(points, [90, 200], 1)).toBe(false)
  })

  test('goes around a bar even when it has to leave the way between its ends', () => {
    const points = route([100, 18], [200, 90], [{ row: 1, from: 60, to: 240 }])

    expect(crosses(points, [60, 240], 1)).toBe(false)
    expect(points.at(-1)).toEqual([200, 90])
  })

  test('crosses a bar rather than run far around it', () => {
    expect(pathOf(route([100, 18], [200, 90], [{ row: 1, from: -5000, to: 5000 }]))).toBe('M100,18H109V90H200')
  })

  test('goes back between the rows when the next one starts earlier', () => {
    expect(pathOf(route([200, 18], [100, 54], []))).toBe('M200,18H209V36H91V54H100')
  })

  test('is hit by a press close to it', () => {
    const points = route([100, 18], [200, 54], [])

    expect(near(points, 112, 40)).toBe(true)
    expect(near(points, 130, 40)).toBe(false)
  })
})
