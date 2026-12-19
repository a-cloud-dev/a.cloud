import { describe, expect, test } from 'vitest'
import type { PluginEditorView } from '@/types/api'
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

  test('dispatches plugin-handled filetypes to the installed editor plugin', () => {
    const mdEditor: PluginEditorView = {
      pluginId: 'markdown-pro',
      pluginVersion: '1.0.0',
      id: 'markdown',
      title: 'Markdown Pro',
      extensions: ['.md', '.markdown'],
      mimeTypes: ['text/markdown'],
      mode: 'canvas',
      entry: 'assets/editor.html',
      iconUrl: '/plugin-assets/markdown-pro/1.0.0/assets/icon.svg',
      capabilities: ['view', 'edit'],
      access: { state: 'available' },
    }
    expect(entryHref(entryOf({ id: 9, name: 'notes.md', mime: 'text/markdown' }), [mdEditor])).toBe('/files/9/edit/markdown-pro')
  })
})
