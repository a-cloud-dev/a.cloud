import type { MessageKey } from '@/i18n'
import { shownErrors } from '@/i18n/serverErrors'
import type { StoreOutdatedRefusal } from '@/types/api'
import { isOfManagement } from './managed'

export type Refusal = { message: MessageKey; app?: string; details: string; managed?: Readonly<Record<string, string>> }

const WHY: Readonly<Record<string, MessageKey>> = {
  plugin: 'store.refused.package',
  manifest: 'store.refused.package',
  migrations: 'store.refused.data',
  generation: 'store.refused.server',
  capability: 'store.refused.rights',
  revision: 'store.refused.changed',
  token: 'store.refused.token',
}

const NEEDS_UPDATE: keyof StoreOutdatedRefusal = 'needsUpdate'

export function refusalOf(errors: Readonly<Record<string, string>>): Refusal | null {
  const found = shownErrors(errors).filter(([field]) => field !== NEEDS_UPDATE)
  const app = errors[NEEDS_UPDATE]
  if (found.length === 0 && app === undefined) return null
  const details = found.map(([field, reason]) => `${field}: ${reason}`).join('\n')
  if (isOfManagement(errors)) return { message: 'store.refused.unknown', details, managed: errors }
  if (app !== undefined) return { message: 'store.refused.outdated', app, details }
  return { message: WHY[found[0]?.[0] ?? ''] ?? 'store.refused.unknown', details }
}
