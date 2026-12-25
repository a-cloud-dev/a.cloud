import type { MessageKey, Translator } from '@/i18n'
import { serverError } from '@/i18n/serverErrors'

export type RuleErrors = Partial<Record<string, string>>

const MESSAGES = {
  name: 'admin.permissions.error.name',
  description: 'admin.permissions.error.description',
  actions: 'admin.permissions.error.actions',
  principal: 'admin.permissions.error.principal',
  scope: 'admin.permissions.error.scope',
  condition: 'admin.permissions.error.condition',
} satisfies Record<string, MessageKey>

export function errorAt(t: Translator, errors: RuleErrors, field: keyof typeof MESSAGES): string | null {
  return errors[field] ? t(MESSAGES[field]) : null
}

export function errorsElsewhere(t: Translator, errors: RuleErrors): string[] {
  return Object.entries(errors).flatMap(([field, code]) => (field in MESSAGES ? [] : (serverError(t, code) ?? [])))
}
