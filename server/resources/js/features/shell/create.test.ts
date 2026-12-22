import { expect, test } from 'vitest'
import { creations } from './create'

test('New offers each Office format once', () => {
  expect(creations.map((entry) => entry.id)).toEqual(['document', 'spreadsheet', 'presentation'])
})
