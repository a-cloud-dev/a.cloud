import { router } from '@inertiajs/react'
import type { InstalledApp } from '@/types/api'
import { appOf, cameFrom } from '@/ui/dom/address'
import { fromOf } from '@/ui/dom/crossing'
import { awaitsForm, carry, isAwaited, passed, type Giver } from './carried.ts'
import { isInShell, shellPlace, textPlace } from './textPlace.ts'
import { READING } from './reading.ts'

function linkedByText(url: URL): Giver | null {
  const [here, from] = [appOf(location.pathname), fromOf(`${url.pathname}${url.search}`)]
  if (from === undefined || url.search === '' || here === appOf(url.pathname)) return null
  const address = `${location.pathname}${location.search}`
  return from === '' && here === null ? shellPlace(address) : textPlace(from, address)
}

export function watchArrivals(): () => void {
  const stops = [
    router.on('before', ({ detail: { visit } }) => {
      const address = `${visit.url.pathname}${visit.url.search}`
      if (visit.method !== 'get') return
      if (awaitsForm(address)) Object.assign(visit.headers, READING)
      const [to, from] = [appOf(visit.url.pathname), linkedByText(visit.url)]
      if (to !== null && from && !visit.prefetch && !isAwaited(address)) carry({ app: to, message: null, nodes: {}, from, isTab: false, isLink: true }, address)
    }),
    router.on('navigate', ({ detail: { page } }) => {
      const { pathname, search } = new URL(page.url, location.origin)
      passed(`${pathname}${search}`, appOf(pathname))
    }),
  ]
  return () => stops.forEach((stop) => stop())
}

export function arrivedByLink(apps: readonly InstalledApp[] | undefined): void {
  const [here, before] = [new URL(location.href), cameFrom()]
  const [to, from] = [appOf(here.pathname), before && appOf(before.pathname)]
  const address = `${here.pathname}${here.search}`
  if (!before || to === null || from === to || here.search === '' || isAwaited(address)) return
  const app = apps?.find(({ id }) => id === from)
  const place = `${before.pathname}${before.search}`
  const giver = app ? { app: app.id, name: app.name, logo: app.logo, icon: app.apps[0]?.icon ?? '', address: place } : isInShell(before.pathname) ? shellPlace(place) : null
  if (!giver) return
  carry({ app: to, message: null, nodes: {}, from: giver, isTab: false, isLink: true }, address)
}
