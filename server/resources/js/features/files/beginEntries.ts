import type { FileEntry } from '@/types/api'
import { begin, byKind, offers, type Giving } from '@/features/beginning/light'
import { httpApi } from '@/http/client'
import type { Translator } from '@/i18n'
import type { MenuEntry } from '@/ui/Menu'
import { placeNow } from '@/ui/dom/address'
import { pluginGlyph } from '@/ui/pluginIcons'

const givingOf = (t: Translator, entries: readonly FileEntry[]): Giving => ({
  from: { app: null, name: t('app.files'), icon: 'folder', address: placeNow() },
  needsTab: () => false,
  file: async (node) => entries.find(({ id }) => id === node) ?? httpApi.entry(node),
})

export function beginEntries(t: Translator, entries: readonly FileEntry[]): MenuEntry[] {
  const [first] = entries
  if (!first || entries.some(({ isDir, trashedAt }) => isDir || trashedAt !== null)) return []
  const given = { title: entries.length === 1 ? first.name : undefined, files: entries.map(({ id }) => ({ node: id })) }
  return byKind(offers({ with: given }, null)).flatMap((kind) => {
    const offer = kind[0]?.offer
    return offer ? [{ id: `begin:${offer.what}`, label: offer.name, icon: pluginGlyph(offer.icon), onSelect: () => begin(kind, given, givingOf(t, entries)) }] : []
  })
}
