import { describe, expect, test } from 'vitest'
import { de, en, type MessageKey } from './messages'
import { interpolate, translate, translatePlural } from '.'

const placeholders = (text: string): string[] => [...text.matchAll(/\{(\w+)\}/g)].map((match) => match[1] ?? '').sort()

describe('catalogues', () => {
  const isKey = (key: string): key is MessageKey => key in en
  const keys = Object.keys(en).filter(isKey)

  test('german keeps the placeholders of the english text', () => {
    for (const key of keys) expect(placeholders(de[key]), key).toEqual(placeholders(en[key]))
  })

  test('every plural has both forms', () => {
    for (const key of keys) {
      if (key.endsWith('.other')) expect(keys, key).toContain(key.replace(/\.other$/, '.one'))
    }
  })

  test('plurals follow the locale rules', () => {
    expect(translatePlural('en', 'selection.count', 1)).toBe('1 selected')
    expect(translatePlural('de', 'selection.count', 3)).toBe('3 ausgewählt')
    expect(translatePlural('de', 'files.dragLabel', 1)).toBe('1 Element')
  })

  test('numbers are formatted per locale and unknown params stay visible', () => {
    expect(interpolate('{n} files', { n: 12345 }, 'de')).toBe('12.345 files')
    expect(interpolate('{x}', {}, 'en')).toBe('{x}')
    expect(translate('de', 'common.cancel')).toBe('Abbrechen')
  })

  test('german uses the informal address', () => {
    const formal = keys.filter((key) => /\b(Sie|Ihr|Ihre|Ihnen|Ihrem)\b/.test(de[key]))
    expect(formal).toEqual([])
  })
})
