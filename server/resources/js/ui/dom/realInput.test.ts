import { expect, test } from 'vitest'
import { isRealPress } from './realInput'

test('only what a person pressed counts, not what a script or a password manager fills in', () => {
  expect(isRealPress({ isTrusted: true }, false)).toBe(true)
  expect(isRealPress({ isTrusted: true, key: 'a' }, true)).toBe(true)
  expect(isRealPress({ isTrusted: true, key: 'Enter' }, true)).toBe(true)
  expect(isRealPress({ isTrusted: false }, false)).toBe(false)
  expect(isRealPress({ isTrusted: false, key: 'a' }, true)).toBe(false)
  for (const key of [undefined, '', 'Unidentified', 'Tab', 'Escape', 'Shift']) expect(isRealPress({ isTrusted: true, key }, true)).toBe(false)
})
