import { describe, expect, test } from 'vitest'
import { translatorFor } from '@/i18n'
import { projectEditors, texTemplates } from './texProject'

describe('TeX project creation', () => {
  test('offers writable, available project editors and supports older TeX packages', () => {
    const editor = {
      pluginId: 'diagram', pluginVersion: '1', id: 'dot', title: 'Dot', extensions: ['.dot'],
      mimeTypes: [], mode: 'canvas' as const, entry: 'editor.html', iconUrl: null,
      capabilities: ['edit'], access: { state: 'available' as const },
    }
    const project = { ...editor, templates: [{ id: 'new', label: 'New', folder: 'Graphs', main: 'main.dot' }] }
    const legacy = { ...editor, pluginId: 'tex' }
    expect(projectEditors()).toEqual([])
    expect(projectEditors([
      editor, legacy, project, { ...project, capabilities: ['view'] },
      { ...project, access: { state: 'zoneRestricted', requiredZone: 'corp', zoneLabel: 'Corp' } },
    ])).toEqual([legacy, project])
  })

  test('offers localized templates in both supported languages', () => {
    expect(texTemplates).toEqual(['blank', 'article', 'journal', 'thesis'])
    for (const locale of ['en', 'de'] as const) {
      const t = translatorFor(locale)
      for (const template of texTemplates) expect(t(`files.tex.${template}`)).not.toBe(`files.tex.${template}`)
    }
  })
})
