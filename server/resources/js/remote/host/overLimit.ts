import type { OverLimit } from '@a-cloud/ui/check'

export function createOverLimit(plugin: { id: string; development?: string | null }): (over: OverLimit) => void {
  const told = new Set<string>()
  return ({ type, prop, length, limit, is }) => {
    const place = `${type}.${prop}`
    if (!plugin.development || told.has(place)) return
    told.add(place)
    console.warn(`plugin ${plugin.id}: ${place} has ${length} ${is === 'text' ? 'characters' : 'entries'}, a page shows ${limit}. A person sees it shortened, acloud-plugin check refuses it.`)
  }
}
