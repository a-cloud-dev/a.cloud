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

export function refusalOf(errors: Readonly<Record<string, string>>): Refusal | null {
  const found = Object.entries(errors)
  if (found.length === 0) return null
  const [first] = found
  return { message: WHY[first?.[0] ?? ''] ?? 'store.refused.unknown', details: found.map(([field, reason]) => `${field}: ${reason}`).join('\n') }
}
