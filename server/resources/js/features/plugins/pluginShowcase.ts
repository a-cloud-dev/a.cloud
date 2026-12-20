import type { MessageKey } from '@/i18n'
import type { PluginCatalogItemView } from '@/types/api'

const categoryLabels = new Map<string, MessageKey>([
  ['core', 'admin.store.category.core'],
  ['engineering', 'admin.store.category.engineering'],
  ['editors', 'admin.store.category.editors'],
  ['knowledge', 'admin.store.category.knowledge'],
])

export function categoryLabel(category: string) {
  return categoryLabels.get(category)
}

function languageValue<T>(translations: Record<string, T> | undefined, locale: string): T | undefined {
  if (!translations) return undefined
  const exact = locale.toLowerCase()
  const language = exact.split('-')[0] ?? exact
  const entries = Object.entries(translations)
  const match = (key: string) => entries.find(([entry]) => entry.toLowerCase() === key)?.[1]
  const family = (key: string) => entries.find(([entry]) => entry.toLowerCase().startsWith(`${key}-`))?.[1]
  return match(exact) ?? match(language) ?? family(language) ?? match('en') ?? family('en') ?? entries[0]?.[1]
}

export function pluginDescription(item: PluginCatalogItemView, locale: string): string {
  return languageValue(item.descriptions, locale) ?? item.description
}

export function releaseNotes(entries: Record<string, string[]>, locale: string): string[] {
  return languageValue(entries, locale) ?? []
}

function itemOrigin(item: PluginCatalogItemView) {
  if (item.builtin) return 'builtin'
  return item.registryId ? `registry:${item.registryId}` : 'installed'
}

export function pluginDetailsUrl(section: string, item: PluginCatalogItemView): string {
  const match = new URL(section, 'http://local')
  match.searchParams.set('app', item.id)
  match.searchParams.set('source', itemOrigin(item))
  return `${match.pathname}?${match.searchParams}`
}

export function pluginFromUrl(url: string, installed: PluginCatalogItemView[], catalog: PluginCatalogItemView[]) {
  const { searchParams } = new URL(url, 'http://local')
  const id = searchParams.get('app')
  const source = searchParams.get('source')
  if (!id) return { requested: false }
  const sources = searchParams.get('view') === 'installed' ? [...installed, ...catalog] : [...catalog, ...installed]
  const item = sources.find((match) => match.id === id && (!source || itemOrigin(match) === source))
  return { requested: true, item }
}
