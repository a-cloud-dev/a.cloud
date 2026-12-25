import type { Crumb, EntryPage, FileEntry } from '@/types/api'

export type EntryRows = FileEntry[] | EntryPage
export type FilesProps = { folder?: FileEntry; crumbs?: Crumb[]; entries?: EntryRows }
export type EntryUpdate = (entry: FileEntry) => FileEntry | null

function isEntry(value: unknown): value is FileEntry {
  return typeof value === 'object' && value !== null && 'id' in value && 'name' in value && 'isDir' in value
}

function entryList(value: unknown): FileEntry[] | undefined {
  return Array.isArray(value) && value.every(isEntry) ? value : undefined
}

export function rowsOf(value: unknown): FileEntry[] | undefined {
  if (typeof value === 'object' && value !== null && 'data' in value) return entryList(value.data)
  return entryList(value)
}

function patched(source: unknown, rows: FileEntry[], data: FileEntry[]): EntryRows {
  const total = typeof source === 'object' && source !== null && 'total' in source ? Number(source.total) : null
  return total === null ? data : { data, total: total - rows.length + data.length }
}

function crumbList(value: unknown): Crumb[] | undefined {
  return Array.isArray(value) ? value : undefined
}

export function patchEntries(source: Record<string, unknown>, ids: ReadonlySet<number>, update: EntryUpdate): FilesProps {
  const apply = (entries: FileEntry[]): FileEntry[] =>
    entries.flatMap((entry) => {
      if (!ids.has(entry.id)) return [entry]
      const next = update(entry)
      return next ? [next] : []
    })
  const patch: FilesProps = {}
  const rows = rowsOf(source.entries)
  if (rows) patch.entries = patched(source.entries, rows, apply(rows))
  const folder = isEntry(source.folder) ? source.folder : undefined
  const crumbs = crumbList(source.crumbs)
  if (folder && ids.has(folder.id)) {
    const renamed = update(folder) ?? folder
    patch.folder = renamed
    if (crumbs) patch.crumbs = crumbs.map((crumb) => (crumb.id === renamed.id ? { ...crumb, name: renamed.name } : crumb))
  }
  return patch
}

export function idSet(entries: readonly FileEntry[]): Set<number> {
  return new Set(entries.map((entry) => entry.id))
}
