import { router } from '@inertiajs/react'
import type { FileEntry } from '@/types/api'
import { urls, withQuery } from '@/http/url'

export function entryHref(entry: FileEntry): string {
  return entry.isDir ? urls.folder(entry.id) : withQuery('/files/search', { q: entry.name, open: entry.id })
}

export function openEntry(entry: FileEntry): void {
  router.visit(entryHref(entry))
}
