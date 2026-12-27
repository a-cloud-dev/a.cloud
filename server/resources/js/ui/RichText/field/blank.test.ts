import { expect, test } from 'vitest'
import type { DocNode } from '../model/wire'
import { isBlank } from './blank'

const doc = (...content: DocNode[]): DocNode => ({ type: 'doc', content })
const line = (...content: DocNode[]): DocNode => ({ type: 'paragraph', content })

test('a text without a word is blank', () => {
  expect(isBlank(doc({ type: 'heading' }))).toBe(true)
  expect(isBlank(doc({ type: 'paragraph' }, line({ type: 'text', text: '  ' }, { type: 'hardBreak' }, { type: 'tab' })))).toBe(true)
})

test('a text with a word is not blank', () => {
  expect(isBlank(doc(line(), line({ type: 'text', text: 'a' })))).toBe(false)
})

test('what is shown without a word is kept', () => {
  for (const type of ['image', 'mention', 'status']) expect(isBlank(doc(line({ type }))), type).toBe(false)
  for (const type of ['table', 'appBlock']) expect(isBlank(doc({ type })), type).toBe(false)
})
