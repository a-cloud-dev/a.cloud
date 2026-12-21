import { expect, test } from 'vitest'
import { canWriteContents, contentsOptions } from './contents'

test('builds native table of contents options and rejects invalid bounds', () => {
  const base = { title: '  ', levels: 3, pageNumbers: false, hyperlinks: true }
  expect(contentsOptions(base, 'Contents')).toEqual({ ...base, title: 'Contents' })
  expect(contentsOptions({ ...base, title: '  Report map ' }, 'Contents')?.title).toBe('Report map')
  expect(contentsOptions({ ...base, levels: 10 }, 'Contents')).toBeNull()
  expect(contentsOptions({ ...base, levels: 1.5 }, 'Contents')).toBeNull()
  expect(contentsOptions({ ...base, title: 'x'.repeat(1025) }, 'Contents')).toBeNull()
})

test('insertion is solo only and cannot overwrite a selection', () => {
  expect(canWriteContents(false, false, '', 0)).toBe(true)
  expect(canWriteContents(true, false, '', 0)).toBe(false)
  expect(canWriteContents(false, true, '', 0)).toBe(false)
  expect(canWriteContents(false, false, 'existing text', 0)).toBe(false)
  expect(canWriteContents(false, false, '', 1)).toBe(false)
})
