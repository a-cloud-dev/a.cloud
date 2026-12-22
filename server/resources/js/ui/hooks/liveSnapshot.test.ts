import { expect, test } from 'vitest'
import { CALL_LIMITS, readData, writeData } from './liveSnapshot'

const bytes = (text: string) => new TextEncoder().encode(text)

test('data keeps its text and is cut at 2,000 characters when it is written and when it is read', () => {
  expect(readData(writeData('1', 'Grüße 👋', 5))).toBe('Grüße 👋')
  expect(CALL_LIMITS.characters).toBe(2000)
  expect(readData(writeData('1', 'a'.repeat(2001), 5))).toHaveLength(2000)
  expect(readData(bytes(JSON.stringify({ text: 'a'.repeat(9000) })))).toHaveLength(2000)
})

test('data that is no message is dropped', () => {
  for (const text of ['', '{', 'null', '[]', '{}', '{"text":5}']) expect(readData(bytes(text))).toBeNull()
})
