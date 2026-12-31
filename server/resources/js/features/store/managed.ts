import type { Formatter, MessageKey, Translator } from '@/i18n'
import type { ManagementRefusalCode } from '@/types/api'

type Errors = Readonly<Record<string, string>>

const SENTENCES: Readonly<Record<ManagementRefusalCode, MessageKey>> = {
  managed: 'store.managed.managed',
  in_set: 'store.managed.inSet',
  not_taken: 'store.managed.notTaken',
  needs_takeover: 'store.managed.needsTakeover',
  needs_allowance: 'store.managed.needsAllowance',
  distrusted: 'store.managed.distrusted',
  needs_approval: 'store.managed.needsApproval',
  stopped: 'store.managed.stopped',
  withdrawn: 'store.managed.withdrawn',
}

const isCode = (code: string | undefined): code is ManagementRefusalCode => code !== undefined && Object.hasOwn(SENTENCES, code)

export const isOfManagement = (errors: Errors): boolean => isCode(errors.management)

export function managedSentence(t: Translator, format: Formatter, errors: Errors): string | null {
  const code = errors.management
  if (!isCode(code)) return null
  const by = errors.by === undefined || errors.by === '' ? t('store.managed.anAdministrator') : errors.by
  return t(SENTENCES[code], { ...errors, by, day: format.date(Number(errors.at ?? 0)) })
}

export const managedPath = (id: string, what: 'emergency' | 'management'): string => `/admin/apps/${encodeURIComponent(id)}/${what}`
