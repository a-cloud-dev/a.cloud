import { expect, test } from 'vitest'
import { findSigns } from './findSigns'
import { SIGNS } from './signs'

const signs = (typed: string) => findSigns(typed, 'en').map(({ sign }) => sign)

test('without words all of them stand there, the usual ones first', () => {
  expect(signs('').slice(0, 3)).toEqual(['👍', '❤️', '😂'])
})

test('a sign is found by its name in either language and by its short name', () => {
  expect(signs('rocket')[0]).toBe('🚀')
  expect(signs('rakete')[0]).toBe('🚀')
  expect(signs(':tada:')[0]).toBe('🎉')
  expect(signs('+1')[0]).toBe('👍')
  expect(signs('käfer')).toEqual(['🐛', '🐞'])
  expect(signs('kafer')).toEqual(['🐛', '🐞'])
})

test('several words narrow it, and nothing is said to be nothing', () => {
  expect(signs('heart blue')).toEqual(['💙'])
  expect(signs('qqq')).toEqual([])
})

test('names come in the language of the person', () => {
  expect(findSigns('rocket', 'de')).toEqual([{ sign: '🚀', name: 'Rakete' }])
})

test('every sign stands once, with a short name of its own and words in both languages', () => {
  const codes = SIGNS.flatMap((one) => one.codes)
  expect(new Set(SIGNS.map((one) => one.sign)).size).toBe(SIGNS.length)
  expect(new Set(codes).size).toBe(codes.length)
  expect(SIGNS.filter((one) => one.en === '' || one.de === '' || one.codes[0] === '')).toEqual([])
})

test('every sign is found first or nearly first by its name in both languages', () => {
  const lost = SIGNS.flatMap((one) =>
    [one.en, one.de].flatMap((words) => {
      const [name = ''] = words.split(', ')
      return signs(name).slice(0, 8).includes(one.sign) ? [] : [name]
    }),
  )
  expect(lost).toEqual([])
})

test.each([['squid', '🦑'], ['octopus', '🐙'], ['Tintenfisch', '🦑'], ['Krake', '🐙'], ['dog', '🐶'], ['Hund', '🐶']])('%s is found', (word, sign) => {
  expect(signs(word)).toContain(sign)
})
