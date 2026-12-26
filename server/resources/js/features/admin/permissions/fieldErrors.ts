import type { MessageKey, Translator } from '@/i18n'

const MESSAGES = {
  name: 'admin.permissions.error.name',
  description: 'admin.permissions.error.description',
  actions: 'admin.permissions.error.actions',
  principal: 'admin.permissions.error.principal',
  scope: 'admin.permissions.error.scope',
  condition: 'admin.permissions.error.condition',
} satisfies Record<string, MessageKey>

type Field = keyof typeof MESSAGES

export function ruleErrors(t: Translator, error: (field: string) => string | null): Record<Field, string | null> {
  const at = (field: Field) => (error(field) === null ? null : t(MESSAGES[field]))
  return { name: at('name'), description: at('description'), actions: at('actions'), principal: at('principal'), scope: at('scope'), condition: at('condition') }
}
