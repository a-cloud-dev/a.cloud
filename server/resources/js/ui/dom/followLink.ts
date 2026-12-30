import { router } from '@inertiajs/react'
import { appOf, insideApps } from './address'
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

export function followLink(href: string, from = ''): void {
  const inside = insideApps(href) ?? href
  const [route, hash] = inside.split('#', 2)
  if (hash !== undefined && (route === '' || route === `${location.pathname}${location.search}`)) {
    history.replaceState(history.state, '', inside)
    scrollToAddress(document, hash)
  } else if (INSIDE.test(inside)) {
    const isHere = from !== '' && appOf(inside) !== null && appOf(inside) === appOf(location.pathname)
    const address = isHere ? new URL(inside, location.origin).pathname : inside
    noteCrossing(address, from)
    router.visit(address)
  } else openInTab(href)
}
