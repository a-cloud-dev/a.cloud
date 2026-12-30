import { router } from '@inertiajs/react'
import type { InstalledApp } from '@/types/api'
import { cameFrom } from '@/ui/dom/address'
import { carry, isAwaited, passed } from './carried.ts'
import { READING } from './reading.ts'

const IN_APP = /^\/apps\/([a-z][a-z0-9-]{0,63})(?=\/|$)/

export const appOf = (pathname: string): string | null => IN_APP.exec(pathname)?.[1] ?? null

export const isStart = (app: string, { pathname, search }: URL): boolean => search === '' && (pathname === `/apps/${app}` || pathname === `/apps/${app}/`)

export function watchArrivals(): () => void {
  const stops = [
    router.on('before', ({ detail: { visit } }) => {
      if (visit.method === 'get' && isAwaited(`${visit.url.pathname}${visit.url.search}`)) Object.assign(visit.headers, READING)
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
  const app = apps?.find(({ id }) => id === from)
  const address = `${here.pathname}${here.search}`
  if (!before || to === null || !app || from === to || isStart(to, here) || isAwaited(address)) return
  carry({ app: to, message: null, nodes: {}, from: { app: app.id, name: app.name, logo: app.logo, icon: app.apps[0]?.icon ?? '', address: `${before.pathname}${before.search}` }, isTab: false }, address)
}
