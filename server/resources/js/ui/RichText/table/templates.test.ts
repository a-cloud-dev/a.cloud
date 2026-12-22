import { describe, expect, test } from 'vitest'
import { TABLE_TEMPLATES, backgroundFor } from './templates'

describe('table templates', () => {
  const banded = TABLE_TEMPLATES.find((template) => template.id === 'banded')

  test('colours the header row and every second body row', () => {
    expect(banded).toBeDefined()
    if (!banded) return
    expect([0, 1, 2, 3, 4].map((row) => backgroundFor(banded, row))).toEqual(['#d2e3fc', null, '#f1f3f4', null, '#f1f3f4'])
  })

  test('the plain template colours nothing', () => {
    const plain = TABLE_TEMPLATES[0]
    expect(plain && [0, 1, 2].map((row) => backgroundFor(plain, row))).toEqual([null, null, null])
  })
})
