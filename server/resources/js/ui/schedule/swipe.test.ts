import { expect, test } from 'vitest'
import { swiped } from './swipe'

const from = { x: 200, y: 300, at: 1000 }

test('a finger to the left asks for what comes next, to the right for what was before', () => {
  expect(swiped(from, { x: 90, y: 310, at: 1200 })).toBe(1)
  expect(swiped(from, { x: 310, y: 290, at: 1200 })).toBe(-1)
})

test('scrolling, a short slip and an entry that is carried are no swipe', () => {
  expect(swiped(from, { x: 120, y: 420, at: 1200 })).toBeNull()
  expect(swiped(from, { x: 160, y: 300, at: 1200 })).toBeNull()
  expect(swiped(from, { x: 40, y: 300, at: 1800 })).toBeNull()
})
