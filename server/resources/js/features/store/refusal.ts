import type { MessageKey } from '@/i18n'

export type Refusal = { message: MessageKey; details: string }

const WHY: Readonly<Record<string, MessageKey>> = {
  plugin: 'store.refused.package',
  manifest: 'store.refused.package',
  migrations: 'store.refused.data',
  generation: 'store.refused.server',
  capability: 'store.refused.rights',
  revision: 'store.refused.changed',
}

const OTHER_SHAPE = 'signature differs from the platform'

export function refusalOf(errors: Readonly<Record<string, string>>): Refusal | null {
  const found = Object.entries(errors)
  if (found.length === 0) return null
  const [field, reason] = found[0] ?? ['', '']
  const message = reason.includes(OTHER_SHAPE) ? 'store.refused.outdated' : (WHY[field] ?? 'store.refused.unknown')
  return { message, details: found.map(([field, reason]) => `${field}: ${reason}`).join('\n') }
}
