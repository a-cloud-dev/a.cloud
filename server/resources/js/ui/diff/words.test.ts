import { describe, expect, test } from 'vitest'
import { diffWords } from './words'

const read = (before: string, after: string) => diffWords(before, after).map((part) => (part.kind === 'same' ? part.text : `[${part.kind === 'added' ? '+' : '-'}${part.text}]`)).join('')

describe('two texts word by word', () => {
  test('marks a replaced word as removed and added', () => {
    expect(read('The pier is closed today.', 'The pier is open today.')).toBe('The pier is [-closed][+open] today.')
  })

  test('marks words that came and went, keeping the lines', () => {
    expect(read('Berth one\nBerth two', 'Berth one\nand a half\nBerth two')).toBe('Berth one\n[+and a half\n]Berth two')
    expect(read('keep this old part', 'keep this part')).toBe('keep this [-old ]part')
  })

  test('leaves equal texts alone and takes empty ones', () => {
    expect(diffWords('same', 'same')).toEqual([{ kind: 'same', text: 'same' }])
    expect(read('', 'new text')).toBe('[+new text]')
    expect(read('old', '')).toBe('[-old]')
    expect(diffWords('', '')).toEqual([])
  })

  test('shows two long texts that share nothing as one removal and one addition', () => {
    const before = Array.from({ length: 4000 }, (_, index) => `a${index}`).join(' ')
    const after = Array.from({ length: 4000 }, (_, index) => `b${index}`).join(' ')
    const started = performance.now()

    expect(diffWords(before, after).map((part) => part.kind)).toEqual(['removed', 'added'])
    expect(performance.now() - started).toBeLessThan(2000)
  })
})
