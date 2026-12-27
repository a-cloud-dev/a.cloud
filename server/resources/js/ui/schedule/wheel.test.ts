import { describe, expect, test } from 'vitest'
import { pageTurner, zoomer } from './wheel'

const roll = (deltaY: number, timeStamp: number, more: { deltaX?: number; deltaMode?: number } = {}) => ({ deltaX: 0, deltaMode: 0, deltaY, timeStamp, ...more })

describe('turning pages with the wheel', () => {
  test('a movement that scrolled something first does not go on to turn the page, the next one does', () => {
    const turn = pageTurner()
    expect(turn(roll(100, 0), true)).toBeNull()
    expect(turn(roll(100, 100))).toBeNull()
    expect(turn(roll(100, 600))).toBe(1)
  })

  test('one notch of a mouse turns one page, and the next notch the next', () => {
    const turn = pageTurner()
    expect([turn(roll(100, 0)), turn(roll(100, 400)), turn(roll(-100, 800))]).toEqual([1, 1, -1])
  })

  test('a notch told in lines turns too', () => {
    expect(pageTurner()(roll(3, 0, { deltaMode: 1 }))).toBe(1)
  })

  test('a long swipe with its run-out turns once', () => {
    const turn = pageTurner()
    const told = Array.from({ length: 80 }, (_, at) => turn(roll(30, at * 16)))
    expect(told.filter((step) => step !== null)).toEqual([1])
  })

  test('a finger brushing the touch pad and a swipe to the side turn nothing', () => {
    const turn = pageTurner()
    expect([4, 9, 12, 8, 3].map((delta, at) => turn(roll(delta, at * 16)))).toEqual([null, null, null, null, null])
    expect(turn(roll(60, 1000, { deltaX: 200 }))).toBeNull()
    expect(turn(roll(60, 1016, { deltaX: 200 }))).toBeNull()
  })
})

test('the wheel zooms in upwards and in steps, also with a pinch', () => {
  const zoom = zoomer()
  expect(zoom(roll(-100, 0))).toBe(1)
  expect(zoom(roll(100, 10))).toBe(-1)
  expect([1, 2, 3, 4, 5].map((at) => zoom(roll(-10, 300 + at * 16)))).toEqual([null, null, null, 1, null])
})
