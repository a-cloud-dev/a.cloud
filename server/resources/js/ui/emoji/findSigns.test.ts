import { expect, test } from 'vitest'
import { findSigns } from './findSigns'

const signs = (typed: string) => findSigns(typed, 'en').map(({ sign }) => sign)

test('without words all of them stand there, the usual ones first', () => {
  expect(signs('').slice(0, 3)).toEqual(['👍', '❤️', '😂'])
})

test('a sign is found by its name in either language and by its short name', () => {
  expect(signs('rocket')[0]).toBe('🚀')
  expect(signs('rakete')[0]).toBe('🚀')
  expect(signs(':tada:')[0]).toBe('🎉')
  expect(signs('+1')[0]).toBe('👍')
  expect(signs('käfer')).toEqual(['🐛'])
  expect(signs('kafer')).toEqual(['🐛'])
})

test('several words narrow it, and nothing is said to be nothing', () => {
  expect(signs('heart blue')).toEqual(['💙'])
  expect(signs('qqq')).toEqual([])
})

test('names come in the language of the person', () => {
  expect(findSigns('rocket', 'de')).toEqual([{ sign: '🚀', name: 'Rakete' }])
})
