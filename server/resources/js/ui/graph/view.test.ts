import { expect, test } from 'vitest'
import { tallness } from './view'

test('the drawing is as tall as its nodes need, within limits', () => {
  expect(tallness([{ x: 0, y: 0 }, { x: 300, y: 0 }])).toBe(320)
  expect(tallness([{ x: 0, y: 0 }, { x: 0, y: 300 }])).toBeGreaterThan(320)
  expect(tallness([{ x: 0, y: 0 }, { x: 0, y: 3000 }])).toBe(640)
})
