import type { PluginConfigFieldView } from '@/types/api'

export function initialPluginValues(fields: PluginConfigFieldView[], values: Record<string, string>): Record<string, string> {
  const result = { ...values }
  for (const field of fields) {
    if (result[field.key] === undefined && field.defaultValue !== null && field.fieldType !== 'secret') {
      result[field.key] = field.defaultValue
    }
  }
  return result
}
