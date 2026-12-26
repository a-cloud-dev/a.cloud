import { router } from '@inertiajs/react'
import type { Page } from '@inertiajs/core'
import { call } from '@/http/client'
import type { SelectedIds } from '@/types/api'
import type { Filters } from './filters'
import type { Sorting } from './viewState'

export function nextCursor(scroll: Page['scrollProps']): string | null {
  const next = scroll?.entries?.nextPage
  return typeof next === 'string' ? next : null
}

function query(sorting: Sorting, filters: Filters): string {
  const params = new URLSearchParams({ sort: sorting.key, dir: sorting.dir })
  if (filters.kind) params.set('kind', filters.kind)
  if (filters.owner !== null) params.set('people', String(filters.owner))
  if (filters.modified) params.set('modified', filters.modified)
  if (filters.name) params.set('name', filters.name)
  return params.toString()
}

function loadPage(cursor: string): Promise<string | null> {
  return new Promise((resolve) => {
    router.reload({
      only: ['entries'],
      data: { after: cursor },
      preserveUrl: true,
      onSuccess: (page) => resolve(nextCursor(page.scrollProps)),
      onError: () => resolve(null),
      onHttpException: () => {
        resolve(null)
        return false
      },
      onNetworkError: () => {
        resolve(null)
        return false
      },
    })
  })
}

export async function selectEverything(parentId: number, sorting: Sorting, filters: Filters, cursor: string | null): Promise<number[]> {
  const everything = await call<SelectedIds>('post', `/files/select?folderId=${parentId}&${query(sorting, filters)}`)
  let next = cursor
  while (next !== null) next = await loadPage(next)
  return everything.ids
}
