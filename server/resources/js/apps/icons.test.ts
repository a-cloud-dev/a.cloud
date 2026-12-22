import { expect, test } from 'vitest'
import { CORE_MARKS } from './icons'
import { APPS } from './registry'

test('every app of the core has a mark of its own', () => {
  const marks = APPS.map((app) => CORE_MARKS[app.id])
  expect(new Set(marks).size).toBe(marks.length)
})
