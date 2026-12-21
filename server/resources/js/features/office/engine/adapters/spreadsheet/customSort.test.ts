import { expect, test } from 'vitest'
import { sortParameters, sortRange } from './customSort'

test('normalizes and limits the explicit rectangle', () => {
  expect(sortRange(' $aa$2:$ac$5 ')).toEqual({ reference: 'AA2:AC5', columns: ['AA', 'AB', 'AC'], rows: 4 })
  for (const range of ['A1', 'A3:B2', 'B1:A3', 'Sheet!A1:B5', 'A1:B1048577', 'A1:XFE3', 'A1:XFD3', 'A1:D100000']) {
    expect(sortRange(range)).toBeNull()
  }
})

test('validates ordered distinct keys inside the rectangle', () => {
  const keys = [{ column: 'B', order: 'asc' }, { column: 'A', order: 'desc' }] as const
  expect(sortParameters('A1:B4', true, true, keys)).toEqual({ range: 'A1:B4', header: true, matchCase: true, keys })
  expect(sortParameters('A1:B4', true, false, [keys[0], keys[0]])).toBeNull()
  expect(sortParameters('A1:A4', false, false, keys)).toBeNull()
  expect(sortParameters('A1:B2', true, false, keys)).toBeNull()
})
