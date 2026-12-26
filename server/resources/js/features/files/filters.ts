import type { FileEntry } from '@/types/api'
import { fileKind, type FileKind } from '@/ui/fileKind'

export type KindFilter = 'folder' | 'doc' | 'sheet' | 'slides' | 'pdf' | 'image' | 'video' | 'audio' | 'archive'
export type ModifiedFilter = 'today' | 'week' | 'month' | 'year'

export type Filters = {
  kind: KindFilter | null
  owner: number | null
  modified: ModifiedFilter | null
  place: string | null
  name: string
}

export const noFilters: Filters = { kind: null, owner: null, modified: null, place: null, name: '' }

export const KIND_OPTIONS: readonly KindFilter[] = ['folder', 'doc', 'sheet', 'slides', 'pdf', 'image', 'video', 'audio', 'archive']
export const MODIFIED_OPTIONS: readonly ModifiedFilter[] = ['today', 'week', 'month', 'year']

const DAY = 86_400
const WINDOW: Record<ModifiedFilter, number> = { today: DAY, week: 7 * DAY, month: 30 * DAY, year: 365 * DAY }

export function isFiltering(filters: Filters): boolean {
  return filters.kind !== null || filters.owner !== null || filters.modified !== null || filters.place !== null || filters.name !== ''
}

function matchesKind(entry: FileEntry, kind: KindFilter): boolean {
  const actual: FileKind = fileKind(entry.mime, entry.name, entry.isDir)
  return kind === 'doc' ? actual === 'doc' || actual === 'text' : actual === kind
}

export function applyFilters(entries: readonly FileEntry[], filters: Filters, now: number): FileEntry[] {
  if (!isFiltering(filters)) return [...entries]
  const wanted = filters.name.toLowerCase()
  return entries.filter((entry) => {
    if (!entry.name.toLowerCase().includes(wanted)) return false
    if (filters.kind !== null && !matchesKind(entry, filters.kind)) return false
    if (filters.owner !== null && entry.owner.id !== filters.owner) return false
    if (filters.place !== null && placeKey(entry) !== filters.place) return false
    if (filters.modified !== null && now - entry.modifiedAt > WINDOW[filters.modified]) return false
    return true
  })
}

export function placeKey(entry: FileEntry): string | null {
  const place = entry.place
  if (!place) return null
  return place.kind === 'folder' || place.kind === 'team' ? `${place.kind}:${place.id ?? ''}` : place.kind
}

export function placesOf(entries: readonly FileEntry[]): { key: string; name: string }[] {
  const seen = new Map<string, string>()
  for (const entry of entries) {
    const key = placeKey(entry)
    if (key !== null && entry.place) seen.set(key, entry.place.name)
  }
  return [...seen].map(([key, name]) => ({ key, name })).sort((a, b) => a.name.localeCompare(b.name))
}

export function ownersOf(entries: readonly FileEntry[]): { id: number; name: string }[] {
  const seen = new Map<number, string>()
  for (const entry of entries) seen.set(entry.owner.id, entry.owner.displayName)
  return [...seen].map(([id, name]) => ({ id, name })).sort((a, b) => a.name.localeCompare(b.name))
}
