import { call, httpApi } from '@/http/client'
import type { FileEntry, IssueSearchHits, WikiPageHit } from '@/types/api'
import type { RichSources } from '@/ui/RichText'

const LONGEST = 8

export function issueHref(key: string): string {
  const project = key.slice(0, key.lastIndexOf('-'))
  return `/projects/${project}/issues/${key}`
}

export function fileHref({ id, name, place }: Pick<FileEntry, 'id' | 'name' | 'place'>): string {
  if (place?.kind === 'folder' && place.id !== null) return `/files/folders/${place.id}?select=${id}`
  return `/files/search?q=${encodeURIComponent(name)}`
}

export const SOURCES: RichSources = {
  people: async (query) => {
    const found = await httpApi.shareTargets(query)
    return found.people.slice(0, LONGEST).map((person) => ({ id: person.id, name: person.displayName }))
  },
  pages: async (query) => {
    const found = await call<WikiPageHit[]>('get', `/wiki/find?q=${encodeURIComponent(query)}`)
    return found.slice(0, LONGEST).map((page) => ({ id: String(page.id), href: `/wiki/pages/${page.id}`, title: page.title, emoji: page.emoji ?? '', detail: page.spaceName }))
  },
  files: async (query) => {
    const found = await httpApi.suggest(query)
    return found.entries.filter((entry) => !entry.isDir).map((entry) => ({ id: String(entry.id), name: entry.name, mime: entry.mime, href: fileHref(entry), place: entry.place?.name ?? '' }))
  },
  issues: async (query) => {
    const found = await call<IssueSearchHits>('get', `/projects/quick?q=${encodeURIComponent(query)}&limit=8`)
    return found.issues.map((hit) => ({ id: String(hit.id), key: hit.key, title: hit.summary, resolved: hit.resolved, href: issueHref(hit.key), project: hit.projectName }))
  },
}
