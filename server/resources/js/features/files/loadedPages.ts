import { router } from '@inertiajs/react'
import type { Page } from '@inertiajs/core'

const FIRST_PAGE = 1

let isPastFirst = false

function note(page: Page): void {
  isPastFirst = (page.scrollProps?.entries?.currentPage ?? FIRST_PAGE) !== FIRST_PAGE
}

export function watchLoadedPages(): void {
  router.on('success', (event) => note(event.detail.page))
  router.on('navigate', (event) => note(event.detail.page))
}

export const isPastFirstPage = (): boolean => isPastFirst
