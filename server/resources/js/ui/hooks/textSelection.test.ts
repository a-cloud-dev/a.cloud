import { describe, expect, test } from 'vitest'
import { inserted, prefixed, wrapped } from './textSelection'

const field = (value: string, selectionStart: number, selectionEnd = selectionStart) => ({ value, selectionStart, selectionEnd })

describe('formatting the selection', () => {
  test('bold wraps the selection and keeps it selected', () => {
    expect(wrapped(field('make it loud', 8, 12), '**', '**', 'bold')).toEqual({ value: 'make it **loud**', start: 10, end: 14 })
  })

  test('without a selection a sample word is inserted and selected', () => {
    expect(wrapped(field('Hi ', 3), '*', '*', 'emphasis')).toEqual({ value: 'Hi *emphasis*', start: 4, end: 12 })
  })

  test('a list or quote marks every line the selection touches', () => {
    expect(prefixed(field('one\ntwo\nthree', 5, 9), '- ').value).toBe('one\n- two\n- three')
    expect(prefixed(field('one', 1), '> ')).toEqual({ value: '> one', start: 0, end: 3 })
  })

  test('a picture replaces the selection and the caret goes behind it', () => {
    expect(inserted(field('see here', 4, 8), '![a.png](inline:1)')).toEqual({ value: 'see ![a.png](inline:1)', start: 22, end: 22 })
  })
})
