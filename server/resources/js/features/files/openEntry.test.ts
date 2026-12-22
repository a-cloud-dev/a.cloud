import { describe, expect, test } from 'vitest'
import { entryOf } from '@/test-utils'
import { entryHref } from './openEntry'

describe('entryHref', () => {
  test.each(['report.docx', 'budget.XLSX', 'slides.pptx', 'file.docm', 'file.xlsm', 'file.pptm', 'scan.pdf'])('opens %s in the office editor', (name) => {
    expect(entryHref(entryOf({ id: 42, name }))).toBe('/office/42')
  })

  test('folders retain their folder route even with an office extension', () => {
    expect(entryHref(entryOf({ id: 42, name: 'folder.docx', isDir: true }))).toBe('/files/folders/42')
  })

  test('other files open in the Drive viewer', () => {
    expect(entryHref(entryOf({ id: 42, name: 'photo.png' }))).toBe('/files/search?q=photo.png&open=42')
  })
})
