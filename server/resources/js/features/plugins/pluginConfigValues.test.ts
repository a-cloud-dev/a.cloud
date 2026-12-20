import { expect, test } from 'vitest'
import type { PluginConfigFieldView } from '@/types/api'
import { initialPluginValues } from './pluginConfigValues'

const field = (key: string, fieldType: PluginConfigFieldView['fieldType'], defaultValue: string | null): PluginConfigFieldView => ({
  key, fieldType, defaultValue, label: key, required: false, options: [], hasValue: false,
})

test('applies manifest defaults without replacing saved values or populating secrets', () => {
  const fields = [
    field('enabled', 'boolean', 'false'),
    field('mode', 'select', 'local'),
    field('secret', 'secret', 'hidden'),
    field('other', 'text', null),
  ]
  expect(initialPluginValues(fields, { enabled: 'true' })).toEqual({ enabled: 'true', mode: 'local' })
})
