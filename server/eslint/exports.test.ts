import { expect, test } from 'vitest'
import { unusedExports } from './exports.ts'

test('nothing is exported that nobody imports', () => {
  expect(unusedExports()).toEqual([])
})
