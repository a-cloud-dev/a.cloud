import { expect, test } from 'vitest'
import { loudness } from './useMicLevel'

test('silence is zero and a loud signal stops at one', () => {
  expect(loudness(new Uint8Array(64).fill(128))).toBe(0)
  expect(loudness(new Uint8Array(0))).toBe(0)
  expect(loudness(Uint8Array.from({ length: 64 }, (_, index) => (index % 2 ? 255 : 0)))).toBe(1)
})
