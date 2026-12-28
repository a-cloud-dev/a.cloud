import { expect, test } from 'vitest'
import { firstOffered, NOBODY } from './firstOffered'

const longer = ['Info Dev', 'info@a.dev']
const same = ['Info', 'Info@a.de']

test('words that are no whole address take the first one offered', () => {
  for (const typed of ['info', 'info@', 'info@a', 'info@a.d', 'Lea Berg']) expect(firstOffered(typed, [longer, same])).toBe(0)
})

test('a whole address takes only the one that is exactly it', () => {
  expect(firstOffered('info@a.de', [longer])).toBe(NOBODY)
  expect(firstOffered('"Info" <info@a.de>', [longer])).toBe(NOBODY)
  expect(firstOffered('info@a.de', [longer, same])).toBe(1)
})
