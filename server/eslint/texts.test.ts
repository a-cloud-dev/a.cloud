import { expect, test } from 'vitest'
import { unusedTexts } from './texts.ts'

test('a text is used by its name, as a plural or put together', () => {
  const keys = ['a.b', 'a.n.one', 'a.n.other', 'kind.x.short', 'kind.x', 'gone.a']

  expect(unusedTexts(["t('a.b')", "tn('a.n', 2)", 't(`${id}.short`)', 't(`kind.${id}`)'], keys)).toEqual(['gone.a'])
})

test('every text is said somewhere', () => {
  expect(unusedTexts()).toEqual([])
})
