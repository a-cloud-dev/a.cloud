import { router } from '@inertiajs/react'
import type { FileEntry, Openers } from '@/types/api'
import { openByApp } from '@/features/opening/light'
import { urls, withQuery } from '@/http/url'

export function entryHref(entry: FileEntry): string {
  return entry.isDir ? urls.folder(entry.id) : withQuery('/files/search', { q: entry.name, open: entry.id })
}

export function openEntry(entry: FileEntry, openers?: Openers): void {
  if (openByApp(openers, entry)) return
  router.visit(entryHref(entry))
}
