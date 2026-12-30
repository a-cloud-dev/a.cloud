import { router } from '@inertiajs/react'
import { noteCrossing } from './crossing'
import { later } from '../timers'
import { openInTab } from './openTab'

const INSIDE = /^\/(?!\/)/

export function scrollToAddress(within: ParentNode, hash: string): void {
  const id = decodeURIComponent(hash.replace(/^#/, ''))
  if (id !== '') within.querySelector(`[id="${CSS.escape(id)}"]`)?.scrollIntoView({ block: 'start' })
}

export function scrollToLocation(within: ParentNode): () => void {
  return later(() => scrollToAddress(within, location.hash), 0)
}

export function followLink(href: string): void {
  const [route, hash] = href.split('#', 2)
  if (hash !== undefined && (route === '' || route === `${location.pathname}${location.search}`)) {
    history.replaceState(history.state, '', href)
    scrollToAddress(document, hash)
  } else if (INSIDE.test(href)) {
    noteCrossing(route ?? href)
    router.visit(href)
  } else openInTab(href)
}
