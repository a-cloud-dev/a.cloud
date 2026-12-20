import { describe, expect, test } from 'vitest'
import { translatorFor } from '@/i18n'
import { canCreateTexProject, texTemplates } from './texProject'

describe('TeX project creation', () => {
  test('is offered only when the TeX editor is installed', () => {
    expect(canCreateTexProject()).toBe(false)
    expect(canCreateTexProject([{ pluginId: 'other' }])).toBe(false)
    expect(canCreateTexProject([{ pluginId: 'other' }, { pluginId: 'tex' }])).toBe(true)
  })

  test('offers localized templates in both supported languages', () => {
    expect(texTemplates).toEqual(['blank', 'article', 'journal', 'thesis'])
    for (const locale of ['en', 'de'] as const) {
      const t = translatorFor(locale)
      for (const template of texTemplates) expect(t(`files.tex.${template}`)).not.toBe(`files.tex.${template}`)
    }
  })
})
