import { expect, test } from 'vitest'
import { cropMargins, dragRect, previewRect, visualPage } from './cropDrag'

const zero = { top: 0, right: 0, bottom: 0, left: 0 }
const source = { w: 200, h: 400, mediaW: 200, mediaH: 400, rotation: 0, number: 1, label: '', cropInsets: zero }

test('a reverse drag is clamped and converted to media-box points', () => {
  const page = visualPage(source)
  if (!page) throw new Error('test page does not support visual crop')
  const rect = dragRect({ x: 1.25, y: 0.75 }, { x: 0.125, y: 0.25 })
  expect(cropMargins(page, rect)).toEqual({ top: 100, right: 0, bottom: 100, left: 25 })
  expect(previewRect(page, cropMargins(page, rect))).toEqual(rect)
})

test('clockwise rotation maps visible edges back into PDF media coordinates', () => {
  const page = visualPage({ ...source, w: 400, h: 200, rotation: 90 })
  if (!page) throw new Error('test page does not support visual crop')
  const rect = dragRect({ x: 0.25, y: 0.125 }, { x: 0.875, y: 0.75 })
  expect(cropMargins(page, rect)).toEqual({ top: 50, right: 50, bottom: 100, left: 25 })
  expect(previewRect(page, cropMargins(page, rect))).toEqual(rect)
})

test('existing crops and mismatched display boxes fall back to numeric fields', () => {
  expect(visualPage({ ...source, cropInsets: { ...zero, left: 20 } })).toBeNull()
  expect(visualPage({ ...source, w: 180 })).toBeNull()
})
