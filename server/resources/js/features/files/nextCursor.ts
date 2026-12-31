import type { Page } from '@inertiajs/core'

export function nextCursor(scroll: Page['scrollProps']): string | null {
  const next = scroll?.entries?.nextPage
  return typeof next === 'string' ? next : null
}
