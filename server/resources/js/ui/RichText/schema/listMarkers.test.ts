import { describe, expect, test } from 'vitest'
import { computeMarkers, formatCounter, type ListEntry } from './listMarkers'

const ordered = (level = 0, numId: number | null = 1): ListEntry => ({ key: '', level, list: { numId, level, kind: 'ordered', format: 'decimal', text: level === 0 ? '%1.' : '%1.%2.' } })

describe('list markers', () => {
  test('counts items and restarts deeper levels', () => {
    expect(computeMarkers([ordered(0), ordered(1), ordered(1), ordered(0), ordered(1)])).toEqual(['1.', '1.1.', '1.2.', '2.', '2.1.'])
  })

  test('continues a numbered list after an interruption when it has an id', () => {
    expect(computeMarkers([ordered(0, 7), null, ordered(0, 7)])).toEqual(['1.', null, '2.'])
  })

  test('starts a new unnumbered list after an interruption', () => {
    expect(computeMarkers([ordered(0, null), null, ordered(0, null)])).toEqual(['1.', null, '1.'])
  })

  test('formats letters and roman numerals', () => {
    expect(formatCounter('lowerLetter', 27)).toBe('aa')
    expect(formatCounter('upperRoman', 14)).toBe('XIV')
  })

  test('shows a plain bullet for private-use glyphs', () => {
    expect(computeMarkers([{ key: '', level: 0, list: { numId: 2, level: 0, kind: 'bullet', format: 'bullet', text: '' } }])).toEqual(['•'])
  })
})
