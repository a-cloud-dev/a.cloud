import { describe, expect, it } from 'vitest'
import type { PluginConfigFieldView } from '@/types/api'
import { changedSettings } from './AppSettings'

const field = (key: string, fieldType: PluginConfigFieldView['fieldType']): PluginConfigFieldView => ({ key, label: key, fieldType, required: false, defaultValue: null, options: [], hasValue: true })

const fields = [field('address', 'url'), field('token', 'secret')]

describe('changedSettings', () => {
  it('sends only what was changed', () => {
    expect(changedSettings(fields, { address: 'https://a.example' }, { address: 'https://a.example' })).toEqual({})
    expect(changedSettings(fields, { address: 'https://a.example' }, { address: 'https://b.example' })).toEqual({ address: 'https://b.example' })
  })

  it('keeps a stored secret when its field is left empty', () => {
    expect(changedSettings(fields, {}, { token: '' })).toEqual({})
    expect(changedSettings(fields, {}, { token: 'next' })).toEqual({ token: 'next' })
  })
})
