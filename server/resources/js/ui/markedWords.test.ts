import { describe, expect, test } from 'vitest'
import { splitAtWords } from './markedWords'

const marked = (text: string, words: string[]) => splitAtWords(text, words).map((piece) => (piece.marked ? `[${piece.text}]` : piece.text)).join('')

describe('words set off in a text', () => {
  test('are found where they begin a word, whatever their case', () => {
    expect(marked('Berth plan: the berthing of the Ferry, rebirth', ['berth', 'ferry'])).toBe('[Berth] plan: the [berth]ing of the [Ferry], rebirth')
  })

  test('are words and not patterns, the longest first, also with letters beyond a to z', () => {
    expect(marked('C++ (draft) Überfahrt', ['c++', '(draft', 'über', 'ü'])).toBe('[C++] [(draft]) [Über]fahrt')
  })

  test('leave a text alone without words', () => {
    expect([marked('Harbour', []), marked('Harbour', ['  '])]).toEqual(['Harbour', 'Harbour'])
  })
})
