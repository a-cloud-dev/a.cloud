import { expect, test } from 'vitest'
import { tipCodes } from './tipCodes'

test('key tips are unique and none is the start of another', () => {
  const codes = tipCodes(['H', 'Insert', 'Italic', 'Bold', 'Borders', 'Bullets', 'Find', '', ''])

  expect(codes.slice(0, 4)).toEqual(['H', 'IN', 'IT', 'BO'])
  expect(codes[6]).toBe('F')
  codes.forEach((code, at) => expect(codes.filter((other, index) => index !== at && other.startsWith(code))).toEqual([]))
})
