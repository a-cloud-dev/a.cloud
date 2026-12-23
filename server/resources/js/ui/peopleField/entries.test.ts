import { expect, test } from 'vitest'
import { added, splitEntries, typedEntry } from './entries'

test('entries are split at commas, semicolons, lines and tabs, but not inside quotes or angle brackets', () => {
  expect(splitEntries('a@x.org, "Berg, Anna" <anna@x.org>;Ole\nPia\tQ')).toEqual({ done: ['a@x.org', '"Berg, Anna" <anna@x.org>', 'Ole', 'Pia'], rest: 'Q' })
})

test('a comma inside an open quote or bracket waits for the rest', () => {
  expect(splitEntries('"Berg,')).toEqual({ done: [], rest: '"Berg,' })
  expect(splitEntries('Anna <a@x.org,')).toEqual({ done: [], rest: 'Anna <a@x.org,' })
})

test('one that is there already is not added again, whether typed or suggested', () => {
  const anna = { id: 'c-1', title: 'Anna', description: 'anna@x.org' }
  expect(added([anna], [typedEntry('ANNA@x.org', false), typedEntry('ole', false), typedEntry('Ole', false)])).toEqual({ people: [anna, { id: 'ole', title: 'ole', typed: true }], left: [] })
})

test('more than the field holds is handed back', () => {
  const many = Array.from({ length: 101 }, (_, at) => typedEntry(`p${at}`, false))
  const { people, left } = added([], many)
  expect(people).toHaveLength(100)
  expect(left).toEqual(['p100'])
})

test('where only suggestions count, a typed entry is marked', () => {
  expect(typedEntry('nobody', true)).toEqual({ id: 'nobody', title: 'nobody', typed: true, invalid: true })
})
