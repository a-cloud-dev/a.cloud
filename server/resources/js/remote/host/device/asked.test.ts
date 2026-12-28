import { expect, test } from 'vitest'
import { DEVICE_MESSAGE_BYTES, DEVICE_NAME_CHARS, DEVICE_SENTENCE_CHARS, DEVICE_STORE_BYTES, DEVICE_STORE_VALUES, DEVICE_VALUE_BYTES } from '../../limits.ts'
import { askedChange, askedName, askedNames, askedPrefix, askedSentence } from './asked.ts'
import { usageAfter } from './contents.ts'
import { StoreRefused } from './refused.ts'

const codeOf = (work: () => unknown): string => {
  try {
    work()
  } catch (cause) {
    return cause instanceof StoreRefused ? cause.code : 'another error'
  }
  return 'nothing refused'
}

const bytes = (length: number) => new Uint8Array(length)

test('a name is a whole text of a bounded length, whatever it says', () => {
  for (const name of ['__proto__', 'constructor', '../other', 'keys/a b', '\u0000', 'ä'.repeat(DEVICE_NAME_CHARS), '😀']) expect(askedName(name)).toBe(name)
  for (const name of ['', 'a'.repeat(DEVICE_NAME_CHARS + 1), '\ud800', 7, null, ['a'], { toString: () => 'a' }]) expect(codeOf(() => askedName(name))).toBe('invalid')
})

test('several names are asked for once each and an empty prefix means all', () => {
  expect(askedNames(['b', 'a', 'b'])).toEqual(['b', 'a'])
  expect(codeOf(() => askedNames('ab'))).toBe('invalid')
  expect(askedPrefix('')).toBe('')
  expect(codeOf(() => askedPrefix('\udfff'))).toBe('invalid')
})

test('a change says nothing about another person or app and names each value once', () => {
  expect(askedChange({ put: [['__proto__', bytes(1)]], delete: ['a'] })).toEqual({ put: [['__proto__', bytes(1)]], delete: ['a'] })
  for (const change of [null, { put: [] }, { put: [['a', 'text']], delete: [] }, { put: [['a', bytes(1)]], delete: ['a'] }, { put: [['a', bytes(1)], ['a', bytes(2)]], delete: [] }, { put: [], delete: [], person: 2 }, { put: [], delete: [], app: 'notes' }]) expect(codeOf(() => askedChange(change))).toBe('invalid')
})

test('a value and a message have a limit', () => {
  const full = bytes(DEVICE_VALUE_BYTES)
  const many = Array.from({ length: DEVICE_MESSAGE_BYTES / DEVICE_VALUE_BYTES }, (_, index) => [`v${index}`, full])
  expect(askedChange({ put: many, delete: [] }).put).toHaveLength(16)
  expect(codeOf(() => askedChange({ put: [...many, ['more', bytes(1)]], delete: [] }))).toBe('too-large')
  expect(codeOf(() => askedChange({ put: [['a', bytes(DEVICE_VALUE_BYTES + 1)]], delete: [] }))).toBe('too-large')
})

test('a store that is full takes nothing more but still lets go', () => {
  const full = { bytes: DEVICE_STORE_BYTES, count: 3 }
  expect(codeOf(() => usageAfter(full, [], [['a', bytes(1)]]))).toBe('full')
  expect(codeOf(() => usageAfter({ bytes: 0, count: DEVICE_STORE_VALUES }, [], [['a', bytes(1)]]))).toBe('full')
  expect(usageAfter(full, [100], [['a', bytes(99)]])).toEqual(full)
  expect(usageAfter({ bytes: DEVICE_STORE_BYTES + 5, count: 3 }, [10], [])).toEqual({ bytes: DEVICE_STORE_BYTES - 5, count: 2 })
})

test('a sentence before the sign-out is one line of plain text or nothing', () => {
  for (const sentence of [null, 'Ohne Schlüssel gehen alte Nachrichten verloren.', '<b>bold</b>', 'a'.repeat(DEVICE_SENTENCE_CHARS)]) expect(askedSentence(sentence)).toBe(sentence)
  for (const sentence of ['', '  ', 'a'.repeat(DEVICE_SENTENCE_CHARS + 1), 'one\ntwo', 'a\u2028b', 'a\u202eb', 'a\u2067b', '\ud800', 7, undefined]) expect(codeOf(() => askedSentence(sentence))).toBe('invalid')
})
