import { router } from '@inertiajs/react'
import type { FileEntry, PluginEditorView } from '@/types/api'
import { urls, withQuery } from '@/http/url'
import { officePath } from './officePath'

export function entryHref(entry: FileEntry, pluginEditors: readonly PluginEditorView[] = []): string {
  return entry.isDir ? urls.folder(entry.id) : officePath(entry, pluginEditors) ?? withQuery('/files/search', { q: entry.name, open: entry.id })
}

export function openEntry(entry: FileEntry, pluginEditors: readonly PluginEditorView[] = []): void {
  router.visit(entryHref(entry, pluginEditors))
}
