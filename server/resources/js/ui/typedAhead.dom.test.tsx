import { beforeEach, expect, test } from 'vitest'
import { beginSeeking, sought, typeAhead } from './typedAhead'

beforeEach(() => document.body.replaceChildren())

const keep = (letters: string) => [...letters].forEach(typeAhead)

test('letters kept in a surface stand before those that were typed after them, in whatever order they come', () => {
  beginSeeking(false)
  sought.set('bour')
  keep('har')
  expect(sought.get()).toBe('harbour')
})

test('a search begins empty', () => {
  sought.set('old')
  beginSeeking(false)
  expect(sought.get()).toBe('')
})

test('a page with a search of its own gets them into its field, in place of what was marked there', () => {
  const field = document.createElement('input')
  field.value = 'old'
  document.body.append(field)
  field.focus()
  field.setSelectionRange(0, 3)
  beginSeeking(true)
  keep('har')
  expect(field.value).toBe('har')
  expect(sought.get()).toBe('')
  field.blur()
  keep('bour')
  expect(field.value).toBe('har')
})
