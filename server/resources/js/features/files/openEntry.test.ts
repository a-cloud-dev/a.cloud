import { describe, expect, test } from 'vitest'
import { entryOf } from '@/test-utils'
import { entryHref } from './openEntry'

describe('entryHref', () => {
  test('folders retain their folder route even with a file extension', () => {
    expect(entryHref(entryOf({ id: 42, name: 'folder.docx', isDir: true }))).toBe('/files/folders/42')
  })

  test('other files open in the Drive viewer', () => {
    expect(entryHref(entryOf({ id: 42, name: 'photo.png' }))).toBe('/files/search?q=photo.png&open=42')
    expect(entryHref(entryOf({ id: 42, name: 'report.docx' }))).toBe('/files/search?q=report.docx&open=42')
  })
})
